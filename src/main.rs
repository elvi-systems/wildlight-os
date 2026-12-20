#![no_std]
#![no_main]
mod agent;
mod budget;
#[cfg(target_arch = "x86_64")]
#[path = "ata.rs"]
mod disk;
#[cfg(target_arch = "aarch64")]
#[path = "virtio.rs"]
mod disk;
mod elf;
mod invoke;
mod ipc;
mod launch;
mod modules;
mod net;
mod nic;
mod pages;
mod scheduler;
mod slices;
use scheduler::Queue;
mod engine;
mod fs;
use core::fmt::Write;
#[cfg(target_arch = "x86_64")]
#[path = "x86.rs"]
mod platform;
#[cfg(target_arch = "aarch64")]
#[path = "arm64.rs"]
mod platform;
use engine::Memory;
use platform::*;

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
    line!("  W I L D L I G H T    /    0.1.0                         ELVI");
    con.ink = 0x0700;
    // Both boards reserve 60 KiB outside the image and stack for one CPU.
    let pool = pages::Pool::new(unsafe { &mut *(ARENA as *mut pages::Region) });
    // Co-locate the two lifetime-long allocations, sharing the FS tail page.
    let mut resident = pool.own((Memory::new(), fs::Fs::new())).unwrap();
    let (mem, volume) = &mut *resident;
    let mut queue: Option<pages::Owned<Queue>> = None;
    let mut runtime = None;
    let mut watchdog = budget::Watchdog::default();
    let mut batch = slices::Batch::new();
    let mut processes = ipc::Processes::new();
    let mut next_id = 1u32;
    let mut last_tick = 0;

    if let Err(e) = volume.mount(disk::read) {
        line!("Mount error: {}. Writes disabled.", e);
    }
    if !volume.disk && !volume.blocked {
        for (path, value) in [
            ("/system/config.json", r#"{"version":"0.1.0"}"#),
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
        STORAGE
    } else {
        "RAM only"
    };
    line!("  Wildlight FS 1  +  {}  +  type help", mode);
    let mut nic: Option<nic::Nic> = None;
    let mut network = net::Stack::new();
    let mut frame = [0u8; 1514];
    let mut prev_cr = false;
    loop {
        con.ink = 0x0a00;
        if !batch.active() {
            write!(con, "wl> ").unwrap();
        }
        con.ink = 0x0f00;
        let mut buf = [0u8; 512];
        let mut n = 0;
        let mut bad = false;
        loop {
            // Give pending IRQs a chance between input bytes even under load.
            service();
            let now = count(0);
            let timed = queue.is_some() || network.active();
            let elapsed = now != last_tick;
            if elapsed {
                last_tick = now;
                if let Some(q) = queue.as_mut() {
                    let mut redraw = false;
                    while let Some(job) = q.pop_due(now) {
                        let mut result = job.message();
                        if let Some(index) = job.audit {
                            if !volume.check_group(index as usize, disk::read) {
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
                    if q.list().next().is_none() {
                        queue = None;
                    }
                    if redraw && !batch.active() {
                        write!(con, "wl> {}", core::str::from_utf8(&buf[..n]).unwrap()).unwrap();
                    }
                }
            }
            if let Some(dev) = nic.as_mut() {
                if elapsed {
                    if let Some(retry) = network.tick(now) {
                        dev.send(retry)
                    }
                }
                // Drain bounded bursts, then yield to the console and scheduler.
                for _ in 0..4 {
                    let Some(n) = dev.receive(&mut frame) else {
                        break;
                    };
                    if let Some(len) = network.packet(dev.mac, &mut frame, n, now) {
                        dev.send(&frame[..len])
                    }
                }
            }
            if queue.is_some() || network.active() {
                if !timed {
                    enable_timer();
                    last_tick = count(0);
                }
                if !timed || elapsed {
                    arm()
                }
            } else if timed {
                park()
            }
            if batch.active() {
                batch.step(&mut watchdog, runtime.as_ref().unwrap(), &mut con);
                if !batch.active() {
                    write!(con, "wl> ").unwrap();
                }
                continue;
            }
            let Some(b) = key() else {
                // Each board preserves pending interrupts across the idle transition.
                if !nic.as_ref().is_some_and(nic::Nic::ready) {
                    wait();
                }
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
        if let Some(raw) = cmd.strip_prefix("invoke ") {
            volume.cancel();
            mem.cancel();
            let (id, args) = raw.split_once(' ').unwrap_or(("", ""));
            let id = id.parse::<u32>().unwrap_or(0);
            let mut reply = [0; 194];
            let result = if id == 0 {
                Err("syntax")
            } else {
                invoke::parse(args, volume).and_then(|(program, scope, event)| {
                    let mut page = pool.own([0; 4096]).ok_or("busy")?;
                    launch::run(
                        &mut watchdog,
                        &mut runtime,
                        &mut page,
                        program,
                        scope,
                        |_| Some(event),
                        &mut reply,
                    )
                    .map_err(|_| "execution")
                })
            };
            invoke::emit(&mut con, id, result);
            continue;
        }
        let mut path_buf = [0; 40];
        let mut selected = None;
        if let Some(args) = cmd.strip_prefix("module ") {
            mem.cancel();
            volume.cancel();
            if args == "list" {
                for &(id, version, _, _, code) in modules::ALL {
                    let path = modules::path(id, &mut path_buf);
                    line!("{} {} {}", id, version, modules::state(volume, path, code))
                }
                continue;
            }
            let mut fields = args.splitn(3, ' ');
            let verb = fields.next().unwrap();
            let Some((id, version, grants, desc, code)) =
                modules::find(fields.next().unwrap_or(""))
            else {
                line!("Unknown module");
                continue;
            };
            let path = modules::path(id, &mut path_buf);
            let state = modules::state(volume, path, code);
            let scope = fields.next().unwrap_or("");
            match (verb, state) {
                ("info", _) => {
                    line!(
                        "{} {} {}\n{}\ngrants {}\n{}",
                        id,
                        version,
                        state,
                        desc,
                        grants,
                        code
                    );
                    continue;
                }
                ("install", "available") | ("remove", "installed") if scope.is_empty() => {
                    match volume.prepare(path, (verb == "install").then_some(code)) {
                        Ok(()) => line!("{} {} [yes/cancel]", verb, path),
                        Err(e) => line!("Rejected: {}", e),
                    }
                    continue;
                }
                ("run", "installed") if scope == grants => selected = Some((path, scope)),
                ("run", "installed") => {
                    line!("Denied grants");
                    continue;
                }
                _ => {
                    line!("Rejected: {}", state);
                    continue;
                }
            }
        }
        let cmd = if selected.is_some() { "run" } else { cmd };
        match cmd {
            s if s == "socket"
                || s.starts_with("socket ")
                || s == "dhcp"
                || s.starts_with("dns ") =>
            {
                use core::net::Ipv4Addr;
                let Some(dev) = nic.as_mut() else {
                    line!("Network off");
                    continue;
                };
                let timed = network.active() || queue.is_some();
                if s == "dhcp" && network.active() {
                    line!("Busy");
                    continue;
                }
                let u = &mut network.udp;
                if s == "socket" {
                    line!(
                        "{} ip={} dns={} lease={} answer={}",
                        u.result,
                        Ipv4Addr::from(u.ip),
                        Ipv4Addr::from(u.dns),
                        u.lease,
                        Ipv4Addr::from(u.answer)
                    )
                } else if s == "socket recv" {
                    let (addr, port) = (u.from, u.source);
                    if let Some(bytes) = u.recv() {
                        write!(con, "{}:{} ", Ipv4Addr::from(addr), port).unwrap();
                        for v in bytes {
                            write!(con, "{:02x}", v).unwrap()
                        }
                        con.byte(10)
                    } else {
                        line!("Empty")
                    }
                } else if s == "socket close" {
                    u.close();
                    line!("Closed")
                } else if let Some(p) = s.strip_prefix("socket bind ") {
                    if u.bind(p.parse().unwrap_or(0)) {
                        line!("Bound")
                    } else {
                        line!("Rejected")
                    }
                } else if let Some(len) = u.start(s, &mut frame, dev.mac, count(0)) {
                    dev.send(&frame[..len]);
                    line!("Queued")
                } else {
                    line!("Rejected")
                }
                if !timed && network.active() {
                    enable_timer();
                    last_tick = count(0);
                    arm()
                } else if timed && !network.active() && queue.is_none() {
                    park()
                }
            }
            "help" => {
                line!("invoke ID NAME GRANTS|EVENT");
                line!("module list | module info/install/remove/run ID [grants]");
                line!("note TEXT | task TEXT | mark | yes | cancel | ls | clear | info | halt");
                line!("tree | ls /DIR | cat /PATH | write or append /PATH TEXT | rm /PATH | df");
                line!("mem | idle | audit | after MS TEXT | every MS TEXT | jobs | kill ID");
                line!(
                    "ps | spawn echo/upper | stop PID | link FROM TO | unlink PID | send PID TEXT"
                );
                line!("net | net on | net off");
                line!("dhcp | dns HOST | socket [bind PORT|recv|send IP PORT TEXT|close]");
                line!("watchdog | batch show /agents/NAME ... | diagnostics: spin resume");
                line!("abi | run /agents/NAME [read=/path] [show] [note] [task] [mark]")
            }
            x if matches!(
                x.split(' ').next(),
                Some("ps" | "spawn" | "link" | "unlink" | "stop" | "send")
            ) =>
            {
                if let Err(e) = processes.command(x, &pool, &mut con, |page, kind, n| {
                    slices::bounded(&mut watchdog, |frame| worker_slice(page, kind, n, frame))
                        == budget::Exit::Complete
                }) {
                    line!("IPC: {}", e)
                }
            }
            x if x == "batch" || x.starts_with("batch ") => {
                mem.cancel();
                volume.cancel();
                match slices::Batch::load(x[5..].trim(), volume, &pool, &mut runtime) {
                    Ok(b) => batch = b,
                    Err(e) => line!("Batch rejected: {}", e),
                }
            }
            "abi" => {
                line!("Agent ABI 1 | ELF user mode | set TEXT | when TEXT | sys ID [PATH]");
                line!("1 read PATH | 2 show | 3 note | 4 task | 5 mark");
                line!("Per run: 16 lines, 8 calls, 1 output, 1 proposal. Example:");
                line!("run /agents/demo task");
            }
            x if x == "run" || x.starts_with("run ") => {
                // A failed or skipped run must never leave an older action armed.
                mem.cancel();
                volume.cancel();
                let args = x[3..].trim();
                let (path, scope) =
                    selected.unwrap_or_else(|| args.split_once(' ').unwrap_or((args, "")));
                if !agent::valid_name(path) {
                    line!("Agent: invalid name");
                    continue;
                }
                let Some(program) = volume.find(path) else {
                    line!("Agent: not found");
                    continue;
                };
                let Some(mut page) = pool.own([0u8; 4096]) else {
                    line!("Agent rejected: no page");
                    continue;
                };
                let mut reply = [0u8; 194];
                let result = launch::run(
                    &mut watchdog,
                    &mut runtime,
                    &mut page,
                    fs::text(program),
                    scope,
                    |name| volume.find(name).map(fs::text),
                    &mut reply,
                );
                drop(page);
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
            "net on" => {
                if nic.is_none() {
                    nic = nic::Nic::open()
                }
                if nic.is_some() {
                    line!(
                        "VirtIO {} TCP echo 8080",
                        core::net::Ipv4Addr::from(network.udp.ip)
                    )
                } else {
                    line!("No compatible VirtIO NIC")
                }
            }
            "net off" => {
                if let Some(dev) = nic.take() {
                    dev.close()
                }
                if network.active() && queue.is_none() {
                    park()
                }
                network = net::Stack::new();
                line!("Network off")
            }
            "net" => {
                if let Some(dev) = nic.as_ref() {
                    line!(
                        "{}:8080 {} rx={} tx={} drop={} irq={}",
                        core::net::Ipv4Addr::from(network.udp.ip),
                        network.state(),
                        dev.received,
                        dev.sent,
                        dev.dropped,
                        count(4)
                    );
                    line!("echo={} retries={}", network.bytes, network.retries_sent)
                } else {
                    line!("Network off")
                }
            }
            "watchdog" => line!(
                "quantum={}ms limit={} preemptions={} stops={}",
                scheduler::MS,
                budget::LIMIT,
                watchdog.preemptions,
                watchdog.stops
            ),
            "idle" => line!(
                "timer={} serial={} keyboard={} | {}",
                count(0),
                count(1),
                count(2),
                if queue.is_some() || network.active() {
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
                        if !network.active() {
                            park()
                        }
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
                    line!("No healthy volume");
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
                let start_clock = first && !network.active();
                if start_clock {
                    enable_timer();
                    last_tick = count(0);
                }
                match q.insert(
                    next_id,
                    count(0) + u64::from(!start_clock),
                    delay,
                    x.starts_with("every "),
                    msg.trim(),
                ) {
                    Ok(()) => {
                        if x == "audit" {
                            q.audit(next_id);
                        }
                        if start_clock {
                            arm()
                        }
                        line!("Queued {}", next_id);
                        next_id += 1;
                    }
                    Err(e) => {
                        if first {
                            queue = None;
                            if !network.active() {
                                park()
                            }
                        }
                        line!("Rejected: {}", e)
                    }
                }
            }
            "info" => line!(
                "Wildlight OS 0.1.0  {}  {} entries {}/16",
                PORT,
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
                match volume.confirm(disk::write) {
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
