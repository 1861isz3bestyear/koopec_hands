use aggregation::income::{MeanBarsError, TimeFrame};
use aggregation::outcome::{ClosedOscilatorSample, OscillatorBars};
use calculus::oscillators::{Imbalance, rsi::Rsi};

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BookImbalanceReading {
    pub(crate) mean: Option<f64>,
    pub(crate) rsi: Option<Rsi>,
}

pub(crate) struct BookImbalanceIndicator {
    bars: OscillatorBars,
    reading: BookImbalanceReading,
}

impl BookImbalanceIndicator {
    pub(crate) fn new(frame: TimeFrame) -> Self {
        Self {
            bars: OscillatorBars::new(frame),
            reading: BookImbalanceReading::default(),
        }
    }

    pub(crate) fn frame(&self) -> TimeFrame {
        self.bars.frame()
    }

    pub(crate) fn accepts(&self, second: u64) -> bool {
        self.bars.accepts(second)
    }

    pub(crate) fn reading(&self) -> BookImbalanceReading {
        self.reading
    }

    pub(crate) fn observe(
        &mut self,
        second: u64,
        imbalance: Option<Imbalance>,
    ) -> Result<Option<ClosedOscilatorSample>, MeanBarsError> {
        let sample = imbalance.map(Imbalance::value);

        let closed = self.bars.observe(second, sample)?;
        if let Some(closed) = &closed {
            self.reading.mean = closed.mean;

            if closed.mean.is_some() {
                self.reading.rsi = closed.rsi;
            }
        }
        Ok(closed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_observe_25_rising_changes_then_empty_bar_then_reversal() {
        let mut indicator = BookImbalanceIndicator::new(TimeFrame::M1);
        let bar_seconds = indicator.frame().as_secs();
        let step = 1.0 / 32.0;
        for index in 0_u32..26 {
            let mean = Imbalance::new(f64::from(index) * step);
            let reading = indicator
                .observe(u64::from(index) * bar_seconds, mean)
                .unwrap();
            assert!(reading.is_none_or(|bar| bar.rsi.is_none()));
        }

        let warm = indicator.observe(26 * bar_seconds, None).unwrap().unwrap();
        assert_eq!(warm.mean, Some(25.0 * step));
        assert_eq!(warm.rsi.map(Rsi::value), Some(100.0));

        let empty = indicator
            .observe(27 * bar_seconds, Imbalance::new(24.0 * step))
            .unwrap();
        let empty = empty.unwrap();
        assert_eq!(empty.mean, None);
        assert_eq!(empty.rsi, None);
        assert_eq!(indicator.reading().rsi, warm.rsi);

        let next = indicator.observe(28 * bar_seconds, None).unwrap().unwrap();
        assert_eq!(next.mean, Some(24.0 * step));
        assert!((next.rsi.unwrap().value() - 96.0).abs() < 1e-10);
    }

    #[test]
    fn test_observe_duplicate_then_older_then_new_second_before_rollover() {
        let mut indicator = BookImbalanceIndicator::new(TimeFrame::M5);
        indicator.observe(299, Imbalance::new(0.5)).unwrap();
        let closed = indicator
            .observe(300, Imbalance::new(-1.0))
            .unwrap()
            .unwrap();
        assert_eq!(closed.mean, Some(0.5));
        for second in [300, 299] {
            assert!(!indicator.accepts(second));
            let reading = indicator.observe(second, Imbalance::new(1.0)).unwrap();
            assert!(reading.is_none());
            assert_eq!(indicator.reading().mean, closed.mean);
        }
        assert!(indicator.accepts(301));
        let reading = indicator.observe(301, Imbalance::new(0.0)).unwrap();
        assert!(reading.is_none());
        assert_eq!(indicator.reading().mean, closed.mean);
        assert_eq!(
            indicator.observe(600, None).unwrap().unwrap().mean,
            Some(-0.5)
        );
    }
}
