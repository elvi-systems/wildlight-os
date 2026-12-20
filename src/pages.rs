// Single-core, first-fit arena. The bitmap and peak counter live outside managed RAM.
use core::{
    cell::Cell,
    marker::PhantomData,
    mem,
    ops::{Deref, DerefMut},
    ptr,
};
pub const PAGE: usize = 4096;
pub const COUNT: usize = 15;
#[repr(align(4096))]
pub struct Region(pub [mem::MaybeUninit<u8>; PAGE * COUNT]);

pub struct Pool<'a> {
    base: *mut u8,
    taken: Cell<u16>,
    peak: Cell<u32>,
    _region: PhantomData<&'a mut Region>,
}
pub struct Owned<'p, 'a, T> {
    owner: &'p Pool<'a>,
    mask: u16,
    ptr: *mut T,
}
impl<'a> Pool<'a> {
    pub fn new(memory: &'a mut Region) -> Self {
        Self {
            base: memory.0.as_mut_ptr().cast(),
            taken: Cell::new(0),
            peak: Cell::new(0),
            _region: PhantomData,
        }
    }
    pub fn used(&self) -> u32 {
        self.taken.get().count_ones()
    }
    pub fn peak(&self) -> u32 {
        self.peak.get()
    }
    pub fn own<T>(&self, value: T) -> Option<Owned<'_, 'a, T>> {
        let n = mem::size_of::<T>().div_ceil(PAGE);
        if n == 0 || n > COUNT || mem::align_of::<T>() > PAGE {
            return None;
        }
        let bits = u16::MAX >> (16 - n);
        let busy = self.taken.get();
        let start = (0..=COUNT - n).find(|&i| busy & (bits << i) == 0)?;
        let mask = bits << start;
        self.taken.set(busy | mask);
        self.peak.set(self.peak.get().max(self.used()));
        // Region is page aligned. The run is exclusive until Owned drops.
        let p = unsafe { self.base.add(start * PAGE).cast::<T>() };
        unsafe { p.write(value) }
        Some(Owned {
            owner: self,
            mask,
            ptr: p,
        })
    }
}
impl<T> Deref for Owned<'_, '_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.ptr }
    }
}
impl<T> DerefMut for Owned<'_, '_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.ptr }
    }
}
impl<T> Drop for Owned<'_, '_, T> {
    fn drop(&mut self) {
        // Run the destructor while the pages are still reserved. Never expose
        // uninitialized memory to clients; every allocation writes a complete T.
        unsafe {
            ptr::drop_in_place(self.ptr);
        }
        self.owner.taken.set(self.owner.taken.get() & !self.mask);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_fit_and_reuse() {
        let mut r = Region([mem::MaybeUninit::uninit(); PAGE * COUNT]);
        let pool = Pool::new(&mut r);
        let first = pool.own([1u8; PAGE + 1]).unwrap();
        assert_eq!(pool.used(), 2);
        let ptr = first.ptr as usize;
        let tail = pool.own([2u8; (COUNT - 2) * PAGE]).unwrap();
        assert!(pool.own(4u8).is_none());
        drop(first);
        let reused = pool.own([3u8; PAGE + 1]).unwrap();
        assert_eq!(ptr, reused.ptr as usize);
        assert_eq!(reused[PAGE], 3);
        assert_eq!(tail[0], 2);
        drop((tail, reused));
        assert_eq!(pool.used(), 0);
        assert_eq!(pool.peak(), COUNT as u32);
        assert!(pool.own([0u8; PAGE * COUNT]).is_some());
    }
    #[test]
    fn fragmentation() {
        let mut r = Region([mem::MaybeUninit::uninit(); PAGE * COUNT]);
        let pool = Pool::new(&mut r);
        let a = pool.own([0u8; PAGE * 5]).unwrap();
        let b = pool.own([7u8; PAGE * 6]).unwrap();
        drop(a);
        assert!(pool.own([0u8; PAGE * 6]).is_none());
        drop(b);
        assert!(pool.own([0u8; PAGE * 6]).is_some());
        assert!(pool.own(()).is_none());
    }
    #[test]
    fn destructor() {
        struct Token<'a>(&'a Cell<bool>);
        impl Drop for Token<'_> {
            fn drop(&mut self) {
                self.0.set(true)
            }
        }
        let mut r = Region([mem::MaybeUninit::uninit(); PAGE * COUNT]);
        let pool = Pool::new(&mut r);
        let flag = Cell::new(false);
        drop(pool.own(Token(&flag)).unwrap());
        assert!(flag.get());
    }
}
