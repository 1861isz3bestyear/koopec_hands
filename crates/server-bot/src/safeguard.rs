use std::time::{Duration, Instant};

const BAR_SECS: u64 = 300;
const MAX_FEED_SILENCE: Duration = Duration::from_secs(3);
const MAX_EVENT_LAG_MS: u64 = 3_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Confirmation {
    // UTC UNIX timestamp of exclusive end completed bar
    pub bar_end: u64,
    pub rsi: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decision {
    FeedUnavailable,
    WaitingForBar,
    InvalidBar,
    WarmingUp,
    Ready(Confirmation),
}

#[derive(Debug)]
struct Window {
    start: u64,
    last_second: u64,
    samples: u64,
    valid: bool,
}

impl Window {
    fn new(second: u64, usable: bool) -> Self {
        let start = second / BAR_SECS * BAR_SECS;
        Self {
            start,
            last_second: second,
            samples: 1,
            valid: usable && second == start,
        }
    }

    fn observe(&mut self, second: u64, usable: bool) {
        if second == self.last_second {
            return;
        }
        self.valid &= usable && second == self.last_second + 1;
        self.last_second = second;
        self.samples += 1;
    }

    fn complete(&self) -> bool {
        self.valid && self.samples == BAR_SECS
    }
}

#[derive(Default, Debug)]
pub struct SafeGuards {
    last_received: Option<Instant>,
    last_event_ms: Option<u64>,
    window: Option<Window>,
    closed: Option<(u64, Decision)>,
}

impl SafeGuards {
    pub fn invalidate(&mut self) {
        //call immediate on disconnect, sequence gap, feed timeout
        *self = Self::default();
    }

    pub fn accept_event(&mut self, event_ms: u64, wall_ms: u64, received: Instant) -> bool {
        let stale_or_future = event_ms.abs_diff(wall_ms) > MAX_EVENT_LAG_MS;
        let silence = self
            .last_received
            .is_some_and(|last| received.saturating_duration_since(last) >= MAX_FEED_SILENCE);
        let regressed = self.last_event_ms.is_some_and(|last| event_ms < last);
        if stale_or_future || regressed || silence {
            self.invalidate();
            return false;
        }
        self.last_event_ms = Some(event_ms);
        self.last_received = Some(received);
        true
    }

    //call once per accepted exchange second, before feeding that second
    //to calculus. Returns end and validity of a newly closed window.
    pub fn sample(&mut self, second: u64, usable: bool) -> Option<(u64, bool)> {
        let start = second / BAR_SECS * BAR_SECS;
        if let Some(window) = self.window.as_mut() {
            if window.start == start {
                window.observe(second, usable);
                return None;
            }
        }
        let old = self.window.replace(Window::new(second, usable));
        old.map(|window| (window.start + BAR_SECS, window.complete()))
    }

    pub fn publish(&mut self, bar_end: u64, valid: bool, rsi: Option<f64>) {
        let decision = match rsi {
            _ if !valid => Decision::InvalidBar,
            Some(value) if value.is_finite() && (0.0..=100.0).contains(&value) => {
                Decision::Ready(Confirmation {
                    bar_end,
                    rsi: value,
                })
            }
            _ => Decision::WarmingUp,
        };
        self.closed = Some((bar_end, decision));
    }

    ///"expected_end" comes from executor's decision candle
    ///"now_sec" is current utc unix time
    ///"ttl" is maximum entry delay after bar closed
    pub fn decision(
        &self,
        expected_end: u64,
        now_sec: u64,
        now: Instant,
        ttl: Duration,
    ) -> Decision {
        let fresh = self
            .last_received
            .is_some_and(|last| now.saturating_duration_since(last) < MAX_FEED_SILENCE);
        if !fresh {
            return Decision::FeedUnavailable;
        }
        if now_sec < expected_end {
            return Decision::WaitingForBar;
        }
        if Duration::from_secs(now_sec - expected_end) >= ttl {
            return Decision::InvalidBar;
        }
        match self.closed {
            Some((end, decision)) if end == expected_end => decision,
            _ => Decision::WaitingForBar,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TTL: Duration = Duration::from_secs(5);

    fn fresh(now: Instant) -> SafeGuards {
        let mut guard = SafeGuards::default();
        assert!(guard.accept_event(300_000, 300_000, now));
        guard
    }

    fn ready(now: Instant) -> SafeGuards {
        let mut guard = fresh(now);
        guard.publish(300, true, Some(42.0));
        guard
    }

    fn confirmation(rsi: f64) -> Decision {
        Decision::Ready(Confirmation { bar_end: 300, rsi })
    }

    #[test]
    fn test_accept_event_past_skew_2999ms_below_limit() {
        let mut guard = SafeGuards::default();
        assert!(guard.accept_event(7_001, 10_000, Instant::now()));
    }

    #[test]
    fn test_accept_event_past_skew_3000ms_at_limit() {
        let mut guard = SafeGuards::default();
        assert!(guard.accept_event(7_000, 10_000, Instant::now()));
    }

    #[test]
    fn test_accept_event_past_skew_3001ms_above_limit() {
        let mut guard = SafeGuards::default();
        assert!(!guard.accept_event(6_999, 10_000, Instant::now()));
    }

    #[test]
    fn test_accept_event_future_skew_2999ms_below_limit() {
        let mut guard = SafeGuards::default();
        assert!(guard.accept_event(12_999, 10_000, Instant::now()));
    }

    #[test]
    fn test_accept_event_future_skew_3000ms_at_limit() {
        let mut guard = SafeGuards::default();
        assert!(guard.accept_event(13_000, 10_000, Instant::now()));
    }

    #[test]
    fn test_accept_event_future_skew_3001ms_above_limit() {
        let mut guard = SafeGuards::default();
        assert!(!guard.accept_event(13_001, 10_000, Instant::now()));
    }

    #[test]
    fn test_accept_event_silence_2999ms_below_limit() {
        let start = Instant::now();
        let mut guard = ready(start);
        let next = start + Duration::from_millis(2_999);
        assert!(guard.accept_event(302_999, 302_999, next));
        assert_eq!(guard.decision(300, 303, next, TTL), confirmation(42.0));
    }

    #[test]
    fn test_accept_event_silence_3000ms_at_limit() {
        let start = Instant::now();
        let mut guard = ready(start);
        let next = start + Duration::from_millis(3_000);
        assert!(!guard.accept_event(303_000, 303_000, next));
        assert_eq!(
            guard.decision(300, 303, next, TTL),
            Decision::FeedUnavailable
        );
    }

    #[test]
    fn test_accept_event_silence_3001ms_above_limit() {
        let start = Instant::now();
        let mut guard = ready(start);
        let next = start + Duration::from_millis(3_001);
        assert!(!guard.accept_event(303_001, 303_001, next));
        assert_eq!(
            guard.decision(300, 303, next, TTL),
            Decision::FeedUnavailable
        );
    }

    #[test]
    fn test_accept_event_equal_timestamp_then_regression_then_recovery() {
        let now = Instant::now();
        let mut guard = ready(now);
        assert!(guard.accept_event(300_000, 300_000, now));
        assert!(!guard.accept_event(299_999, 300_000, now));
        assert_eq!(
            guard.decision(300, 300, now, TTL),
            Decision::FeedUnavailable
        );
        assert!(guard.accept_event(300_001, 300_001, now));
        assert_eq!(guard.decision(300, 300, now, TTL), Decision::WaitingForBar);
    }

    #[test]
    fn test_sample_300_consecutive_seconds_at_close() {
        let mut guard = SafeGuards::default();
        for second in 0..300 {
            assert_eq!(guard.sample(second, true), None);
        }
        assert_eq!(guard.sample(300, true), Some((300, true)));
    }

    #[test]
    fn test_sample_partial_start_at_second_1() {
        let mut guard = SafeGuards::default();
        for second in 1..300 {
            assert_eq!(guard.sample(second, true), None);
        }
        assert_eq!(guard.sample(300, true), Some((300, false)));
    }

    #[test]
    fn test_sample_missing_interior_second_150() {
        let mut guard = SafeGuards::default();
        for second in (0..300).filter(|second| *second != 150) {
            assert_eq!(guard.sample(second, true), None);
        }
        assert_eq!(guard.sample(300, true), Some((300, false)));
    }

    #[test]
    fn test_sample_missing_final_second_299() {
        let mut guard = SafeGuards::default();
        for second in 0..299 {
            assert_eq!(guard.sample(second, true), None);
        }
        assert_eq!(guard.sample(300, true), Some((300, false)));
    }

    #[test]
    fn test_sample_unusable_second_150() {
        let mut guard = SafeGuards::default();
        for second in 0..300 {
            assert_eq!(guard.sample(second, second != 150), None);
        }
        assert_eq!(guard.sample(300, true), Some((300, false)));
    }

    #[test]
    fn test_sample_unusable_first_second() {
        let mut guard = SafeGuards::default();
        for second in 0..300 {
            assert_eq!(guard.sample(second, second != 0), None);
        }
        assert_eq!(guard.sample(300, true), Some((300, false)));
    }

    #[test]
    fn test_sample_duplicate_usable_then_unusable_same_second() {
        let mut guard = SafeGuards::default();
        for second in 0..300 {
            assert_eq!(guard.sample(second, true), None);
            if second == 150 {
                assert_eq!(guard.sample(second, false), None);
            }
        }
        assert_eq!(guard.sample(300, true), Some((300, true)));
    }

    #[test]
    fn test_publish_rsi_0_at_lower_bound() {
        let now = Instant::now();
        let mut guard = fresh(now);
        guard.publish(300, true, Some(0.0));
        assert_eq!(guard.decision(300, 300, now, TTL), confirmation(0.0));
    }

    #[test]
    fn test_publish_rsi_100_at_upper_bound() {
        let now = Instant::now();
        let mut guard = fresh(now);
        guard.publish(300, true, Some(100.0));
        assert_eq!(guard.decision(300, 300, now, TTL), confirmation(100.0));
    }

    #[test]
    fn test_publish_negative_rsi_below_range() {
        let now = Instant::now();
        let mut guard = fresh(now);
        guard.publish(300, true, Some(-0.01));
        assert_eq!(guard.decision(300, 300, now, TTL), Decision::WarmingUp);
    }

    #[test]
    fn test_publish_rsi_above_100() {
        let now = Instant::now();
        let mut guard = fresh(now);
        guard.publish(300, true, Some(100.01));
        assert_eq!(guard.decision(300, 300, now, TTL), Decision::WarmingUp);
    }

    #[test]
    fn test_publish_nan_rsi() {
        let now = Instant::now();
        let mut guard = fresh(now);
        guard.publish(300, true, Some(f64::NAN));
        assert_eq!(guard.decision(300, 300, now, TTL), Decision::WarmingUp);
    }

    #[test]
    fn test_publish_infinite_rsi() {
        let now = Instant::now();
        let mut guard = fresh(now);
        guard.publish(300, true, Some(f64::INFINITY));
        assert_eq!(guard.decision(300, 300, now, TTL), Decision::WarmingUp);
    }

    #[test]
    fn test_publish_missing_rsi() {
        let now = Instant::now();
        let mut guard = fresh(now);
        guard.publish(300, true, None);
        assert_eq!(guard.decision(300, 300, now, TTL), Decision::WarmingUp);
    }

    #[test]
    fn test_publish_invalid_bar_overrides_ready_rsi() {
        let now = Instant::now();
        let mut guard = fresh(now);
        guard.publish(300, false, Some(42.0));
        assert_eq!(guard.decision(300, 300, now, TTL), Decision::InvalidBar);
    }

    #[test]
    fn test_publish_invalid_bar_overrides_missing_rsi() {
        let now = Instant::now();
        let mut guard = fresh(now);
        guard.publish(300, false, None);
        assert_eq!(guard.decision(300, 300, now, TTL), Decision::InvalidBar);
    }

    #[test]
    fn test_decision_one_second_before_close() {
        let start = Instant::now();
        let guard = ready(start);
        assert_eq!(
            guard.decision(300, 299, start + Duration::from_millis(0), TTL),
            Decision::WaitingForBar
        );
    }

    #[test]
    fn test_decision_age_4s_below_5s_expiry() {
        let start = Instant::now();
        let guard = ready(start);
        assert_eq!(
            guard.decision(300, 304, start + Duration::from_millis(0), TTL),
            confirmation(42.0)
        );
    }

    #[test]
    fn test_decision_age_5s_at_expiry() {
        let start = Instant::now();
        let guard = ready(start);
        assert_eq!(
            guard.decision(300, 305, start + Duration::from_millis(0), TTL),
            Decision::InvalidBar
        );
    }

    #[test]
    fn test_decision_age_6s_above_expiry() {
        let start = Instant::now();
        let guard = ready(start);
        assert_eq!(
            guard.decision(300, 306, start + Duration::from_millis(0), TTL),
            Decision::InvalidBar
        );
    }

    #[test]
    fn test_decision_requested_bar_differs_from_published() {
        let start = Instant::now();
        let guard = ready(start);
        assert_eq!(
            guard.decision(600, 600, start + Duration::from_millis(0), TTL),
            Decision::WaitingForBar
        );
    }

    #[test]
    fn test_decision_silence_2999ms_below_limit() {
        let start = Instant::now();
        let guard = ready(start);
        assert_eq!(
            guard.decision(300, 302, start + Duration::from_millis(2_999), TTL),
            confirmation(42.0)
        );
    }

    #[test]
    fn test_decision_silence_3000ms_at_limit_overrides_expiry() {
        let start = Instant::now();
        let guard = ready(start);
        assert_eq!(
            guard.decision(300, 305, start + Duration::from_millis(3_000), TTL),
            Decision::FeedUnavailable
        );
    }

    #[test]
    fn test_invalidate_partial_window_and_confirmation_then_reconnect() {
        let now = Instant::now();
        let mut guard = ready(now);
        assert_eq!(guard.sample(300, true), None);
        guard.invalidate();
        assert_eq!(
            guard.decision(300, 301, now, TTL),
            Decision::FeedUnavailable
        );
        assert!(guard.accept_event(301_000, 301_000, now));
        assert_eq!(guard.decision(300, 301, now, TTL), Decision::WaitingForBar);
        for second in 301..600 {
            assert_eq!(guard.sample(second, true), None);
        }
        assert_eq!(guard.sample(600, true), Some((600, false)));
        for second in 601..900 {
            assert_eq!(guard.sample(second, true), None);
        }
        let (end, valid) = guard.sample(900, true).unwrap();
        assert_eq!((end, valid), (900, true));
    }
}
