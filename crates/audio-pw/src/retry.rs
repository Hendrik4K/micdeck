//! Retry helpers: exponential backoff and "report each reason once".
//! Pure logic, testable without PipeWire.

use std::time::Duration;

/// Delays that double after every failure, up to a ceiling.
#[derive(Debug, Clone)]
pub(crate) struct Backoff {
    first: Duration,
    max: Duration,
    next: Duration,
}

impl Backoff {
    pub fn new(first: Duration, max: Duration) -> Self {
        Self { first, max, next: first }
    }

    /// The delay before the next attempt; the one after is twice as long.
    pub fn next_delay(&mut self) -> Duration {
        let delay = self.next;
        self.next = delay.saturating_mul(2).min(self.max);
        delay
    }

    /// Back to the first delay, after a success.
    pub fn reset(&mut self) {
        self.next = self.first;
    }
}

/// Remembers the last failure reason, so a repeated one is not reported again.
#[derive(Debug, Clone, Default)]
pub(crate) struct Reasons {
    last: Option<String>,
}

impl Reasons {
    /// True if `reason` differs from the last one (and remembers it).
    pub fn is_new(&mut self, reason: &str) -> bool {
        if self.last.as_deref() == Some(reason) {
            return false;
        }
        self.last = Some(reason.to_string());
        true
    }

    /// Forget the last reason, after a success.
    pub fn reset(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn backoff_doubles_up_to_max() {
        let mut b = Backoff::new(secs(2), secs(30));
        let delays: Vec<u64> = (0..7).map(|_| b.next_delay().as_secs()).collect();
        assert_eq!(delays, [2, 4, 8, 16, 30, 30, 30]);
    }

    #[test]
    fn backoff_reset_starts_over() {
        let mut b = Backoff::new(secs(5), secs(60));
        b.next_delay();
        b.next_delay();
        b.reset();
        assert_eq!(b.next_delay(), secs(5));
        assert_eq!(b.next_delay(), secs(10));
    }

    #[test]
    fn reasons_report_each_change_once() {
        let mut r = Reasons::default();
        assert!(r.is_new("no daemon"));
        assert!(!r.is_new("no daemon"));
        assert!(r.is_new("no config"));
        assert!(r.is_new("no daemon"));
        r.reset();
        assert!(r.is_new("no daemon"));
    }
}
