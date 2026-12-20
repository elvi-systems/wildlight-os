// Legacy PCI I/O transport, bus 0 function 0, BIOS-assigned BAR and INTx.
use crate::platform::{input, out};
use core::{
    arch::{asm, global_asm},
    ptr::write_volatile,
};
pub const HEADER: usize = 10;
pub const DMA: usize = 0x100000;
fn read(p: u16) -> u32 {
    unsafe {
        let v: u32;
        asm!("in eax,dx",in("dx")p,out("eax")v);
        v
    }
}
fn write(p: u16, v: u32) {
    unsafe { asm!("out dx,eax",in("dx")p,in("eax")v) }
}
fn word(p: u16, v: u16) {
    unsafe { asm!("out dx,ax",in("dx")p,in("ax")v) }
}
fn config(slot: u32, reg: u32) -> u32 {
    write(0xcf8, 0x80000000 | (slot << 11) | reg);
    read(0xcfc)
}
global_asm!(
    r#"
.text
.global net_irq
net_irq:
 push rax
 push rdx
 mov dx,[0x5028]
 in al,dx
 inc qword ptr [0x5020]
 mov al,0x20
 out 0xa0,al
 out 0x20,al
 pop rdx
 pop rax
 iretq
"#
);
extern "C" {
    fn net_irq();
}
pub struct Device {
    io: u16,
    irq: u8,
}
impl Device {
    pub fn open() -> Option<(Self, [u8; 6])> {
        let slot = (0..32).find(|&s| config(s, 0) == 0x10001af4)?;
        let bar = config(slot, 0x10);
        let irq = config(slot, 0x3c) as u8;
        if bar & 1 == 0 || !(0x100..=0xffe1).contains(&bar) || !(9..=11).contains(&irq) {
            return None;
        }
        let io = (bar as u16) & !3;
        let cmd = config(slot, 4) as u16;
        word(0xcfc, (cmd | 5) & !1024);
        out(io + 18, 0);
        if input(io + 18) != 0 {
            return None;
        }
        out(io + 18, 3);
        if read(io) & 32 == 0 {
            return None;
        }
        write(io + 4, 32);
        let mac = core::array::from_fn(|i| input(io + 20 + i as u16));
        Some((Self { io, irq }, mac))
    }
    pub fn size(&self, q: u16) -> usize {
        word(self.io + 14, q);
        unsafe {
            let v: u16;
            asm!("in ax,dx",in("dx")self.io+12,out("ax")v);
            v as usize
        }
    }
    pub fn attach(&self, r: &super::Ring) {
        write(self.io + 8, (r.addr >> 12) as u32)
    }
    pub fn start(&self) {
        unsafe {
            let addr = net_irq as *const () as u64;
            let gate = (0x4200 + self.irq as usize * 16) as *mut u64;
            write_volatile(
                gate,
                (addr & 65535) | 0x8e0000080000 | ((addr & 0xffff0000) << 32),
            );
            write_volatile(gate.add(1), 0);
            write_volatile(0x5028 as *mut u16, self.io + 19);
        }
        out(self.io + 18, 7);
        out(0xa1, !(1 << (self.irq - 8)));
        out(0x21, input(0x21) & !4);
    }
    pub fn kick(&self, q: u16) {
        word(self.io + 16, q)
    }
    pub fn stop(&self) {
        out(0x21, input(0x21) | 4);
        out(0xa1, 255);
        out(self.io + 18, 0);
    }
}
pub const MAX: usize = 256;
pub const RING: usize = 12288;
pub const ALIGN: usize = 4096;
