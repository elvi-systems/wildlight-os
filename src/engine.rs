// Portable state machine. No devices, heap, allocator or ambient authority.
pub const LIMIT: usize = 16;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Note,
    Task,
    Mark,
}
#[derive(Clone, Copy)]
pub struct Entry {
    pub kind: Kind,
    data: [u8; 96],
    len: usize,
}
impl Entry {
    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.data[..self.len]).unwrap()
    }
}
pub struct Memory {
    entries: [Entry; LIMIT],
    count: usize,
    pending: Option<Entry>,
}
impl Memory {
    pub fn new() -> Self {
        Self {
            entries: [Entry {
                kind: Kind::Mark,
                data: [0; 96],
                len: 0,
            }; LIMIT],
            count: 0,
            pending: None,
        }
    }
    pub fn list(&self) -> &[Entry] {
        &self.entries[..self.count]
    }
    pub fn propose(&mut self, line: &str) -> Result<Entry, &'static str> {
        self.pending = None;
        let (verb, text) = line.split_once(' ').unwrap_or((line, ""));
        let text = text.trim();
        let kind = match verb {
            "note" if !text.is_empty() => Kind::Note,
            "task" if !text.is_empty() => Kind::Task,
            "mark" if text.is_empty() => Kind::Mark,
            _ => return Err("unknown intent"),
        };
        self.stage(kind, text)
    }
    pub fn stage(&mut self, kind: Kind, text: &str) -> Result<Entry, &'static str> {
        self.pending = None;
        if (kind == Kind::Mark) != text.trim().is_empty() {
            return Err("invalid proposal");
        }
        if self.count == LIMIT {
            return Err("memory full");
        }
        if text.len() > 96 || text.bytes().any(|b| b < 32 || b == 127) {
            return Err("bad input");
        }
        let mut e = Entry {
            kind,
            data: [0; 96],
            len: text.len(),
        };
        e.data[..text.len()].copy_from_slice(text.as_bytes());
        self.pending = Some(e);
        Ok(e)
    }
    pub fn pending(&self) -> Option<Entry> {
        self.pending
    }
    pub fn restore(&mut self, k: u8, s: &str) {
        let mut e = Entry {
            kind: match k {
                1 => Kind::Note,
                2 => Kind::Task,
                _ => Kind::Mark,
            },
            data: [0; 96],
            len: s.len(),
        };
        e.data[..s.len()].copy_from_slice(s.as_bytes());
        self.entries[self.count] = e;
        self.count += 1;
    }
    pub fn cancel(&mut self) {
        self.pending = None
    }
    pub fn commit(&mut self) -> bool {
        if let Some(e) = self.pending.take() {
            self.entries[self.count] = e;
            self.count += 1;
            true
        } else {
            false
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_once() {
        let mut m = Memory::new();
        m.propose("task test").unwrap();
        assert!(m.list().is_empty());
        assert!(m.commit());
        assert!(!m.commit());
        assert_eq!(m.list()[0].kind, Kind::Task);
    }
    #[test]
    fn reject_stale() {
        let mut m = Memory::new();
        m.propose("note old").unwrap();
        assert!(m.propose("delete").is_err());
        assert!(!m.commit());
        m.propose("mark").unwrap();
        m.cancel();
        assert!(!m.commit())
    }
    #[test]
    fn bounds() {
        let mut m = Memory::new();
        assert!(m.propose("task ").is_err());
        assert!(m.propose(&format!("note {}", "a".repeat(97))).is_err());
        for _ in 0..LIMIT {
            m.propose("note örnek").unwrap();
            assert!(m.commit());
        }
        assert!(m.propose("mark").is_err());
        assert_eq!(m.list()[0].text(), "örnek");
    }
}
