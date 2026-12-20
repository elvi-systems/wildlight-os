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
 mov byte ptr [0x5018],0
 test byte ptr [rsp+8],3
 jnz preempt_user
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
        for i in 0..6 {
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
    unsafe { write_volatile(0x5018 as *mut u8, 0) }
    out(0x21, input(0x21) | 1);
    out(0x43, 0x30);
}
pub(crate) fn enable_timer() {
    out(0x21, input(0x21) & !1);
    // Consume an old edge from BIOS or a cancelled interval before
    // sampling the starting tick. IRQ0 has highest PIC priority.
    unsafe { asm!("sti; nop; nop; cli", options(nostack)) }
}
pub(crate) fn arm() {
    unsafe { write_volatile(0x5018 as *mut u8, 1) }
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

pub const ARENA: usize = 0x32000;
pub const STORAGE: &str = "IDE persistent";
pub const PORT: &str = "COM1 115200";
pub fn service() {
    unsafe { asm!("sti; nop; cli", options(nostack)) }
}
pub fn wait() {
    unsafe { asm!("sti; hlt; cli", options(nostack)) }
}

// Fixed, stackless workers. The low 2 MiB identity leaf remains supervisor-only.
// Page table 0x9000 exposes a read-only code page and one private NX page.
global_asm!(
    r#"
.section .worker,"ax"
 mov edx,0x401000
 cmp edi,2
 je 4f
 cmp edi,3
 je 5f
 cmp edi,4
 je 6f
 inc dword ptr [rdx+96]
 test edi,edi
 jz 3f
1:
 mov al,[rdx]
 sub al,97
 cmp al,25
 ja 2f
 sub byte ptr [rdx],32
2:
 inc edx
 dec esi
 jnz 1b
3:
 int 128
 ud2
4: mov eax,[0x10000]
 jmp 3b
5: mov byte ptr [0x400000],0
 jmp 3b
6: mov eax,[0x3b000]
 jmp 3b

.text
.global enter_worker
enter_worker:
 push rbp
 push rbx
 push r12
 push r13
 push r14
 push r15
 mov [0x6104],rsp
 mov [0x6200],rcx
 test r8,r8
 jnz resume_user
 push 0x1b
 push 0x401ff8
 push 0x202
 push 0x23
 push rdx
 xor eax,eax
 xor ebx,ebx
 xor ecx,ecx
 xor edx,edx
 xor ebp,ebp
 xor r8d,r8d
 xor r9d,r9d
 xor r10d,r10d
 xor r11d,r11d
 xor r12d,r12d
 xor r13d,r13d
 xor r14d,r14d
 xor r15d,r15d
 iretq
// Same layout as the fifteen saved registers followed by the CPU frame.
resume_user:
 mov rsi,rcx
 fxrstor64 [rsi+160]
 sub rsp,160
 mov rdi,rsp
 mov ecx,20
 rep movsq
 pop r15
 pop r14
 pop r13
 pop r12
 pop r11
 pop r10
 pop r9
 pop r8
 pop rbp
 pop rdi
 pop rsi
 pop rdx
 pop rcx
 pop rbx
 pop rax
 iretq
preempt_user:
 push rax
 push rbx
 push rcx
 push rdx
 push rsi
 push rdi
 push rbp
 push r8
 push r9
 push r10
 push r11
 push r12
 push r13
 push r14
 push r15
 cld
 mov rdi,[0x6200]
 fxsave64 [rdi+160]
 mov rsi,rsp
 mov ecx,20
 rep movsq
 mov al,0x20
 out 0x20,al
 mov eax,2
 jmp return_kernel
.global worker_done
worker_done:
 mov eax,1
 jmp 7f
.global worker_fault
worker_fault:
 test byte ptr [rsp+16],3
 jz 8f
 xor eax,eax
7:
return_kernel:
 cld
 mov dx,16
 mov ss,dx
 mov ds,dx
 mov es,dx
 mov rsp,[0x6104]
 pop r15
 pop r14
 pop r13
 pop r12
 pop rbx
 pop rbp
 ret
8: cli
 hlt
 jmp 8b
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
    fn worker_done();
    fn worker_fault();
    static worker_start: u8;
    static worker_end: u8;
}
unsafe fn user_init() {
    let gdt = [
        0u64,
        0x00af9a000000ffff,
        0x00cf92000000ffff,
        0x00cff2000000ffff,
        0x00affa000000ffff,
        0x0000890061000067,
        0,
    ];
    core::ptr::copy_nonoverlapping(gdt.as_ptr(), 0x6000 as *mut u64, 7);
    core::ptr::write_bytes(0x6100 as *mut u8, 0, 104);
    write_volatile(0x6166 as *mut u16, 104);
    let gdtr = [55u16, 0x6000, 0, 0, 0];
    asm!("lgdt [{}]","ltr ax",in(reg)gdtr.as_ptr(),in("ax")40u16,options(nostack));
    for (vector, f, attr) in [
        (128, worker_done as *const (), 0xee00),
        (14, worker_fault as *const (), 0x8e00),
    ] {
        let entry = (0x4000 + vector * 16) as *mut u64;
        let addr = f as u64;
        write_volatile(
            entry,
            (addr & 65535) | (8 << 16) | ((attr as u64) << 32) | ((addr & 0xffff0000) << 32),
        );
        write_volatile(entry.add(1), 0);
    }
    core::ptr::write_bytes(0x9000 as *mut u64, 0, 512);
    write_volatile(0x1000 as *mut u64, 0x2007);
    write_volatile(0x2000 as *mut u64, 0x3007);
    write_volatile(0x3010 as *mut u64, 0x9007);
    // Pack the image tightly. Only expose an isolated, zero-padded copy.
    let src = core::ptr::addr_of!(worker_start);
    let size = core::ptr::addr_of!(worker_end) as usize - src as usize;
    let code = 0xa000 as *mut u8;
    core::ptr::write_bytes(code, 0, 4096);
    core::ptr::copy_nonoverlapping(src, code, size);

    asm!("rdmsr","or eax,0x800","wrmsr","mov rax,cr3","mov cr3,rax",in("ecx")0xc0000080u32,out("eax")_,out("edx")_,options(nostack));
}
pub const USER_BASE: usize = 0x402000;
pub const MACHINE: u16 = 62;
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
        let code = 0x30000 as *mut u8;
        core::ptr::write_bytes(code, 0, crate::elf::CAP);
        core::ptr::copy_nonoverlapping(img.code().as_ptr(), code, img.code().len());
    }
    Installed { entry: img.entry() }
}
pub fn slice(page: &mut [u8; 4096], image: &Installed, frame: &mut Frame) -> usize {
    enter(page, USER_BASE - 4096, 1, Some(image), frame)
}
#[repr(C, align(16))]
pub struct Frame {
    // 15 GPRs, IRET frame and 512 aligned FXSAVE bytes.
    words: [u64; 84],
    resume: usize,
}
impl Frame {
    pub const fn new() -> Self {
        Self {
            words: [0; 84],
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
    unsafe {
        if n == 0
            || n > 96
            || page.as_ptr() as usize % 4096 != 0
            || core::arch::x86_64::__cpuid(0x80000001).edx & (1 << 20) == 0
        {
            return 0;
        }
        if read_volatile(0x3010 as *const u64) == 0 {
            user_init()
        }
        let pt = 0x9000 as *mut u64;
        let entry = if let Some(img) = image {
            write_volatile(pt.add(2), 0x30005);
            write_volatile(pt.add(3), 0x31005);
            img.entry
        } else {
            write_volatile(pt, 0xa005);
            USER_BASE - 8192
        };
        let pte = pt.add(1);
        write_volatile(pte, page.as_mut_ptr() as u64 | 7 | (1 << 63));
        asm!("mov rax,cr3","mov cr3,rax",out("rax")_,options(nostack));
        let fresh = read_volatile(0x5018 as *const u8) == 0;
        if fresh {
            enable_timer();
            arm()
        }
        let mask = input(0x21);
        out(0x21, 0xfe);
        let resume = frame.resume;
        let result = enter_worker(kind, n, entry, frame, resume);
        frame.resume = usize::from(result == 2);
        out(0x21, mask);
        if fresh {
            park()
        }
        for i in 0..4 {
            write_volatile(pt.add(i), 0);
        }
        asm!("mov rax,cr3","mov cr3,rax",out("rax")_,options(nostack));
        result
    }
}

global_asm!(include_str!("x86-mem.S"));
