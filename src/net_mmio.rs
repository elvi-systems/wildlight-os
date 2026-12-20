use crate::platform::{rd, wr};
pub const DMA: usize = 0x40150000;
pub const HEADER: usize = 12;
const GIC: usize = 0x8000000;
pub struct Device {
    io: usize,
    irq: usize,
}
impl Device {
    pub fn open() -> Option<(Self, [u8; 6])> {
        let slot = (0..32).find(|n| {
            let b = 0xa000000 + 512 * n;
            rd(b) == 0x74726976 && rd(b + 4) == 2 && rd(b + 8) == 1
        })?;
        let io = 0xa000000 + 512 * slot;
        wr(io + 0x70, 0);
        if rd(io + 0x70) != 0 {
            return None;
        }
        wr(io + 0x70, 3);
        wr(io + 0x14, 1);
        if rd(io + 0x10) & 1 == 0 {
            return None;
        }
        wr(io + 0x14, 0);
        if rd(io + 0x10) & 32 == 0 {
            return None;
        }
        wr(io + 0x24, 1);
        wr(io + 0x20, 1);
        wr(io + 0x24, 0);
        wr(io + 0x20, 32);
        wr(io + 0x70, 11);
        if rd(io + 0x70) & 8 == 0 {
            return None;
        }
        let mac = core::array::from_fn(|i| super::load(io + 0x100 + i));
        Some((Self { io, irq: 48 + slot }, mac))
    }
    pub fn size(&self, q: u16) -> usize {
        wr(self.io + 0x30, q as u32);
        if rd(self.io + 0x44) != 0 {
            return 0;
        }
        (rd(self.io + 0x34) as usize).min(8)
    }
    pub fn attach(&self, r: &super::Ring) {
        wr(self.io + 0x38, r.n as u32);
        for (reg, ptr) in [(0x80, r.addr), (0x90, r.avail()), (0xa0, r.used())] {
            wr(self.io + reg, ptr as u32);
            wr(self.io + reg + 4, 0)
        }
        wr(self.io + 0x44, 1)
    }
    pub fn start(&self) {
        super::put(GIC + 0x800 + self.irq, 1u8);
        super::put(GIC + 0x400 + self.irq, 0xb0u8);
        wr(GIC + 0x100 + self.irq / 32 * 4, 1 << (self.irq % 32));
        wr(self.io + 0x70, 15);
    }
    pub fn kick(&self, q: u16) {
        wr(self.io + 0x50, q as u32)
    }
    pub fn stop(&self) {
        wr(GIC + 0x180 + self.irq / 32 * 4, 1 << (self.irq % 32));
        wr(self.io + 0x70, 0);
    }
}
pub const MAX: usize = 8;
pub const RING: usize = 256;
pub const ALIGN: usize = 4;
