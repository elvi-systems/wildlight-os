#![no_std]
#![no_main]
mod agent;
mod ata;
mod pages;
mod scheduler;
use scheduler::Queue;
mod engine;
mod fs;
use core::{
    arch::{asm, global_asm},
    fmt::{self, Write},
    ptr::{read_volatile, write_volatile},
};
use engine::Memory;

global_asm!(
    r#"
.global timer
timer:
 inc qword ptr [0x5000]
 jmp eoi
.global serial
serial:
 inc qword ptr [0x5008]
 jmp eoi
.global keyboard
keyboard:
 inc qword ptr [0x5010]
eoi:
 push rax
 mov al,0x20
 out 0x20,al
 pop rax
 iretq
.global memcpy
memcpy:
 mov rax,rdi
 mov rcx,rdx
 rep movsb
 ret
.global memset
memset:
 mov r8,rdi
 mov rcx,rdx
 mov eax,esi
 rep stosb
 mov rax,r8
 ret
"#
);
extern "C" {
    fn timer();
    fn keyboard();
    fn serial();
}
fn out(port: u16, val: u8) {
    unsafe { asm!("out dx,al",in("dx")port,in("al")val,options(nomem,nostack)) }
}
fn input(port: u16) -> u8 {
    let val: u8;
    unsafe { asm!("in al,dx",in("dx")port,out("al")val,options(nomem,nostack)) };
    val
}
fn init() {
    for (reg, b) in [(1, 0), (3, 128), (0, 1), (1, 0), (3, 3), (2, 7), (4, 3)] {
        out(0x3f8 + reg, b)
    }
    // Stop the inherited periodic BIOS clock. Only one-shot jobs arm PIT 0.
    out(0x43, 0x30);
    unsafe {
        for i in 0..3 {
            write_volatile((0x5000 as *mut u64).add(i), 0)
        }
        for (irq, handler) in [
            (0, timer as *const ()),
            (1, keyboard as *const ()),
            (4, serial as *const ()),
        ] {
            let addr = handler as u64;
            let gate = (0x4200 + irq * 16) as *mut u64;
            write_volatile(
                gate,
                (addr & 65535) | 0x8e0000080000 | ((addr & 0xffff0000) << 32),
            );
            write_volatile(gate.add(1), 0);
        }
        let idtr = [0x0fffu16, 0x4000, 0, 0, 0];
        asm!("lidt [{}]",in(reg)idtr.as_ptr(),options(nostack));
    }
    for (port, val) in [
        (0x20, 17),
        (0xa0, 17),
        (0x21, 32),
        (0xa1, 40),
        (0x21, 4),
        (0xa1, 2),
        (0x21, 1),
        (0xa1, 1),
        (0x21, 0xed),
        (0xa1, 255),
        (0x3f9, 1),
        (0x3d4, 10),
        (0x3d5, 32),
    ] {
        out(port, val)
    }
}
const VGA: *mut u16 = 0xb8000 as _;
struct Console {
    pos: usize,
    ink: u16,
}
impl Console {
    fn clear(&mut self) {
        for i in 0..2000 {
            unsafe { write_volatile(VGA.add(i), 0x0720) }
        }
        self.pos = 0
    }
    fn byte(&mut self, b: u8) {
        if b == 10 {
            self.byte(13)
        }
        while input(0x3fd) & 32 == 0 {
            core::hint::spin_loop()
        }
        out(0x3f8, b);
        match b {
            13 => {}
            10 => self.pos += 80 - self.pos % 80,
            8 => self.pos = self.pos.saturating_sub(1),
            _ => {
                unsafe { write_volatile(VGA.add(self.pos), self.ink | b as u16) }
                self.pos += 1
            }
        }
        if self.pos >= 2000 {
            unsafe {
                for i in 0..1920 {
                    write_volatile(VGA.add(i), read_volatile(VGA.add(i + 80)))
                }
                for i in 1920..2000 {
                    write_volatile(VGA.add(i), 0x0720)
                }
            }
            self.pos = 1920;
        }
    }
}
impl Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for b in s.bytes() {
            self.byte(b)
        }
        Ok(())
    }
}
fn count(irq: usize) -> u64 {
    unsafe { read_volatile((0x5000 as *const u64).add(irq)) }
}
fn park() {
    out(0x21, 0xed); // only PS/2 and COM1 while idle
    out(0x43, 0x30);
}
fn enable_timer() {
    out(0x21, 0xec);
    // Consume an old edge from BIOS or a cancelled interval before
    // sampling the starting tick. IRQ0 has highest PIC priority.
    unsafe { asm!("sti; nop; nop; cli", options(nostack)) }
}
fn arm() {
    let cycles = 59659u16; // 50 ms at 1.193182 MHz
    out(0x43, 0x30);
    out(0x40, cycles as u8);
    out(0x40, (cycles >> 8) as u8)
}
fn key() -> Option<u8> {
    if input(0x3fd) & 1 != 0 {
        return Some(input(0x3f8));
    }
    while input(0x64) & 1 != 0 {
        let sc = input(0x60) as usize;
        let keys = b"\0\x1b1234567890-=\x08\tqwertyuiop[]\n\0asdfghjkl;'\x60\0\\zxcvbnm,./\0*\0 ";
        if let Some(&b) = keys.get(sc) {
            if b != 0 {
                return Some(b);
            }
        }
    }
    None
}
#[no_mangle]
#[link_section = ".text.start"]
pub extern "C" fn start() -> ! {
    init();
    let mut con = Console {
        pos: 0,
        ink: 0x0b00,
    };
    con.clear();
    macro_rules! line{($($arg:tt)*)=>{writeln!(con,$($arg)*).unwrap()}}
    line!("  W I L D L I G H T    /    0.0.4                         ELVI");
    con.ink = 0x0700;
    // Boot image ends below 0x20000. The arena ends at 0x30000,
    // below the boot stack. Only this CPU owns the reserved region.
    let pool = pages::Pool::new(unsafe { &mut *(0x20000 as *mut pages::Region) });
    let mut mem = pool.own(Memory::new()).unwrap();
    let mut volume = pool.own(fs::Fs::new()).unwrap();
    let mut queue: Option<pages::Owned<Queue>> = None;
    let mut next_id = 1u32;
    let mut last_tick = 0;

    if let Err(e) = volume.mount(ata::read) {
        line!("Mount error: {}. Writes disabled.", e);
    }
    if !volume.disk && !volume.blocked {
        for (path, value) in [
            ("/system/config.json", r#"{"version":"0.0.4"}"#),
            ("/system/permissions.json", r#"{"confirm":true}"#),
            ("/user/identity.md", ""),
            ("/user/preferences.md", ""),
            ("/user/habits.md", ""),
            ("/user/relationships.md", ""),
            ("/agents/demo", include_str!("../examples/demo").trim_end()),
            (
                "/agents/focus",
                include_str!("../examples/focus").trim_end(),
            ),
        ] {
            volume.prepare(path, Some(value)).unwrap();
            volume.confirm(|_, _| false).unwrap();
        }
    }
    if volume.degraded {
        line!("Recovered from damaged sector copy");
    }
    if volume.disk {
        for file in volume.files().filter(|s| s[8] < 16) {
            mem.restore(file[12], fs::text(file))
        }
    }
    let mode = if volume.blocked {
        "READ ONLY"
    } else if volume.disk {
        "IDE persistent"
    } else {
        "RAM only"
    };
    line!("  Wildlight FS 1  +  {}  +  type help", mode);
    let mut prev_cr = false;
    loop {
        con.ink = 0x0a00;
        write!(con, "wl> ").unwrap();
        con.ink = 0x0f00;
        let mut buf = [0u8; 512];
        let mut n = 0;
        let mut bad = false;
        loop {
            // Give pending IRQs a chance between input bytes even under load.
            unsafe { asm!("sti; nop; cli", options(nostack)) };
            let now = count(0);
            if now != last_tick {
                last_tick = now;
                if let Some(q) = queue.as_mut() {
                    let mut redraw = false;
                    while let Some(job) = q.pop_due(now) {
                        let mut result = job.message();
                        if let Some(index) = job.audit {
                            if !volume.check_group(index as usize, ata::read) {
                                q.remove(job.id);
                                result = "audit mismatch";
                            } else if index < 14 {
                                continue;
                            } else {
                                result = "audit OK (60 slots)"
                            }
                        }
                        if !redraw {
                            line!("");
                            redraw = true;
                        }
                        line!("[job {}] {}", job.id, result);
                    }
                    if q.list().next().is_some() {
                        arm()
                    } else {
                        queue = None;
                        park();
                    }
                    if redraw {
                        write!(con, "wl> {}", core::str::from_utf8(&buf[..n]).unwrap()).unwrap();
                    }
                }
            }
            let Some(b) = key() else {
                // Interrupts stay masked from the readiness check to STI.
                // STI's shadow guarantees that HLT executes before delivery.
                unsafe { asm!("sti; hlt; cli", options(nostack)) };
                continue;
            };
            let skip = prev_cr && b == 10;
            prev_cr = b == 13;
            if skip {
                continue;
            }
            match b {
                10 | 13 => break,
                8 | 127 => {
                    if n > 0 {
                        n -= 1;
                        write!(con, "\x08 \x08").unwrap()
                    }
                }
                32..=126 if n < buf.len() => {
                    buf[n] = b;
                    n += 1;
                    con.byte(b)
                }
                _ => bad = true,
            }
        }
        con.byte(10);
        con.ink = 0x0700;
        if bad {
            volume.cancel();
            mem.cancel();
            line!("Input rejected");
            continue;
        }
        let cmd = core::str::from_utf8(&buf[..n]).unwrap().trim();
        match cmd {
            "help" => {
                line!("note TEXT | task TEXT | mark | yes | cancel | ls | clear | info | halt");
                line!("tree | ls /DIR | cat /PATH | write or append /PATH TEXT | rm /PATH | df");
                line!("mem | idle | audit | after MS TEXT | every MS TEXT | jobs | kill ID");
                line!("abi | run /agents/NAME [read=/path] [show] [note] [task] [mark]")
            }
            "abi" => {
                line!("Agent ABI 1 | set TEXT | when TEXT | sys ID [PATH]");
                line!("1 read PATH | 2 show | 3 note | 4 task | 5 mark");
                line!("Per run: 16 lines, 8 calls, 1 output, 1 proposal. Example:");
                line!("run /agents/demo task");
            }
            x if x == "run" || x.starts_with("run ") => {
                // A failed or skipped run must never leave an older action armed.
                mem.cancel();
                volume.cancel();
                let args = x[3..].trim();
                let (path, scope) = args.split_once(' ').unwrap_or((args, ""));
                if !agent::valid_name(path) {
                    line!("Agent: invalid name");
                    continue;
                }
                let Some(program) = volume.find(path) else {
                    line!("Agent: not found");
                    continue;
                };
                let result = agent::Grants::parse(scope).and_then(|g| {
                    agent::execute(fs::text(program), g, |name| volume.find(name).map(fs::text))
                });
                match result {
                    Err(reason) => line!("Agent rejected: {}", reason),
                    Ok(None) => line!("Agent skipped"),
                    Ok(Some(fx)) => {
                        if let Some(action) = fx.proposal {
                            use agent::Intent;
                            use engine::Kind;
                            let (kind, text) = match action {
                                Intent::Task(t) => (Kind::Task, t),
                                Intent::Note(t) => (Kind::Note, t),
                                Intent::Mark => (Kind::Mark, ""),
                            };
                            if volume.blocked {
                                line!("Agent rejected: writes disabled");
                                continue;
                            }
                            if let Err(reason) = mem.stage(kind, text) {
                                line!("Agent rejected: {}", reason);
                                continue;
                            }
                        }
                        if let Some(msg) = fx.output {
                            line!("[agent output] {}", msg)
                        }
                        if let Some(e) = mem.pending() {
                            line!("[kernel] {:?} {} [yes/cancel]", e.kind, e.text())
                        } else if fx.output.is_none() {
                            line!("Agent finished")
                        }
                    }
                }
            }
            "mem" => line!(
                "pool {}/{} pages | 4096 B/page | peak {} | free {} KiB",
                pool.used(),
                pages::COUNT,
                pool.peak(),
                (pages::COUNT - pool.used() as usize) * 4
            ),
            "idle" => line!(
                "timer={} serial={} keyboard={} | {}",
                count(0),
                count(1),
                count(2),
                if queue.is_some() {
                    "one-shot"
                } else {
                    "tickless"
                }
            ),
            "jobs" => {
                if let Some(q) = queue.as_ref() {
                    for j in q.list() {
                        line!(
                            "#{} in ~{} ms period {} ms | {}",
                            j.id,
                            j.due.saturating_sub(count(0)) * 50,
                            j.period * 50,
                            j.message()
                        )
                    }
                } else {
                    line!("No jobs")
                }
            }
            x if x.starts_with("kill ") => {
                let id = x[5..].trim().parse::<u32>().unwrap_or(0);
                if queue.as_mut().is_some_and(|q| q.remove(id)) {
                    if queue.as_ref().unwrap().list().next().is_none() {
                        queue = None;
                        park();
                    }
                    line!("Stopped {}", id);
                } else {
                    line!("No such job")
                }
            }
            x if x == "audit" || x.starts_with("after ") || x.starts_with("every ") => {
                mem.cancel();
                volume.cancel();
                if x == "audit" && (!volume.disk || volume.blocked) {
                    line!("No healthy IDE volume");
                    continue;
                }
                let Some((ms, msg)) = (if x == "audit" {
                    Some(("50", "audit"))
                } else {
                    x[6..].trim().split_once(' ')
                }) else {
                    line!("Usage: after/every MS TEXT");
                    continue;
                };
                let delay = ms.parse().unwrap_or(0);
                let first = queue.is_none();
                if first {
                    queue = pool.own(Queue::new())
                }
                let Some(q) = queue.as_mut() else {
                    line!("No free page");
                    continue;
                };
                if next_id == u32::MAX {
                    line!("Job ID limit");
                    if first {
                        queue = None
                    };
                    continue;
                }
                // A running interval may already be nearly over. Round up
                // one extra tick so an additional job never fires early.
                if first {
                    enable_timer();
                    last_tick = count(0);
                }
                match q.insert(
                    next_id,
                    count(0) + u64::from(!first),
                    delay,
                    x.starts_with("every "),
                    msg.trim(),
                ) {
                    Ok(()) => {
                        if x == "audit" {
                            q.audit(next_id);
                        }
                        if first {
                            arm()
                        }
                        line!("Queued {}", next_id);
                        next_id += 1;
                    }
                    Err(e) => {
                        if first {
                            queue = None;
                            park();
                        }
                        line!("Rejected: {}", e)
                    }
                }
            }
            "info" => line!(
                "Wildlight OS 0.0.4  COM1 115200  {} entries {}/16",
                mode,
                mem.list().len()
            ),
            "ls" => {
                for (i, e) in mem.list().iter().enumerate() {
                    line!("{} {:?} {}", i + 1, e.kind, e.text())
                }
            }
            "df" => line!(
                "{} files | 428 bytes/file | {} | blocked={}",
                volume.files().count(),
                mode,
                volume.blocked
            ),
            "tree" => {
                for dir in fs::DIRS {
                    line!("{}/", dir);
                    for s in volume
                        .files()
                        .filter(|s| fs::name(s).rsplit_once('/').unwrap().0 == *dir)
                    {
                        line!("  {}", fs::name(s))
                    }
                }
            }
            x if x.starts_with("ls ") => {
                let dir = x[3..].trim().trim_end_matches('/');
                if !dir.is_empty() && !fs::DIRS.contains(&dir) {
                    line!("No directory");
                    continue;
                }
                for d in fs::DIRS {
                    if d.rsplit_once('/').unwrap().0 == dir {
                        line!("{}/", d)
                    }
                }
                for f in volume.files() {
                    if fs::name(f).rsplit_once('/').unwrap().0 == dir {
                        line!("{}", fs::name(f))
                    }
                }
            }
            x if x.starts_with("cat ") => match volume.find(x[4..].trim()) {
                Some(s) => line!("{}", fs::text(s)),
                None => line!("File not found"),
            },
            x if x.starts_with("write ") || x.starts_with("append ") || x.starts_with("rm ") => {
                mem.cancel();
                volume.cancel();
                let (verb, rest) = x.split_once(' ').unwrap();
                let (path, value) = if verb == "rm" {
                    (rest.trim(), None)
                } else {
                    let Some((p, v)) = rest.trim().split_once(' ') else {
                        line!("Missing text");
                        continue;
                    };
                    (p, Some(v))
                };
                match if verb == "append" {
                    volume.append(path, value.unwrap())
                } else {
                    volume.prepare(path, value)
                } {
                    Ok(()) => line!("{} {} [yes/cancel]", verb, path),
                    Err(e) => line!("Rejected: {}", e),
                }
            }
            "yes" => {
                if let Some(e) = mem.pending() {
                    let k = match e.kind {
                        engine::Kind::Note => 1,
                        engine::Kind::Task => 2,
                        engine::Kind::Mark => 3,
                    };
                    volume.stage_entry(mem.list().len(), k, e.text());
                }
                match volume.confirm(ata::write) {
                    Ok(true) => {
                        mem.commit();
                        line!("Saved")
                    }
                    Ok(false) => line!("Nothing pending"),
                    Err(e) => {
                        mem.cancel();
                        line!("Error: {}", e)
                    }
                }
            }
            "cancel" => {
                mem.cancel();
                volume.cancel();
                line!("Cancelled")
            }
            "clear" => con.clear(),
            "halt" => {
                line!("Halted");
                stop()
            }
            "" => {}
            other => {
                volume.cancel();
                match mem.propose(other) {
                    Ok(e) => line!("{:?} {} [yes/cancel]", e.kind, e.text()),
                    Err(msg) => line!("Rejected: {}", msg),
                }
            }
        }
    }
}
fn stop() -> ! {
    loop {
        unsafe { asm!("cli; hlt") }
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    out(0x3f8, b'!');
    stop()
}
global_asm!(
    r#"
.global bcmp
bcmp:
 xor eax,eax
 mov rcx,rdx
 repe cmpsb
 setne al
 ret
.global memmove
memmove:
 cmp rdi,rsi
 jbe memcpy
 mov rax,rdi
 mov rcx,rdx
 lea rdi,[rdi+rdx-1]
 lea rsi,[rsi+rdx-1]
 std
 rep movsb
 cld
 ret
"#
);

// Carry license text in every image, including the flat kernel.
const LICENSES: &str = concat!(
    "\n",
    include_str!("../LICENSE"),
    "\n",
    include_str!("../notices/Rust-MIT.txt")
);
#[used]
#[link_section = ".notices"]
static NOTICES: [u8; LICENSES.len()] = *LICENSES
    .as_bytes()
    .first_chunk::<{ LICENSES.len() }>()
    .unwrap();
