// Minimal ELF64 profile for immutable, statically linked user runtimes.
#![forbid(unsafe_code)]
pub const CAP: usize = 8192;
pub struct Image<'a> {
    code: &'a [u8],
    entry: usize,
}
impl Image<'_> {
    pub fn entry(&self) -> usize {
        self.entry
    }
    pub fn code(&self) -> &[u8] {
        self.code
    }
}
pub fn parse(file: &[u8], machine: u16, base: usize) -> Option<Image<'_>> {
    let h = file.get(..120)?;
    let u16at = |i: usize| u16::from_le_bytes(h[i..i + 2].try_into().unwrap());
    let u32at = |i: usize| u32::from_le_bytes(h[i..i + 4].try_into().unwrap());
    let word = |i: usize| u64::from_le_bytes(h[i..i + 8].try_into().unwrap()) as usize;
    if &h[..7] != b"\x7fELF\x02\x01\x01"
        || !matches!(machine, 62 | 183)
        || u16at(16) != 2
        || u16at(18) != machine
        || u32at(20) != 1
        || word(32) != 64
        || u16at(52) != 64
        || u16at(54) != 56
        || u16at(56) != 1
        || u32at(64) != 1
        || u32at(68) != 5
        || word(80) != base
        || word(88) != base
    {
        return None;
    }
    let (entry, off, size, align) = (word(24), word(72), word(96), word(112));
    if off < 120
        || size == 0
        || size > CAP
        || size != word(104)
        || !align.is_power_of_two()
        || off % align != base % align
        || entry.checked_sub(base)? >= size
        || (machine == 183 && (entry % 4 != 0 || entry.checked_add(4)? > base.checked_add(size)?))
    {
        return None;
    }
    Some(Image {
        entry,
        code: file.get(off..off.checked_add(size)?)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(machine: u16) -> Vec<u8> {
        let mut x = vec![0u8; 128];
        x[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        for (offset, v) in [
            (16, 2u16),
            (18, machine),
            (20, 1),
            (24, 4096),
            (32, 64),
            (52, 64),
            (54, 56),
            (56, 1),
            (64, 1),
            (68, 5),
            (72, 120),
            (80, 4096),
            (88, 4096),
            (96, 8),
            (104, 8),
            (112, 8),
        ] {
            x[offset..offset + 2].copy_from_slice(&v.to_le_bytes())
        }
        x
    }
    #[test]
    fn only_file_backed_bytes() {
        let mut file = sample(62);
        file.extend_from_slice(b"metadata");
        let img = parse(&file, 62, 4096).unwrap();
        assert_eq!(img.entry(), 4096);
        assert_eq!(img.code(), &file[120..128]);
    }
    #[test]
    fn reject_truncations() {
        let x = sample(183);
        for end in 0..x.len() {
            assert!(parse(&x[..end], 183, 4096).is_none())
        }
    }
    #[test]
    fn reject_mismatch_and_extra_headers() {
        let x = sample(183);
        assert!(parse(&x, 62, 4096).is_none());
        assert!(parse(&x, 183, 8192).is_none());
        for i in [0, 4, 5, 6, 16, 18, 20, 32, 52, 54, 56, 64, 68, 80, 88] {
            let mut changed = x.clone();
            changed[i] ^= 3;
            assert!(parse(&changed, 183, 4096).is_none(), "{i}");
        }
    }
    #[test]
    fn reject_writable_or_non_executable() {
        for flag in [0, 1, 2, 3, 4, 6, 7, 255] {
            let mut x = sample(62);
            x[68] = flag;
            assert!(parse(&x, 62, 4096).is_none())
        }
    }
    #[test]
    fn reject_invalid_ranges() {
        for (i, v) in [
            (24, 4095u64),
            (24, 4097),
            (24, 4104),
            (72, u64::MAX - 7),
            (72, 0),
            (96, 0),
            (96, 8193),
            (104, 9),
            (112, 16),
            (112, 3),
        ] {
            let mut x = sample(183);
            x[i..i + 8].copy_from_slice(&v.to_le_bytes());
            assert!(parse(&x, 183, 4096).is_none(), "{i} {v}");
        }
    }
}
