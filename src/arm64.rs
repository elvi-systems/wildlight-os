// QEMU virt, one AArch64 CPU, EL1, GICv2. DAIF stays masked. WFI
// returns on a pending enabled physical interrupt; service it synchronously.
use core::{
    arch::{asm, global_asm},
    fmt::{self, Write},
    ptr::{read_volatile, write_volatile},
};
global_asm!(
    r#"
.section .boot,"ax"
.global _start
_start:
 msr daifset,#15
 mrs x0,CurrentEL
 cmp x0,#4
 b.ne 2f
 ldr x0,=0x40200000
 mov sp,x0
 // Identity map a device block and a normal non-cacheable RAM block.
 ldr x0,=0x40100000
 mov x1,x0
 mov x2,#256
1:
 stp xzr,xzr,[x1],#16
 subs x2,x2,#1
 b.ne 1b
 mov x1,#0x401
 ldr x2,=0x40000705
 stp x1,x2,[x0]
 dsb sy
 msr ttbr0_el1,x0
 mov x1,#0x4400
 msr mair_el1,x1
 ldr x1,=0x800019
 msr tcr_el1,x1
 isb
 tlbi vmalle1
 dsb sy
 isb
 mrs x1,sctlr_el1
 orr x1,x1,#1
 bic x1,x1,#2
 msr sctlr_el1,x1
 isb
 bl start
2: wfi
 b 2b
"#
);
pub const ARENA: usize = 0x40120000;
pub const STORAGE: &str = "VirtIO persistent";
pub const PORT: &str = "ARM64 PL011";
const UART: usize = 0x09000000;
const DIST: usize = 0x08000000;
const CPU: usize = 0x08010000;
pub fn rd(addr: usize) -> u32 {
    unsafe { read_volatile(addr as *const u32) }
}
pub fn wr(addr: usize, v: u32) {
    unsafe { write_volatile(addr as *mut u32, v) }
}
fn barrier() {
    unsafe { asm!("dsb sy", "isb", options(nostack)) }
}
pub fn init() {
    park();
    for i in 0..3 {
        unsafe { write_volatile((0x40101000 as *mut u64).add(i), 0) }
    }
    wr(UART + 0x30, 0);
    wr(UART + 0x24, 13);
    wr(UART + 0x28, 1);
    wr(UART + 0x2c, 0x60);
    wr(UART + 0x44, 0x7ff);
    wr(UART + 0x30, 0x301);
    wr(UART + 0x38, 0x50);
    wr(DIST, 0);
    wr(DIST + 0x820, 0x01010101);
    wr(DIST + 0x41c, 0x80808080);
    wr(DIST + 0x420, 0x80808080);
    wr(DIST + 0x100, 1 << 30);
    wr(DIST + 0x104, 2);
    wr(CPU + 4, 0xff);
    wr(CPU, 1);
    wr(DIST, 1);
    barrier();
}
pub fn count(i: usize) -> u64 {
    unsafe { read_volatile((0x40101000 as *const u64).add(i)) }
}
pub fn service() {
    let ack = rd(CPU + 12);
    let id = ack & 1023;
    if id >= 1020 {
        return;
    }
    if id == 30 {
        park()
    }
    if id == 33 {
        wr(UART + 0x44, 0x50)
    }
    let i = if id == 30 { 0 } else { 1 };
    unsafe { write_volatile((0x40101000 as *mut u64).add(i), count(i) + 1) }
    barrier();
    wr(CPU + 16, ack);
    barrier()
}
pub fn wait() {
    unsafe { asm!("dsb sy", "wfi", options(nostack)) }
}
pub fn park() {
    unsafe { asm!("msr cntp_ctl_el0,xzr", "isb", options(nostack)) }
}
pub fn enable_timer() {
    park()
}
pub fn arm() {
    let freq: u64;
    unsafe {
        asm!("mrs {},cntfrq_el0",out(reg)freq);
        asm!("msr cntp_tval_el0,{}","msr cntp_ctl_el0,{}","isb",in(reg) (freq/20),in(reg) 1u64)
    }
}
pub fn key() -> Option<u8> {
    if rd(UART + 24) & 16 == 0 {
        Some(rd(UART) as u8)
    } else {
        None
    }
}
fn tx(b: u8) {
    while rd(UART + 24) & 32 != 0 {
        core::hint::spin_loop()
    }
    wr(UART, b as u32)
}
pub struct Console {
    pub pos: usize,
    pub ink: u16,
}
impl Console {
    pub fn clear(&mut self) {
        self.pos = 0;
        self.write_str("\x1b[2J\x1b[H").unwrap()
    }
    pub fn byte(&mut self, b: u8) {
        if b == 10 {
            tx(13)
        }
        tx(b)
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
pub fn stop() -> ! {
    park();
    wr(DIST, 0);
    barrier();
    loop {
        wait()
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    tx(b'!');
    stop()
}

// Minimal fallback routines for bare-metal sysroots without libc intrinsics.
global_asm!(
    r#"
.text
.weak memset
memset:
 mov x3,x0
 cbz x2,2f
1: strb w1,[x3],#1
 subs x2,x2,#1
 b.ne 1b
2: ret
.weak memmove
memmove:
 cmp x0,x1
 b.ls memcpy
 cbz x2,2f
1: sub x2,x2,#1
 ldrb w3,[x1,x2]
 strb w3,[x0,x2]
 cbnz x2,1b
2: ret
.weak memcpy
memcpy:
 mov x3,x0
 cbz x2,2f
1: ldrb w4,[x1],#1
 strb w4,[x3],#1
 subs x2,x2,#1
 b.ne 1b
2: ret
.weak memcmp
.weak bcmp
bcmp:
memcmp:
 cbz x2,2f
1: ldrb w3,[x0],#1
 ldrb w4,[x1],#1
 subs w5,w3,w4
 b.ne 3f
 subs x2,x2,#1
 b.ne 1b
2: mov w5,wzr
3: mov w0,w5
 ret
"#
);
