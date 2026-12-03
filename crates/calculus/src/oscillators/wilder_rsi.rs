use super::Rsi;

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
