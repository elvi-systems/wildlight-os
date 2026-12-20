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
6: mov eax,[0x2a000]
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
 push 0x1b
 push 0x402000
 push 2
 push 0x23
 push 0x400000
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
    fn enter_worker(kind: usize, len: usize) -> usize;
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

    write_volatile(0x9000 as *mut u64, 0xa000u64 | 5);
    asm!("rdmsr","or eax,0x800","wrmsr","mov rax,cr3","mov cr3,rax",in("ecx")0xc0000080u32,out("eax")_,out("edx")_,options(nostack));
}
pub fn dispatch(page: &mut [u8; 4096], kind: usize, n: usize) -> bool {
    unsafe {
        if n == 0
            || n > 96
            || page.as_ptr() as usize % 4096 != 0
            || core::arch::x86_64::__cpuid(0x80000001).edx & (1 << 20) == 0
        {
            return false;
        }
        if read_volatile(0x3010 as *const u64) == 0 {
            user_init()
        }
        let pte = 0x9008 as *mut u64;
        write_volatile(pte, page.as_mut_ptr() as u64 | 7 | (1 << 63));
        asm!("invlpg [0x401000]", options(nostack));
        let result = enter_worker(kind, n);
        write_volatile(pte, 0);
        asm!("invlpg [0x401000]", options(nostack));
        result == 1
    }
}
