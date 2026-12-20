// Pure cooperative event scheduler. One bounded dispatch per due job per pass.
pub const CAP: usize = 16;
pub const MS: u32 = 50;
#[derive(Clone, Copy)]
pub struct Job {
    pub id: u32,
    pub due: u64,
    pub period: u32,
    pub audit: Option<u8>,
    bytes: [u8; 96],
    len: u8,
}
impl Job {
    pub fn message(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len as usize]).unwrap()
    }
}
pub struct Queue {
    slots: [Option<Job>; CAP],
}
impl Queue {
    pub fn new() -> Self {
        Self { slots: [None; CAP] }
    }
    pub fn list(&self) -> impl Iterator<Item = &Job> {
        self.slots.iter().flatten()
    }
    pub fn insert(
        &mut self,
        id: u32,
        now: u64,
        delay: u32,
        repeat: bool,
        msg: &str,
    ) -> Result<(), &'static str> {
        if !(MS..=3_600_000).contains(&delay) || msg.is_empty() || msg.len() > 96 {
            return Err("use 50..3600000 ms and 1..96 bytes");
        }
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.is_none())
            .ok_or("queue full")?;
        let ticks = delay.div_ceil(MS);
        let mut bytes = [0; 96];
        bytes[..msg.len()].copy_from_slice(msg.as_bytes());
        *slot = Some(Job {
            id,
            due: now + ticks as u64,
            period: if repeat { ticks } else { 0 },
            audit: None,
            bytes,
            len: msg.len() as u8,
        });
        Ok(())
    }
    pub fn audit(&mut self, id: u32) {
        if let Some(job) = self.slots.iter_mut().flatten().find(|j| j.id == id) {
            job.audit = Some(0);
        }
    }
    pub fn remove(&mut self, id: u32) -> bool {
        if let Some(s) = self
            .slots
            .iter_mut()
            .find(|s| s.is_some_and(|j| j.id == id))
        {
            *s = None;
            true
        } else {
            false
        }
    }
    pub fn pop_due(&mut self, now: u64) -> Option<Job> {
        let s = self
            .slots
            .iter_mut()
            .filter(|s| s.is_some_and(|j| j.due <= now))
            .min_by_key(|s| {
                let j = s.as_ref().unwrap();
                (j.due, j.id)
            })?;
        let job = s.take().unwrap();
        if let Some(index) = job.audit {
            if index < 14 {
                *s = Some(Job {
                    audit: Some(index + 1),
                    due: now + 1,
                    ..job
                })
            }
        } else if job.period > 0 {
            let period = job.period as u64;
            // Coalesce missed periods instead of replaying a burst.
            *s = Some(Job {
                due: now + period - (now - job.due) % period,
                ..job
            });
        }
        Some(job)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordered_and_once() {
        let mut q = Queue::new();
        q.insert(3, 0, 101, false, "last").unwrap();
        q.insert(2, 0, 100, false, "second").unwrap();
        q.insert(1, 0, 100, false, "first").unwrap();
        assert!(q.pop_due(1).is_none());
        assert_eq!(q.pop_due(2).unwrap().message(), "first");
        assert_eq!(q.pop_due(2).unwrap().id, 2);
        assert!(q.pop_due(2).is_none());
        assert_eq!(q.pop_due(3).unwrap().id, 3);
        assert!(q.pop_due(4).is_none());
    }
    #[test]
    fn periodic() {
        let mut q = Queue::new();
        q.insert(1, 0, 100, true, "test").unwrap();
        assert_eq!(q.pop_due(7).unwrap().id, 1);
        assert!(q.pop_due(7).is_none());
        assert_eq!(q.pop_due(8).unwrap().id, 1);
        assert!(q.remove(1));
        assert!(!q.remove(1));
        assert!(q.pop_due(99).is_none());
    }
    #[test]
    fn slices() {
        let mut q = Queue::new();
        q.insert(1, 0, 50, false, "audit").unwrap();
        q.audit(1);
        for i in 0..15 {
            assert_eq!(q.pop_due(i + 1).unwrap().audit, Some(i as u8));
            assert!(q.pop_due(i + 1).is_none());
        }
        assert_eq!(q.list().count(), 0);
    }
    #[test]
    fn limits() {
        let mut q = Queue::new();
        assert!(core::mem::size_of::<Queue>() <= 4096);
        assert!(q.insert(1, 0, 0, true, "x").is_err());
        assert!(q.insert(1, 0, 50, true, &"x".repeat(97)).is_err());
        for i in 1..=16 {
            q.insert(i, 0, 50, false, "x").unwrap()
        }
        assert!(q.insert(17, 0, 50, false, "x").is_err());
        assert!(q.remove(6));
        assert!(q.insert(17, 0, 50, false, "x").is_ok());
    }
}
