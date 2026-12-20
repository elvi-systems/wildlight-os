// Synchronous rendezvous. A single CPU dispatches a finite acyclic pipeline.
// No endpoint can address another process or select its own route.
#![forbid(unsafe_code)]
use crate::pages::{Owned, Pool, PAGE};
use core::fmt::Write;
type Result<T> = core::result::Result<T, &'static str>;
const LIMIT: usize = 4;
const MAX: usize = 96;
const KINDS: [&str; 5] = ["echo", "upper", "probe", "readonly", "foreign"];
struct Worker<'p, 'm> {
    pid: u32,
    kind: usize,
    to: Option<u32>,
    data: Owned<'p, 'm, [u8; PAGE]>,
}
pub struct Processes<'p, 'm> {
    slots: [Option<Worker<'p, 'm>>; LIMIT],
    last: u32,
}
fn id(s: &str) -> Result<u32> {
    s.parse().map_err(|_| "bad pid")
}
impl<'p, 'm> Processes<'p, 'm> {
    pub fn new() -> Self {
        Self {
            slots: [const { None }; LIMIT],
            last: 0,
        }
    }
    fn find(&self, id: u32) -> Result<usize> {
        self.slots
            .iter()
            .position(|w| w.as_ref().is_some_and(|p| p.pid == id))
            .ok_or("no process")
    }
    fn remove(&mut self, i: usize) {
        let mut dead = self.slots[i].take().unwrap();
        dead.data.fill(0);
        for p in self.slots.iter_mut().flatten() {
            if p.to == Some(dead.pid) {
                p.to = None
            }
        }
    }
    fn spawn(&mut self, name: &str, pool: &'p Pool<'m>) -> Result<u32> {
        let kind = KINDS
            .iter()
            .position(|s| *s == name)
            .ok_or("unknown worker")?;
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.is_none())
            .ok_or("process limit")?;
        let pid = self.last.checked_add(1).ok_or("pid limit")?;
        let data = pool.own([0u8; PAGE]).ok_or("no page")?;
        *slot = Some(Worker {
            pid,
            kind,
            to: None,
            data,
        });
        self.last = pid;
        Ok(pid)
    }
    fn link(&mut self, from: u32, to: u32) -> Result<()> {
        let i = self.find(from)?;
        let mut next = Some(to);
        while let Some(pid) = next {
            if pid == from {
                return Err("cycle");
            }
            next = self.slots[self.find(pid)?].as_ref().unwrap().to;
        }
        self.slots[i].as_mut().unwrap().to = Some(to);
        Ok(())
    }
    fn deliver(
        &mut self,
        mut pid: u32,
        msg: &str,
        out: &mut impl Write,
        mut dispatch: impl FnMut(&mut [u8; PAGE], usize, usize) -> bool,
    ) -> Result<()> {
        if msg.is_empty() || msg.len() > MAX || !msg.bytes().all(|b| matches!(b, 32..=126)) {
            return Err("invalid message");
        }
        let mut copy = [0; MAX];
        let n = msg.len();
        copy[..n].copy_from_slice(msg.as_bytes());
        for _ in 0..LIMIT {
            let i = self.find(pid)?;
            let w = self.slots[i].as_mut().unwrap();
            w.data[..MAX].fill(0);
            w.data[..n].copy_from_slice(&copy[..n]);
            if !dispatch(&mut w.data, w.kind, n)
                || !w.data[..n].iter().all(|b| matches!(b, 32..=126))
            {
                self.remove(i);
                writeln!(out, "fault pid {} stopped", pid).unwrap();
                return Err("delivery failed");
            }
            copy[..n].copy_from_slice(&w.data[..n]);
            let count = u32::from_le_bytes(w.data[96..100].try_into().unwrap());
            writeln!(
                out,
                "[pid {} #{}] {}",
                pid,
                count,
                core::str::from_utf8(&copy[..n]).unwrap()
            )
            .unwrap();
            match w.to {
                Some(dst) => pid = dst,
                None => return Ok(()),
            }
        }
        Err("hop limit")
    }
    pub fn command(
        &mut self,
        cmd: &str,
        pool: &'p Pool<'m>,
        out: &mut impl Write,
        dispatch: impl FnMut(&mut [u8; PAGE], usize, usize) -> bool,
    ) -> Result<()> {
        let (op, args) = cmd.split_once(' ').unwrap_or((cmd, ""));
        let (a, b) = args.split_once(' ').unwrap_or((args, ""));
        match op {
            "ps" if args.is_empty() => {
                writeln!(out, "PID worker -> peer (0 none)").unwrap();
                for p in self.slots.iter().flatten() {
                    writeln!(out, "{} {} -> {}", p.pid, KINDS[p.kind], p.to.unwrap_or(0)).unwrap()
                }
            }
            "spawn" => {
                let pid = self.spawn(args, pool)?;
                writeln!(out, "Spawned {}", pid).unwrap()
            }
            "link" => {
                self.link(id(a)?, id(b)?)?;
                writeln!(out, "Linked").unwrap()
            }
            "unlink" => {
                let i = self.find(id(args)?)?;
                self.slots[i].as_mut().unwrap().to = None;
                writeln!(out, "Unlinked").unwrap()
            }
            "stop" => {
                let i = self.find(id(args)?)?;
                self.remove(i);
                writeln!(out, "Stopped process").unwrap()
            }
            "send" => return self.deliver(id(a)?, b, out, dispatch),
            _ => return Err("bad command"),
        }
        Ok(())
    }
}
