// One-sector LBA28 PIO for the primary IDE master. No discovery or formatting.
use super::{fs::Sector, input, out};
use core::arch::asm;

fn wait(drq: bool) -> bool {
    for _ in 0..500_000 {
        let s = input(0x1f7);
        if s == 0 || s == 0xff {
            return false;
        }
        if s & 0x80 == 0 {
            if s & 0x21 != 0 {
                return false;
            }
            if (s & 8 != 0) == drq {
                return true;
            }
        }
        core::hint::spin_loop()
    }
    false
}
fn delay() {
    for _ in 0..4 {
        input(0x3f6);
    }
}
fn begin(lba: u16, cmd: u8) -> bool {
    out(0x1f6, 0xe0);
    delay();
    if !wait(false) {
        return false;
    }
    out(0x1f2, 1);
    out(0x1f3, lba as u8);
    out(0x1f4, (lba >> 8) as u8);
    out(0x1f5, 0);
    out(0x1f7, cmd);
    delay();
    wait(true)
}
pub fn read(lba: u16) -> Option<Sector> {
    if !begin(lba, 0x20) {
        return None;
    }
    let mut data = [0; 512];
    for word in data.chunks_exact_mut(2) {
        let v: u16;
        unsafe { asm!("in ax,dx",in("dx")0x1f0u16,out("ax")v,options(nostack,nomem)) };
        word.copy_from_slice(&v.to_le_bytes());
    }
    delay();
    wait(false).then_some(data)
}
pub fn write(lba: u16, data: &Sector) -> bool {
    if !(256..384).contains(&lba) || !begin(lba, 0x30) {
        return false;
    }
    for word in data.chunks_exact(2) {
        let v = u16::from_le_bytes([word[0], word[1]]);
        unsafe { asm!("out dx,ax",in("dx")0x1f0u16,in("ax")v,options(nostack,nomem)) }
    }
    delay();
    if !wait(false) {
        return false;
    }
    out(0x1f7, 0xe7);
    delay();
    wait(false) && read(lba).as_ref() == Some(data)
}
