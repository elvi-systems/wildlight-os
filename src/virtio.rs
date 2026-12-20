// QEMU virt modern virtio-mmio, one synchronous split queue. DMA targets
// stay in reserved RAM even if a device stalls. No pointers into caller data.
use crate::{
    fs::Sector,
    platform::{rd, wr},
};
use core::{
    arch::asm,
    ptr::{read_volatile, write_volatile},
};
const STATE: usize = 0x40101100;
const DESC: usize = 0x40140000;
const AVAIL: usize = DESC + 4096;
const USED: usize = AVAIL + 4096;
const HEADER: usize = USED + 4096;
const PAYLOAD: usize = HEADER + 4096;
const STATUS: usize = PAYLOAD + 4096;
const N: usize = 8;
fn fence() {
    unsafe { asm!("dmb sy", options(nostack)) }
}
fn set16(addr: usize, x: u16) {
    unsafe { write_volatile(addr as *mut u16, x) }
}
fn get16(addr: usize) -> u16 {
    unsafe { read_volatile(addr as *const u16) }
}
fn descriptor(i: usize, addr: usize, len: u32, flags: u16, next: u16) {
    let ptr = DESC + 16 * i;
    wr(ptr, addr as u32);
    wr(ptr + 4, 0);
    wr(ptr + 8, len);
    set16(ptr + 12, flags);
    set16(ptr + 14, next);
}
fn setup() -> Option<usize> {
    wr(STATE, 0);
    let base = (0..32)
        .map(|n| 0x0a000000 + 512 * n)
        .find(|&b| rd(b) == 0x74726976 && rd(b + 4) == 2 && rd(b + 8) == 2)?;
    wr(base + 0x70, 0);
    if rd(base + 0x70) != 0 {
        return None;
    }
    wr(base + 0x70, 1);
    wr(base + 0x70, 3);
    wr(base + 0x14, 1);
    if rd(base + 0x10) & 1 == 0 {
        return None;
    }
    wr(base + 0x14, 0);
    let features = rd(base + 0x10);
    if features & 512 == 0 || features & 32 != 0 {
        return None;
    }
    // VERSION_1 and FLUSH. Refuse read-only or non-flushable storage.
    wr(base + 0x24, 1);
    wr(base + 0x20, 1);
    wr(base + 0x24, 0);
    wr(base + 0x20, 512);
    wr(base + 0x70, 11);
    if rd(base + 0x70) & 8 == 0 || rd(base + 0x100) < 384 {
        return None;
    }
    wr(base + 0x30, 0);
    if rd(base + 0x34) < N as u32 || rd(base + 0x44) != 0 {
        return None;
    }
    wr(base + 0x38, N as u32);
    for ptr in (DESC..HEADER).step_by(4) {
        wr(ptr, 0)
    }
    set16(AVAIL, 1); // no completion IRQ
    for (offset, ptr) in [(0x80, DESC), (0x90, AVAIL), (0xa0, USED)] {
        wr(base + offset, ptr as u32);
        wr(base + offset + 4, 0)
    }
    fence();
    wr(base + 0x44, 1);
    wr(base + 0x70, 15);
    wr(STATE, base as u32);
    Some(base)
}
fn request(op: u32, lba: u16, sector: &mut Sector) -> bool {
    let base = rd(STATE) as usize;
    if base == 0 {
        return false;
    }
    wr(HEADER, op);
    wr(HEADER + 4, 0);
    wr(HEADER + 8, lba as u32);
    wr(HEADER + 12, 0);
    wr(STATUS, 0xff);
    if op == 1 {
        for (i, &b) in sector.iter().enumerate() {
            unsafe { write_volatile((PAYLOAD + i) as *mut u8, b) }
        }
    }
    descriptor(0, HEADER, 16, 1, if op == 4 { 2 } else { 1 });
    descriptor(1, PAYLOAD, 512, if op == 0 { 3 } else { 1 }, 2);
    descriptor(2, STATUS, 1, 2, 0);
    let index = get16(AVAIL + 2);
    set16(AVAIL + 4 + (index as usize % N) * 2, 0);
    fence();
    set16(AVAIL + 2, index.wrapping_add(1));
    fence();
    wr(base + 0x50, 0);
    // Bound all waits. On timeout, quarantine this queue until reboot.
    // A spin count can expire before a busy host schedules the disk backend.
    // Sample only once per 256 polls. No periodic timer or idle work.
    let (start, hz): (u64, u64);
    unsafe {
        asm!("mrs {}, cntpct_el0","mrs {}, cntfrq_el0",out(reg) start,out(reg) hz,options(nostack))
    }
    let mut polls = 0u8;
    loop {
        polls = polls.wrapping_add(1);
        if polls == 0 {
            let now: u64;
            unsafe { asm!("mrs {}, cntpct_el0",out(reg) now,options(nostack)) }
            if now.wrapping_sub(start) >= hz {
                break;
            }
        }
        if get16(USED + 2) == index.wrapping_add(1) {
            fence();
            let used = USED + 4 + (index as usize % N) * 8;
            if rd(used) != 0
                || rd(STATUS) & 255 != 0
                || rd(used + 4) != if op == 0 { 513 } else { 1 }
            {
                break;
            }
            if op == 0 {
                for (i, b) in sector.iter_mut().enumerate() {
                    *b = unsafe { read_volatile((PAYLOAD + i) as *const u8) }
                }
            }
            return true;
        }
        core::hint::spin_loop();
    }
    wr(STATE, 0);
    false
}
pub fn read(lba: u16) -> Option<Sector> {
    if lba == 255 {
        setup()?;
    }
    let mut sector = [0; 512];
    request(0, lba, &mut sector).then_some(sector)
}
pub fn write(lba: u16, data: &Sector) -> bool {
    let mut block = *data;
    (256..384).contains(&lba)
        && request(1, lba, &mut block)
        && request(4, 0, &mut block)
        && read(lba).as_ref() == Some(data)
}
