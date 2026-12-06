use super::confirm::Trenary;
use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rsi(f64);

impl Rsi {
    pub fn new(value: f64) -> Option<Self> {
        (0.0..=100.0).contains(&value).then_some(Self(value))
    }

    pub fn value(self) -> f64 {
        self.0
    }

    //HARDCODED RSI TRIGGER: 30 and 70
    pub fn confirm(&self) -> Trenary {
        match self.value() {
            x if x > 70.0 => Trenary::Long,
            x if x < 30.0 => Trenary::Short,
            _ => Trenary::None,
        }
    }
}

impl fmt::Display for Rsi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2} ({})", self.value(), self.confirm())
    }
}

#[derive(Default)]
pub struct WilderRsi {
    previous: Option<f64>,
    changes: u32,
    gain: f64,
    loss: f64,
}

impl WilderRsi {
    ///"mean" is completed mean of validated book imbalance samples
    pub fn update(&mut self, mean: f64) -> Option<Rsi> {
        const PERIOD: u32 = 25;

        let previous = self.previous.replace(mean)?;
        let delta = mean - previous;
        let gain = delta.max(0.0);
        let loss = (-delta).max(0.0);
        let period = f64::from(PERIOD);

        if self.changes < PERIOD {
            self.gain += gain;
            self.loss += loss;
            self.changes += 1;

            if self.changes < PERIOD {
                return None;
            }
            self.gain /= period;
            self.loss /= period;
        } else {
            self.gain = ((period - 1.0) * self.gain + gain) / period;
            self.loss = ((period - 1.0) * self.loss + loss) / period;
        }

        let value = if self.loss <= 1e-12 {
            if self.gain > 1e-12 { 100.0 } else { 50.0 }
        } else {
            100.0 - 100.0 / (1.0 + self.gain / self.loss)
        };
        Rsi::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_new_at_and_inside_limits() {
        for value in [
            0.0_f64,
            (0.0_f64).next_up(),
            (100.0_f64).next_down(),
            100.0_f64,
        ] {
            assert_eq!(Rsi::new(value).unwrap().value(), value);
        }
    }
    #[test]
    fn test_new_immediately_outside_limits() {
        for value in [(0.0_f64).next_down(), (100.0_f64).next_up()] {
            assert_eq!(Rsi::new(value), None);
        }
    }
    #[test]
    fn test_new_nonfinite_values() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(Rsi::new(value), None);
        }
    }

    #[test]
    fn test_confirm_immediately_below_30() {
        assert_eq!(
            Rsi::new(30.0_f64.next_down()).unwrap().confirm(),
            Trenary::Short
        );
    }

    #[test]
    fn test_confirm_30_at_lower_threshold() {
        assert_eq!(Rsi::new(30.0).unwrap().confirm(), Trenary::None);
    }

    #[test]
    fn test_confirm_immediately_above_30() {
        assert_eq!(
            Rsi::new(30.0_f64.next_up()).unwrap().confirm(),
            Trenary::None
        );
    }

    #[test]
    fn test_confirm_immediately_below_70() {
        assert_eq!(
            Rsi::new(70.0_f64.next_down()).unwrap().confirm(),
            Trenary::None
        );
    }

    #[test]
    fn test_confirm_70_at_upper_threshold() {
        assert_eq!(Rsi::new(70.0).unwrap().confirm(), Trenary::None);
    }

    #[test]
    fn test_confirm_immediately_above_70() {
        assert_eq!(
            Rsi::new(70.0_f64.next_up()).unwrap().confirm(),
            Trenary::Long
        );
    }

    #[test]
    fn test_fmt_below_30_rounds_to_threshold() {
        assert_eq!(Rsi::new(29.999).unwrap().to_string(), "30.00 (Short)");
    }

    #[test]
    fn test_fmt_above_70_rounds_to_threshold() {
        assert_eq!(Rsi::new(70.001).unwrap().to_string(), "70.00 (Long)");
    }
}
