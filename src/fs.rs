// Wildlight FS v1. A logical file owns two independent, alternating sectors.
pub type Sector = [u8; 512];
type Result<T> = core::result::Result<T, &'static str>;
pub const DIRS: &[&str] = &[
    "/system",
    "/system/policies",
    "/user",
    "/memory",
    "/memory/daily",
    "/memory/people",
    "/memory/projects",
    "/memory/nodes",
    "/memory/synapses",
    "/agents",
    "/skills",
    "/models",
    "/tasks",
    "/logs",
    "/tmp",
];
pub const FILES: usize = 64;
const INTENTS: usize = 16;
const START: u16 = 256;
const DATA: usize = 80;
const MAX: usize = 508 - DATA;
pub struct Fs {
    slots: [Sector; FILES],
    pub disk: bool,
    pub degraded: bool,
    pub blocked: bool,
    pending: Option<(usize, Sector)>,
}
fn crc(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for b in bytes {
        c ^= *b as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ ((0u32.wrapping_sub(c & 1)) & 0xedb88320);
        }
    }
    !c
}
fn number(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}
fn gen(s: &Sector) -> u32 {
    number(&s[4..])
}
pub fn name(s: &Sector) -> &str {
    core::str::from_utf8(&s[16..16 + s[9] as usize]).unwrap()
}
pub fn text(s: &Sector) -> &str {
    core::str::from_utf8(&s[DATA..DATA + u16::from_le_bytes([s[10], s[11]]) as usize]).unwrap()
}
fn legal(path: &str) -> bool {
    let Some((dir, file)) = path.rsplit_once('/') else {
        return false;
    };
    DIRS.contains(&dir)
        && path.len() <= 64
        && !file.is_empty()
        && !file.starts_with('.')
        && !DIRS.contains(&path)
        && file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
}
fn valid(s: &Sector, i: usize, copy: u32) -> bool {
    if &s[..4] != b"WLF1"
        || s[8] as usize != i
        || gen(s) % 2 != copy
        || s[9] > 64
        || crc(&s[..508]) != number(&s[508..])
    {
        return false;
    }
    let size = u16::from_le_bytes([s[10], s[11]]) as usize;
    if size > MAX
        || !s[16..80].is_ascii()
        || !s[DATA..DATA + size]
            .iter()
            .all(|b| matches!(b, 32..=126 | 10))
    {
        return false;
    }
    let n = name(s);
    if n.is_empty() {
        return size == 0;
    }
    if i >= 60 || !legal(n) || n.starts_with("/tmp/") {
        return false;
    }
    if i < INTENTS {
        s[12] >= 1 && s[12] <= 3 && size <= 96
    } else {
        s[12] == 0 && !reserved(n)
    }
}
fn reserved(p: &str) -> bool {
    p.starts_with("/memory/daily/entry-") || p.starts_with("/tasks/entry-")
}
fn make(index: usize, generation: u32, path: &str, value: &str, kind: u8) -> Sector {
    let mut s = [0; 512];
    s[..4].copy_from_slice(b"WLF1");
    s[4..8].copy_from_slice(&generation.to_le_bytes());
    s[8] = index as u8;
    s[9] = path.len() as u8;
    s[10..12].copy_from_slice(&(value.len() as u16).to_le_bytes());
    s[12] = kind;
    s[16..16 + path.len()].copy_from_slice(path.as_bytes());
    s[DATA..DATA + value.len()].copy_from_slice(value.as_bytes());
    let sum = crc(&s[..508]);
    s[508..].copy_from_slice(&sum.to_le_bytes());
    s
}
impl Fs {
    pub fn new() -> Self {
        Self {
            slots: [[0; 512]; FILES],
            disk: false,
            blocked: false,
            degraded: false,
            pending: None,
        }
    }
    pub fn mount(&mut self, read: impl Fn(u16) -> Option<Sector>) -> Result<()> {
        let Some(header) = read(255) else {
            return Ok(());
        };
        if &header[..16] != b"WILDLIGHT-FS-01!" || crc(&header[..508]) != number(&header[508..]) {
            return Ok(());
        }
        self.blocked = true;
        let mut gap = false;
        for i in 0..FILES {
            let base = START + 2 * i as u16;
            let a = read(base).ok_or("read fault")?;
            let b = read(base + 1).ok_or("read fault")?;
            let s = match (valid(&a, i, 0), valid(&b, i, 1)) {
                (true, true) => {
                    if gen(&a) > gen(&b) {
                        a
                    } else {
                        b
                    }
                }
                (true, false) => {
                    self.degraded = true;
                    a
                }
                (false, true) => {
                    self.degraded = true;
                    b
                }
                _ => return Err("no valid copy"),
            };
            if !name(&s).is_empty() && self.find(name(&s)).is_some() {
                return Err("duplicate name");
            }
            if i < INTENTS {
                if name(&s).is_empty() {
                    if gen(&s) > 1 {
                        return Err("bad entry generation");
                    }
                    gap = true
                } else if gap || name(&s) != entry_path(i, s[12] == 2).as_str() {
                    return Err("invalid history");
                }
            }
            self.slots[i] = s;
        }
        self.disk = true;
        self.blocked = false;
        Ok(())
    }
    // Each cooperative slice compares four mounted sectors against the
    // current in-memory version. Never inspect the volatile scratch slots.
    pub fn check_group(&self, group: usize, read: impl Fn(u16) -> Option<Sector>) -> bool {
        self.disk
            && group < 15
            && (4 * group..4 * group + 4).all(|i| {
                let current = &self.slots[i];
                let lba = START + 2 * i as u16 + (gen(current) % 2) as u16;
                read(lba).as_ref() == Some(current)
            })
    }
    pub fn files(&self) -> impl Iterator<Item = &Sector> {
        self.slots.iter().filter(|s| !name(s).is_empty())
    }
    pub fn find(&self, path: &str) -> Option<&Sector> {
        self.files().find(|s| name(s) == path)
    }
    pub fn cancel(&mut self) {
        self.pending = None
    }
    pub fn prepare(&mut self, path: &str, value: Option<&str>) -> Result<()> {
        self.cancel();
        if !legal(path) || reserved(path) {
            return Err("invalid or reserved path");
        }
        if value.is_some_and(|v| v.len() > MAX || !v.bytes().all(|b| matches!(b, 32..=126 | 10))) {
            return Err("invalid data or file full");
        }
        let tmp = path.starts_with("/tmp/");
        let range = if tmp { 60..64 } else { INTENTS..60 };
        let old = range.clone().find(|&i| name(&self.slots[i]) == path);
        if old.is_none() && value.is_none() {
            return Err("file not found");
        }
        let i = old
            .or_else(|| range.clone().find(|&i| name(&self.slots[i]).is_empty()))
            .ok_or("directory full")?;
        let g = gen(&self.slots[i])
            .checked_add(1)
            .ok_or("generation limit")?;
        self.pending = Some((
            i,
            make(
                i,
                g,
                if value.is_some() { path } else { "" },
                value.unwrap_or(""),
                0,
            ),
        ));
        Ok(())
    }
    pub fn append(&mut self, path: &str, line: &str) -> Result<()> {
        self.cancel();
        let mut buf = [0; MAX];
        let before = self.find(path).map(text).unwrap_or("");
        let offset = before.len() + usize::from(!before.is_empty());
        if offset + line.len() > MAX {
            return Err("file full");
        }
        buf[..before.len()].copy_from_slice(before.as_bytes());
        if offset > 0 {
            buf[offset - 1] = 10;
        }
        buf[offset..offset + line.len()].copy_from_slice(line.as_bytes());
        self.prepare(
            path,
            Some(core::str::from_utf8(&buf[..offset + line.len()]).unwrap()),
        )
    }
    pub fn stage_entry(&mut self, i: usize, k: u8, value: &str) {
        let path = entry_path(i, k == 2);
        self.pending = Some((i, make(i, gen(&self.slots[i]) + 1, path.as_str(), value, k)));
    }
    pub fn confirm(&mut self, write: impl Fn(u16, &Sector) -> bool) -> Result<bool> {
        let Some((i, s)) = self.pending.take() else {
            return Ok(false);
        };
        if self.blocked {
            return Err("writes disabled");
        }
        if self.disk && i < 60 && !write(START + 2 * i as u16 + (gen(&s) % 2) as u16, &s) {
            self.blocked = true;
            return Err("disk fault - reboot to verify");
        }
        self.slots[i] = s;
        Ok(true)
    }
}
struct Path([u8; 32], usize);
impl Path {
    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.0[..self.1]).unwrap()
    }
}
fn entry_path(i: usize, task: bool) -> Path {
    let prefix = if task {
        "/tasks/entry-"
    } else {
        "/memory/daily/entry-"
    };
    let mut p = Path([0; 32], prefix.len() + 5);
    p.0[..prefix.len()].copy_from_slice(prefix.as_bytes());
    p.0[prefix.len()..p.1].copy_from_slice(&[
        48 + ((i + 1) / 10) as u8,
        48 + ((i + 1) % 10) as u8,
        b'.',
        b'm',
        b'd',
    ]);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audit_fails_on_mismatch() {
        let mut fs = Fs::new();
        fs.disk = true;
        assert!(fs.check_group(14, |lba| {
            assert!(lba < 376);
            Some([0; 512])
        }));
        assert!(!fs.check_group(0, |_| Some([1; 512])));
        assert!(!fs.check_group(1, |_| None));
    }
    #[test]
    fn crc_vector() {
        assert_eq!(crc(b"123456789"), 0xcbf43926)
    }
    #[test]
    fn paths_and_bounds() {
        let mut fs = Fs::new();
        for p in [
            "/user/../x",
            "/memory/daily",
            "/user/.hidden",
            "/tasks/entry-01.md",
            "/etc/test",
            "/user/",
        ] {
            assert!(fs.prepare(p, Some("bad")).is_err());
        }
        fs.prepare("/user/test", Some(&"a".repeat(MAX))).unwrap();
        assert_eq!(fs.confirm(|_, _| panic!()), Ok(true));
        assert!(fs.append("/user/test", "extra").is_err());
        assert_eq!(text(fs.find("/user/test").unwrap()).len(), MAX);
        assert_eq!(fs.confirm(|_, _| panic!()), Ok(false));
    }
    #[test]
    fn failure_blocks_writes() {
        let mut fs = Fs::new();
        fs.disk = true;
        fs.prepare("/user/file", Some("text")).unwrap();
        assert!(fs.confirm(|_, _| false).is_err());
        assert!(fs.find("/user/file").is_none());
        assert!(fs.blocked);
    }
    #[test]
    fn tmp_never_writes() {
        let mut fs = Fs::new();
        fs.disk = true;
        for i in 0..4 {
            fs.prepare(&format!("/tmp/{i}"), Some("x")).unwrap();
            fs.confirm(|_, _| panic!()).unwrap();
        }
        assert!(fs.prepare("/tmp/full", Some("x")).is_err());
    }
}
