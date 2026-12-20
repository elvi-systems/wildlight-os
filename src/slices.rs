// One batch owns at most four private pages. No per-tick allocation.
#![forbid(unsafe_code)]
use crate::budget::{Exit, Watchdog, LIMIT};
use crate::{
    agent, fs, launch,
    pages::{Owned, Pool, PAGE},
    platform,
};
use core::fmt::Write;
// Foreground sends and single runs use the same hardware cutoff.
pub fn bounded(w: &mut Watchdog, mut step: impl FnMut(&mut platform::Frame) -> usize) -> Exit {
    let mut frame = platform::Frame::new();
    let mut ticks = 0;
    loop {
        let exit = w.record(&mut ticks, step(&mut frame));
        if exit != Exit::Resume {
            return exit;
        }
    }
}
const MAX: usize = 4;
struct Task<'p, 'm> {
    page: Owned<'p, 'm, [u8; PAGE]>,
    frame: platform::Frame,
    ticks: u8,
}
pub struct Batch<'p, 'm> {
    tasks: [Option<Task<'p, 'm>>; MAX],
    cursor: usize,
}
impl<'p, 'm> Batch<'p, 'm> {
    pub fn new() -> Self {
        Self {
            tasks: [const { None }; MAX],
            cursor: 0,
        }
    }
    pub fn active(&self) -> bool {
        self.tasks.iter().any(Option::is_some)
    }
    pub fn load(
        args: &str,
        fs: &fs::Fs,
        pool: &'p Pool<'m>,
        runtime: &mut Option<platform::Installed>,
    ) -> Result<Self, &'static str> {
        let mut batch = Self::new();
        let mut names = args.split_ascii_whitespace();
        if names.next() != Some("show") {
            return Err("use batch show NAME ...");
        }
        for (i, name) in names.enumerate() {
            if i >= MAX {
                return Err("batch limit");
            }
            let (program, diag) = match name {
                "spin" => ("set unreachable", 1),
                "resume" => ("set resumed\nsys 2", 2),
                s if agent::valid_name(s) => (fs::text(fs.find(s).ok_or("not found")?), 0),
                _ => return Err("invalid name"),
            };
            let mut page = pool.own([0u8; PAGE]).ok_or("no page")?;
            launch::prepare(runtime, &mut page, program, "show", |_| None)?;
            page[1369] = diag;
            batch.tasks[i] = Some(Task {
                page,
                frame: platform::Frame::new(),
                ticks: 0,
            });
        }
        if !batch.active() {
            return Err("empty batch");
        }
        Ok(batch)
    }
    pub fn step(&mut self, w: &mut Watchdog, runtime: &platform::Installed, out: &mut impl Write) {
        let Some(i) = (0..MAX)
            .map(|n| (self.cursor + n) % MAX)
            .find(|&i| self.tasks[i].is_some())
        else {
            return;
        };
        self.cursor = (i + 1) % MAX;
        let t = self.tasks[i].as_mut().unwrap();
        let result = platform::slice(&mut t.page, runtime, &mut t.frame);
        write!(out, "[lane {}] ", i + 1).unwrap();
        let exit = w.record(&mut t.ticks, result);
        if exit == Exit::Resume {
            t.page[1370] = t.ticks;
            writeln!(out, "preempt {}", t.ticks).unwrap();
            return;
        } else if exit == Exit::Expired {
            writeln!(out, "watchdog stopped after {} ticks", LIMIT).unwrap()
        } else {
            let mut reply = [0u8; 194];
            match launch::finish(
                &mut t.page,
                result == 1,
                agent::Grants::parse("show").unwrap(),
                &mut reply,
            ) {
                Ok(Some(fx)) => writeln!(out, "{}", fx.output.unwrap_or("done")),
                Ok(None) => writeln!(out, "skipped"),
                Err(e) => writeln!(out, "rejected: {}", e),
            }
            .unwrap()
        }
        t.page.fill(0);
        self.tasks[i] = None;
    }
}
