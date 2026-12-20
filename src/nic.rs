// QEMU virtio-net split rings. DMA never targets Rust references.
// Four RX and four TX buffers. Modern MMIO permits compact split rings.
use core::{
    ptr::{read_volatile, write_volatile},
    sync::atomic::{fence, Ordering},
};
#[cfg(target_arch = "x86_64")]
#[path = "net_pci.rs"]
mod bus;
#[cfg(target_arch = "aarch64")]
#[path = "net_mmio.rs"]
mod bus;
use bus::{DMA, HEADER};
const TX: usize = DMA + bus::RING;
const BUF: usize = TX + bus::RING;
const COUNT: usize = 4;
const STRIDE: usize = 1536;
fn load<T: Copy>(p: usize) -> T {
    unsafe { read_volatile(p as *const T) }
}
fn put<T>(p: usize, v: T) {
    unsafe { write_volatile(p as *mut T, v) }
}
fn sync() {
    fence(Ordering::SeqCst)
}
struct Ring {
    addr: usize,
    n: usize,
    seen: u16,
}
impl Ring {
    fn avail(&self) -> usize {
        self.addr + 16 * self.n
    }
    fn used(&self) -> usize {
        (self.avail() + 6 + 2 * self.n).next_multiple_of(bus::ALIGN)
    }
    fn publish(&self, id: usize, len: usize) {
        let rx = self.addr == DMA;
        let desc = self.addr + 16 * id;
        put(
            desc,
            (BUF + STRIDE * (id + if rx { 0 } else { COUNT })) as u64,
        );
        put(desc + 8, len as u32);
        put(desc + 12, if rx { 2u32 } else { 0 });
        let a = self.avail();
        let pos = load::<u16>(a + 2);
        put(a + 4 + 2 * (pos as usize % self.n), id as u16);
        sync();
        put(a + 2, pos.wrapping_add(1));
        sync()
    }
    fn ready(&self) -> bool {
        load::<u16>(self.used() + 2) != self.seen
    }
    fn take(&mut self) -> Option<(usize, usize)> {
        if !self.ready() {
            return None;
        }
        sync();
        let p = self.used() + 4 + 8 * (self.seen as usize % self.n);
        self.seen = self.seen.wrapping_add(1);
        let id = load::<u32>(p) as usize;
        (id < COUNT).then(|| (id, load::<u32>(p + 4) as usize))
    }
}
pub struct Nic {
    bus: bus::Device,
    rx: Ring,
    tx: Ring,
    free: u8,
    pub mac: [u8; 6],
    pub received: u64,
    pub sent: u64,
    pub dropped: u64,
}
impl Nic {
    pub fn open() -> Option<Self> {
        let (dev, mac) = bus::Device::open()?;
        unsafe { core::ptr::write_bytes(DMA as *mut u8, 0, BUF + STRIDE * COUNT * 2 - DMA) }
        let setup = |addr, q| {
            let n = dev.size(q);
            if !(COUNT..=bus::MAX).contains(&n) || !n.is_power_of_two() {
                return None;
            }
            let ring = Ring { addr, n, seen: 0 };
            if q == 1 {
                put(ring.avail(), 1u16)
            }
            sync();
            dev.attach(&ring);
            Some(ring)
        };
        let rx = setup(DMA, 0)?;
        let tx = setup(TX, 1)?;
        for id in 0..COUNT {
            rx.publish(id, STRIDE)
        }
        dev.start();
        dev.kick(0);
        Some(Self {
            bus: dev,
            mac,
            rx,
            tx,
            free: 15,
            received: 0,
            sent: 0,
            dropped: 0,
        })
    }
    pub fn close(self) {
        self.bus.stop()
    }
    pub fn ready(&self) -> bool {
        self.rx.ready()
    }
    pub fn receive(&mut self, frame: &mut [u8]) -> Option<usize> {
        let (id, len) = self.rx.take()?;
        self.received = self.received.wrapping_add(1);
        let buf = BUF + id * STRIDE;
        let ok = (HEADER + 14..=HEADER + frame.len()).contains(&len)
            && len <= STRIDE
            && load::<u8>(buf) & 1 == 0
            && load::<u8>(buf + 1) == 0;
        if ok {
            for (i, b) in frame[..len - HEADER].iter_mut().enumerate() {
                *b = load(buf + HEADER + i)
            }
        } else {
            self.dropped = self.dropped.wrapping_add(1)
        }
        self.rx.publish(id, STRIDE);
        self.bus.kick(0);
        if ok {
            Some(len - HEADER)
        } else {
            None
        }
    }
    pub fn send(&mut self, frame: &[u8]) {
        for _ in 0..COUNT {
            let Some((id, _)) = self.tx.take() else { break };
            self.free |= 1 << id;
        }
        if self.free == 0 || frame.len() > 1514 {
            self.dropped = self.dropped.wrapping_add(1);
            return;
        }
        let id = self.free.trailing_zeros() as usize;
        self.free &= !(1 << id);
        let buf = BUF + (id + COUNT) * STRIDE;
        let n = frame.len().max(60);
        for i in 0..HEADER + n {
            put(
                buf + i,
                if i < HEADER || i >= HEADER + frame.len() {
                    0u8
                } else {
                    frame[i - HEADER]
                },
            )
        }
        self.tx.publish(id, HEADER + n);
        self.bus.kick(1);
        self.sent = self.sent.wrapping_add(1);
    }
}
