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
    for i in 0..5 {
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
    let i = if id == 30 {
        0
    } else if (48..80).contains(&id) {
        let b = 0xa000000 + 512 * (id as usize - 48);
        wr(b + 0x64, rd(b + 0x60));
        4
    } else {
        1
    };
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

// EL0 IRQ entry saves x0..x30, SP, ELR and SPSR. Soft-float target.

// EL0 sees one code image and a private page. The privileged identity map
// stays at L1 entries 0 and 1. Use break-before-make on every handoff.
global_asm!(
    r#"
.section .worker,"ax"
 mov x2,#0x80000000
 cmp x0,#2
 b.eq 4f
 cmp x0,#3
 b.eq 5f
 cmp x0,#4
 b.eq 6f
 add x2,x2,#4096
 ldr w3,[x2,#96]
 add w3,w3,#1
 str w3,[x2,#96]
 cbz x0,3f
1:
 ldrb w3,[x2]
 sub w4,w3,#97
 cmp w4,#25
 b.hi 2f
 sub w3,w3,#32
 strb w3,[x2]
2:
 add x2,x2,#1
 subs x1,x1,#1
 b.ne 1b
3:
 svc #0
 b 3b
4: ldr x2,=0x40080000
 ldr w3,[x2]
 b 3b
5: strb wzr,[x2]
 b 3b
6: ldr x2,=0x4012a000
 ldr w3,[x2]
 b 3b
.ltorg
.text
.global enter_worker
enter_worker:
 stp x19,x20,[sp,#-112]!
 str x3,[sp,#96]
 stp x21,x22,[sp,#16]
 stp x23,x24,[sp,#32]
 stp x25,x26,[sp,#48]
 stp x27,x28,[sp,#64]
 stp x29,x30,[sp,#80]
 cbnz x4,resume_user
 msr elr_el1,x2
 mov x2,#0x340
 msr spsr_el1,x2
 mov x2,#0x80000000
 add x2,x2,#8192
 msr sp_el0,x2
 mov x2,xzr
 mov x3,xzr
 mov x4,xzr
 mov x5,xzr
 mov x6,xzr
 mov x7,xzr
 mov x8,xzr
 mov x9,xzr
 mov x10,xzr
 mov x11,xzr
 mov x12,xzr
 mov x13,xzr
 mov x14,xzr
 mov x15,xzr
 mov x16,xzr
 mov x17,xzr
 mov x18,xzr
 mov x19,xzr
 mov x20,xzr
 mov x21,xzr
 mov x22,xzr
 mov x23,xzr
 mov x24,xzr
 mov x25,xzr
 mov x26,xzr
 mov x27,xzr
 mov x28,xzr
 mov x29,xzr
 mov x30,xzr
 eret
resume_user:
 mov x30,x3
 ldp x0,x1,[x30,#248]
 msr sp_el0,x0
 msr elr_el1,x1
 ldr x0,[x30,#264]
 msr spsr_el1,x0
 ldp x0,x1,[x30,#0]
 ldp x2,x3,[x30,#16]
 ldp x4,x5,[x30,#32]
 ldp x6,x7,[x30,#48]
 ldp x8,x9,[x30,#64]
 ldp x10,x11,[x30,#80]
 ldp x12,x13,[x30,#96]
 ldp x14,x15,[x30,#112]
 ldp x16,x17,[x30,#128]
 ldp x18,x19,[x30,#144]
 ldp x20,x21,[x30,#160]
 ldp x22,x23,[x30,#176]
 ldp x24,x25,[x30,#192]
 ldp x26,x27,[x30,#208]
 ldp x28,x29,[x30,#224]
 ldr x30,[x30,#240]
 eret
preempt_user:
 str x30,[sp,#104]
 ldr x30,[sp,#96]
 stp x0,x1,[x30,#0]
 stp x2,x3,[x30,#16]
 stp x4,x5,[x30,#32]
 stp x6,x7,[x30,#48]
 stp x8,x9,[x30,#64]
 stp x10,x11,[x30,#80]
 stp x12,x13,[x30,#96]
 stp x14,x15,[x30,#112]
 stp x16,x17,[x30,#128]
 stp x18,x19,[x30,#144]
 stp x20,x21,[x30,#160]
 stp x22,x23,[x30,#176]
 stp x24,x25,[x30,#192]
 stp x26,x27,[x30,#208]
 stp x28,x29,[x30,#224]
 ldr x0,[sp,#104]
 mrs x1,sp_el0
 stp x0,x1,[x30,#240]
 mrs x0,elr_el1
 mrs x1,spsr_el1
 stp x0,x1,[x30,#256]
 mov x0,#2
 b restore_kernel
.section .vectors,"ax"
.global user_vectors
user_vectors:
 .space 1024
 mrs x0,esr_el1
 lsr x0,x0,#26
 cmp x0,#0x15
 cset x0,eq
restore_kernel:
 ldp x21,x22,[sp,#16]
 ldp x23,x24,[sp,#32]
 ldp x25,x26,[sp,#48]
 ldp x27,x28,[sp,#64]
 ldp x29,x30,[sp,#80]
 ldp x19,x20,[sp],#112
 ret
 .balign 128
 b preempt_user
.text
"#
);
extern "C" {
    fn enter_worker(
        kind: usize,
        len: usize,
        entry: usize,
        frame: *mut Frame,
        resume: usize,
    ) -> usize;
    static worker_start: u8;
    static worker_end: u8;
    static user_vectors: u8;
}
unsafe fn invalidate() {
    asm!("dsb sy", "tlbi vmalle1", "dsb sy", "isb", options(nostack));
}
pub const USER_BASE: usize = 0x80002000;
pub const MACHINE: u16 = 183;
pub fn worker_slice(page: &mut [u8; 4096], kind: usize, n: usize, frame: &mut Frame) -> usize {
    enter(page, kind, n, None, frame)
}
pub struct Installed {
    entry: usize,
}
// The immutable image comes only from the kernel build. The reserved
// physical range immediately follows the managed page arena.
pub fn install(img: crate::elf::Image) -> Installed {
    unsafe {
        let code = 0x40130000 as *mut u8;
        core::ptr::write_bytes(code, 0, crate::elf::CAP);
        core::ptr::copy_nonoverlapping(img.code().as_ptr(), code, img.code().len());
        asm!("dsb sy", "ic iallu", "dsb sy", "isb", options(nostack));
    }
    Installed { entry: img.entry() }
}
pub fn slice(page: &mut [u8; 4096], image: &Installed, frame: &mut Frame) -> usize {
    enter(page, USER_BASE - 4096, 1, Some(image), frame)
}
#[repr(C, align(16))]
pub struct Frame {
    words: [u64; 34],
    resume: usize,
}
impl Frame {
    pub const fn new() -> Self {
        Self {
            words: [0; 34],
            resume: 0,
        }
    }
}
fn enter(
    page: &mut [u8; 4096],
    kind: usize,
    n: usize,
    image: Option<&Installed>,
    frame: &mut Frame,
) -> usize {
    if n == 0 || n > 96 || page.as_ptr() as usize % 4096 != 0 {
        return 0;
    }
    unsafe {
        let l1 = 0x40100010 as *mut u64;
        let l2 = 0x40102000 as *mut u64;
        let l3 = 0x40103000 as *mut u64;
        if read_volatile(l1) == 0 {
            core::ptr::write_bytes(l2, 0, 1024);
            write_volatile(l2, l3 as u64 | 3);
            // Never expose neighboring kernel bytes through the executable alias.
            let src = core::ptr::addr_of!(worker_start);
            let size = core::ptr::addr_of!(worker_end) as usize - src as usize;
            let code = 0x40104000 as *mut u8;
            core::ptr::write_bytes(code, 0, 4096);
            core::ptr::copy_nonoverlapping(src, code, size);
            asm!("dsb sy", "ic iallu", "dsb sy", "isb", options(nostack));

            write_volatile(l1, l2 as u64 | 3);
            asm!("msr vbar_el1,{}",in(reg)core::ptr::addr_of!(user_vectors),options(nostack));
        }
        let flags = 0x7c7 | (1u64 << 53);
        let entry = if let Some(img) = image {
            write_volatile(l3.add(2), 0x40130000 | flags);
            write_volatile(l3.add(3), 0x40131000 | flags);
            img.entry
        } else {
            write_volatile(l3, 0x40104000 | flags);
            USER_BASE - 8192
        };
        write_volatile(l3.add(1), page.as_mut_ptr() as u64 | 0x747 | (3 << 53));
        invalidate();
        let ctl: u64;
        asm!("mrs {},cntp_ctl_el0",out(reg)ctl);
        let fresh = ctl & 1 == 0;
        wr(CPU + 4, 0xa0);
        wr(DIST + 0x184, 2);
        barrier();
        if fresh {
            arm()
        }
        let resume = frame.resume;
        let result = enter_worker(kind, n, entry, frame, resume);
        frame.resume = usize::from(result == 2);
        if result == 2 {
            service()
        }
        if fresh {
            park()
        }
        wr(CPU + 4, 0xff);
        wr(DIST + 0x104, 2);
        barrier();
        for i in 0..4 {
            write_volatile(l3.add(i), 0);
        }
        invalidate();
        result
    }
}

global_asm!(include_str!("arm64-mem.S"));
