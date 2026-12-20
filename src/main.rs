#![no_std]
#![no_main]
mod engine;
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
    // Wake on the PIT only. The interrupt gate preserves all Rust registers.
    unsafe {
        let addr = timer as *const () as u64;
        let gate = 0x4200 as *mut u64;
        write_volatile(
            gate,
            (addr & 65535) | 0x8e0000080000 | ((addr & 0xffff0000) << 32),
        );
        write_volatile(gate.add(1), 0);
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
        (0x21, 254),
        (0xa1, 255),
        (0x43, 0x36),
        (0x40, 0x86),
        (0x40, 0x74),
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
fn key() -> u8 {
    loop {
        if input(0x3fd) & 1 != 0 {
            return input(0x3f8);
        }
        if input(0x64) & 1 != 0 {
            let sc = input(0x60) as usize;
            let keys =
                b"\0\x1b1234567890-=\x08\tqwertyuiop[]\n\0asdfghjkl;'\x60\0\\zxcvbnm,./\0*\0 ";
            if let Some(&b) = keys.get(sc) {
                if b != 0 {
                    return b;
                }
            }
        } else {
            unsafe { asm!("sti; hlt; cli", options(nomem, nostack)) }
        }
    }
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
    line!("  W I L D L I G H T    /    0.0.1                         ELVI");
    con.ink = 0x0700;
    line!("  x86_64  +  RAM only  +  local intents      type help");
    let mut mem = Memory::new();
    let mut prev_cr = false;
    loop {
        con.ink = 0x0a00;
        write!(con, "wl> ").unwrap();
        con.ink = 0x0f00;
        let mut buf = [0u8; 112];
        let mut n = 0;
        let mut bad = false;
        loop {
            let b = key();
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
            mem.cancel();
            line!("Input rejected");
            continue;
        }
        let cmd = core::str::from_utf8(&buf[..n]).unwrap().trim();
        match cmd {
            "help" => {
                line!("note TEXT | task TEXT | mark | yes | cancel | ls | clear | info | halt")
            }
            "info" => line!(
                "Wildlight OS 0.0.1  COM1 115200  RAM entries {}/16",
                mem.list().len()
            ),
            "ls" => {
                for (i, e) in mem.list().iter().enumerate() {
                    line!("{} {:?} {}", i + 1, e.kind, e.text())
                }
            }
            "yes" => {
                if mem.commit() {
                    line!("Saved")
                } else {
                    line!("Nothing pending")
                }
            }
            "cancel" => {
                mem.cancel();
                line!("Cancelled")
            }
            "clear" => con.clear(),
            "halt" => {
                line!("Halted");
                stop()
            }
            "" => {}
            other => match mem.propose(other) {
                Ok(e) => line!("{:?} {} [yes/cancel]", e.kind, e.text()),
                Err(msg) => line!("Rejected: {}", msg),
            },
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
