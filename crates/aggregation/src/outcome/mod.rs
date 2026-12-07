use crate::income::{MeanBars, MeanBarsError, TimeFrame};
use calculus::oscillators::rsi::{Rsi, WilderRsi};

pub struct ClosedOscilatorSample {
    pub frame: TimeFrame,
    pub end_second: u64,
    pub mean: Option<f64>,
    pub rsi: Option<Rsi>,
}

pub struct OscillatorBars {
    bars: MeanBars,
    rsi: WilderRsi,
}

impl OscillatorBars {
    pub fn new(frame: TimeFrame) -> Self {
        Self {
            bars: MeanBars::new(frame),
            rsi: WilderRsi::default(),
        }
    }

    pub fn frame(&self) -> TimeFrame {
        self.bars.frame()
    }

    pub fn accepts(&self, second: u64) -> bool {
        self.bars.accepts(second)
    }

    pub fn observe(
        &mut self,
        second: u64,
        value: Option<f64>,
    ) -> Result<Option<ClosedOscilatorSample>, MeanBarsError> {
        let Some(bar) = self.bars.observe(second, value)? else {
            return Ok(None);
        };
        let rsi = bar.mean.and_then(|mean| self.rsi.update(mean));

        Ok(Some(ClosedOscilatorSample {
            frame: self.bars.frame(),
            end_second: bar.end_second,
            mean: bar.mean,
            rsi,
        }))
    }
}
