//! Time-bucketed means of equally spaced order-book observations and Wilder RSI.
use super::Imbalance;
use crate::types::TimeFrame;

#[derive(Default)]
pub struct FiveMinute {
    time_frame: TimeFrame,
    bucket: Option<u64>,
    last_second: Option<u64>,
    sum: f64,
    count: u32,
    previous: Option<f64>,
    changes: u32,
    gain: f64,
    loss: f64,
    pub closed: Option<f64>,
    pub rsi: Option<f64>,
}

impl FiveMinute {
    pub fn new(time_frame: TimeFrame) -> Self {
        Self {
            time_frame,
            ..Self::default()
        }
    }

    pub fn five_minutes() -> Self {
        Self::new(TimeFrame::M5)
    }

    pub fn accepts(&self, second: u64) -> bool {
        self.last_second.is_none_or(|last| second > last)
    }

    /// Call once per observed exchange second, in increasing time order
    pub fn observe(&mut self, second: u64, ratio: Option<Imbalance>) {
        if !self.accepts(second) {
            return;
        }
        self.last_second = Some(second);
        let bucket = second / self.time_frame.as_secs();
        if self.bucket.replace(bucket).is_some_and(|old| old != bucket) {
            self.closed = (self.count > 0).then(|| self.sum / f64::from(self.count));
            if let Some(mean) = self.closed {
                self.close(mean);
            }
            self.count = 0;
            self.sum = 0.0;
        }
        if let Some(value) = ratio {
            self.sum += value.value();
            self.count += 1;
        }
    }

    fn close(&mut self, mean: f64) {
        let Some(previous) = self.previous.replace(mean) else {
            return;
        };
        let delta = mean - previous;
        let gain = delta.max(0.0);
        let loss = (-delta).max(0.0);
        const PERIOD: u32 = 25;
        let period = f64::from(PERIOD);
        if self.changes < PERIOD {
            self.gain += gain;
            self.loss += loss;
            self.changes += 1;
            if self.changes < PERIOD {
                return;
            }
            self.gain /= period;
            self.loss /= period;
        } else {
            self.gain = ((period - 1.0) * self.gain + gain) / period;
            self.loss = ((period - 1.0) * self.loss + loss) / period;
        }
        self.rsi = Some(if self.loss <= 1e-12 {
            if self.gain > 1e-12 { 100.0 } else { 50.0 }
        } else {
            100.0 - 100.0 / (1.0 + self.gain / self.loss)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_observe_balanced_then_missing_then_bid_only() {
        let mut bars = FiveMinute::five_minutes();
        bars.observe(1, Imbalance::new(0.0));
        bars.observe(2, None);
        bars.observe(3, Imbalance::new(1.0));
        bars.observe(300, None);
        assert_eq!(bars.closed, Some(0.5));
    }

    #[test]
    fn test_observe_bucket_boundary_and_missing_seconds() {
        let mut bars = FiveMinute::new(TimeFrame::M1);
        bars.observe(57, Imbalance::new(-0.5));
        bars.observe(57, Imbalance::new(1.0));
        bars.observe(58, None);
        bars.observe(59, Imbalance::new(1.0));
        assert_eq!(bars.closed, None);
        bars.observe(60, None);
        assert_eq!(bars.closed, Some(0.25));
        bars.observe(120, None);
        assert_eq!(bars.closed, None);
    }

    #[test]
    fn test_observe_five_minutes_60_and_299_before_boundary_300_at_boundary() {
        let mut bars = FiveMinute::five_minutes();
        bars.observe(30, Imbalance::new(-0.5));
        bars.observe(60, Imbalance::new(0.5));
        assert_eq!(bars.closed, None);
        bars.observe(299, Imbalance::new(0.75));
        assert_eq!(bars.closed, None);
        bars.observe(300, Imbalance::new(1.0));
        assert_eq!(bars.closed, Some(0.25));
    }

    #[test]
    fn test_observe_wilder_seed_25_changes_then_reversal() {
        for (step, expected) in [(0.02, 100.0), (-0.02, 0.0), (0.0, 50.0)] {
            let mut bars = FiveMinute::new(TimeFrame::M1);
            for i in 0..=25 {
                bars.observe(i * 60, Imbalance::new(i as f64 * step));
            }
            assert_eq!(bars.rsi, None);
            bars.observe(26 * 60, Imbalance::new(24.0 * step));
            assert_eq!(bars.rsi, Some(expected));
            bars.observe(27 * 60, None);
            if step > 0.0 {
                assert!((bars.rsi.unwrap() - 96.0).abs() < 1e-10);
            }
        }
    }
}
