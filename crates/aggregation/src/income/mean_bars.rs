use super::TimeFrame;

#[derive(Debug, PartialEq)]
pub struct ClosedMeanBar {
    pub end_second: u64,
    pub mean: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub enum MeanBarsError {
    NonFiniteSample,
    SumOverflow,
}

pub struct MeanBars {
    frame: TimeFrame,
    last_second: Option<u64>,
    sum: f64,
    count: u32,
}

impl MeanBars {
    pub fn new(frame: TimeFrame) -> Self {
        Self {
            frame,
            last_second: None,
            sum: 0.0,
            count: 0,
        }
    }

    pub fn frame(&self) -> TimeFrame {
        self.frame
    }

    pub fn accepts(&self, second: u64) -> bool {
        self.last_second.is_none_or(|last| second > last)
    }

    pub fn observe(
        &mut self,
        second: u64,
        sample: Option<f64>,
    ) -> Result<Option<ClosedMeanBar>, MeanBarsError> {
        if !self.accepts(second) {
            return Ok(None);
        }
        if sample.is_some_and(|value| !value.is_finite()) {
            return Err(MeanBarsError::NonFiniteSample);
        }
        let width = self.frame.as_secs();
        let bucket = second / width;
        let previous_bucket = self.last_second.map(|last| last / width);
        let closed = previous_bucket
            .filter(|&previous| previous != bucket)
            .map(|previous| ClosedMeanBar {
                end_second: (previous + 1) * width,
                mean: (self.count > 0).then(|| self.sum / f64::from(self.count)),
            });
        let (mut sum, mut count) = if closed.is_some() {
            (0.0, 0)
        } else {
            (self.sum, self.count)
        };
        if let Some(value) = sample {
            sum += value;
            if !sum.is_finite() {
                return Err(MeanBarsError::SumOverflow);
            }
            count += 1;
        }
        self.sum = sum;
        self.count = count;
        self.last_second = Some(second);
        Ok(closed)
    }
}
