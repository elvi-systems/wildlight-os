use core::{
    arch::{asm, global_asm},
    fmt::{self, Write},
    ptr::{read_volatile, write_volatile},
};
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
pub(crate) fn out(port: u16, val: u8) {
    unsafe { asm!("out dx,al",in("dx")port,in("al")val,options(nomem,nostack)) }
}
pub(crate) fn input(port: u16) -> u8 {
    let val: u8;
    unsafe { asm!("in al,dx",in("dx")port,out("al")val,options(nomem,nostack)) };
    val
}
pub(crate) fn init() {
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
pub(crate) struct Console {
    pub pos: usize,
    pub ink: u16,
}
impl Console {
    pub fn clear(&mut self) {
        for i in 0..2000 {
            unsafe { write_volatile(VGA.add(i), 0x0720) }
        }
        self.pos = 0
    }
    pub fn byte(&mut self, b: u8) {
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
pub(crate) fn count(irq: usize) -> u64 {
    unsafe { read_volatile((0x5000 as *const u64).add(irq)) }
}
pub(crate) fn park() {
    out(0x21, 0xed); // only PS/2 and COM1 while idle
    out(0x43, 0x30);
}
pub(crate) fn enable_timer() {
    out(0x21, 0xec);
    // Consume an old edge from BIOS or a cancelled interval before
    // sampling the starting tick. IRQ0 has highest PIC priority.
    unsafe { asm!("sti; nop; nop; cli", options(nostack)) }
}
pub(crate) fn arm() {
    let cycles = 59659u16; // 50 ms at 1.193182 MHz
    out(0x43, 0x30);
    out(0x40, cycles as u8);
    out(0x40, (cycles >> 8) as u8)
}
pub(crate) fn key() -> Option<u8> {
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
pub(crate) fn stop() -> ! {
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

pub const ARENA: usize = 0x20000;
pub const STORAGE: &str = "IDE persistent";
pub const PORT: &str = "COM1 115200";
pub fn service() {
    unsafe { asm!("sti; nop; cli", options(nostack)) }
}
pub fn wait() {
    unsafe { asm!("sti; hlt; cli", options(nostack)) }
}
