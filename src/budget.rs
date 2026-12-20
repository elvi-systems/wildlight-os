// Count only interrupts taken in user mode. A normal return, a fault
// and an exhausted budget must never be confused by the effect broker.
#![forbid(unsafe_code)]
pub const LIMIT: u8 = 4;
#[derive(Default)]
pub struct Watchdog {
    pub preemptions: u64,
    pub stops: u64,
}
#[derive(Debug, PartialEq)]
pub enum Exit {
    Complete,
    Fault,
    Resume,
    Expired,
}
impl Watchdog {
    pub fn record(&mut self, ticks: &mut u8, status: usize) -> Exit {
        match status {
            1 => Exit::Complete,
            2 => {
                self.preemptions = self.preemptions.saturating_add(1);
                *ticks += 1;
                if *ticks < LIMIT {
                    Exit::Resume
                } else {
                    self.stops = self.stops.saturating_add(1);
                    Exit::Expired
                }
            }
            _ => Exit::Fault,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budgets_are_per_invocation() {
        let mut w = Watchdog::default();
        let (mut a, mut b) = (0, 0);
        for _ in 1..LIMIT {
            assert_eq!(w.record(&mut a, 2), Exit::Resume);
            assert_eq!(w.record(&mut b, 2), Exit::Resume);
        }
        assert_eq!(w.record(&mut a, 2), Exit::Expired);
        assert_eq!(w.record(&mut b, 1), Exit::Complete);
        assert_eq!((w.preemptions, w.stops), (7, 1));
    }
    #[test]
    fn faults_and_unknown_exits_fail_closed() {
        let mut w = Watchdog::default();
        for status in [0, 3, usize::MAX] {
            assert_eq!(w.record(&mut 0, status), Exit::Fault)
        }
        assert_eq!(w.preemptions, 0);
    }
}
