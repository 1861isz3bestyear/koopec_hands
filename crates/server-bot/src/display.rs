use calculus::oscillators::{Imbalance, rsi::Rsi};
use calculus::types::TimeFrame;
use rust_decimal::Decimal;
use std::io::{self, Write};

pub(crate) struct Display {
    pub(crate) snapshot: crate::status::Snapshot,
    pub(crate) runtime_dir: Option<std::path::PathBuf>,
    pub(crate) price: String,
    pub(crate) imbalance: String,
    pub(crate) confirm: String,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            snapshot: Default::default(),
            runtime_dir: None,
            price: "--".into(),
            imbalance: "--".into(),
            confirm: "--".into(),
        }
    }
}

impl Display {
    pub(crate) fn draw(&self) -> io::Result<()> {
        if let Some(dir) = &self.runtime_dir
            && let Err(err) = self.snapshot.publish(dir)
        {
            eprintln!("Failed to publish Koopec status: {err}");
        }
        let stdout = io::stdout().lock();
        #[cfg(unix)]
        let columns = rustix::termios::tcgetwinsize(&stdout)
            .ok()
            .map(|size| usize::from(size.ws_col))
            .filter(|&width| width > 0)
            .unwrap_or(72);
        #[cfg(not(unix))]
        let columns = 72;
        self.write_line(stdout, columns)
    }

    fn write_line(&self, mut output: impl Write, columns: usize) -> io::Result<()> {
        let status = format!(
            "BTCUSDT {}  RSI {}  {}",
            self.price, self.confirm, self.imbalance
        );
        // Reserve the final column so a refresh never triggers terminal autowrap.
        let visible: String = status
            .chars()
            .take(columns.saturating_sub(1))
            .map(|ch| {
                if ch.is_ascii_graphic() || ch == ' ' || ch == '±' {
                    ch
                } else {
                    '?'
                }
            })
            .collect();
        write!(output, "\r{visible}\x1b[K")?;
        output.flush()
    }

    pub(crate) fn update_imbalance(
        &mut self,
        frame: TimeFrame,
        ratio: Option<(Imbalance, Decimal)>,
        mean: Option<f64>,
    ) {
        self.imbalance = match ratio {
            None => "unavailable (empty or crossed book)".into(),
            Some((value, depth)) => {
                let mean = mean.map_or_else(|| "pending".into(), |x| format!("{x:+.4}"));
                format!("live {:+.4} (±{depth:.4}%)  {frame} {mean}", value.value())
            }
        };
    }

    pub(crate) fn update_rsi(&mut self, rsi: Option<Rsi>, book_available: bool) {
        self.confirm = match (book_available, rsi) {
            (true, Some(rsi)) => rsi.to_string(),
            (true, None) => "warming up".into(),
            (false, _) => "unavailable".into(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_update_rsi_thresholds_then_feed_loss_and_recovery() {
        let mut line = Display::default();
        for (value, expected) in [
            (29.99, "29.99 (Short)"),
            (30.0, "30.00 (None)"),
            (30.01, "30.01 (None)"),
            (69.99, "69.99 (None)"),
            (70.0, "70.00 (None)"),
            (70.01, "70.01 (Long)"),
        ] {
            line.update_rsi(Rsi::new(value), true);
            assert_eq!(line.confirm, expected);
        }
        line.update_rsi(Rsi::new(80.0), false);
        assert_eq!(line.confirm, "unavailable");
        line.update_rsi(None, true);
        assert_eq!(line.confirm, "warming up");
    }

    #[test]
    fn test_write_line_narrow_terminal_during_warmup() -> io::Result<()> {
        let mut line = Display {
            price: "59011.40".into(),
            confirm: "warming up".into(),
            ..Display::default()
        };
        line.update_imbalance(
            TimeFrame::M1,
            Some((Imbalance::new(0.0567).unwrap(), Decimal::new(4376, 4))),
            None,
        );
        assert_eq!(line.imbalance, "live +0.0567 (±0.4376%)  1m pending");
        for width in [1, 32, 72] {
            let mut output = Vec::new();
            line.write_line(&mut output, width)?;
            let text = String::from_utf8(output).unwrap();
            let visible = text
                .strip_prefix('\r')
                .unwrap()
                .strip_suffix("\x1b[K")
                .unwrap();
            assert!(visible.chars().count() < width);
            if width == 72 {
                assert!(visible.starts_with("BTCUSDT 59011.40  RSI warming up  live"));
            }
        }
        Ok(())
    }

    #[test]
    fn test_write_line_successive_field_updates() -> io::Result<()> {
        let mut line = Display::default();
        let mut output = Vec::new();
        line.write_line(&mut output, 72)?;
        line.price = "61763.90".into();
        line.write_line(&mut output, 72)?;
        line.imbalance = "32.89%".into();
        line.write_line(&mut output, 72)?;
        line.price = "offline".into();
        line.write_line(&mut output, 72)?;
        assert_eq!(
            output,
            b"\rBTCUSDT --  RSI --  --\x1b[K\rBTCUSDT 61763.90  RSI --  --\x1b[K\rBTCUSDT 61763.90  RSI --  32.89%\x1b[K\rBTCUSDT offline  RSI --  32.89%\x1b[K"
        );
        Ok(())
    }

    #[test]
    fn test_write_line_flush_failure_then_retry() {
        struct BrokenFlush(Vec<u8>);

        impl Write for BrokenFlush {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.write(bytes)
            }

            fn flush(&mut self) -> io::Result<()> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }

        let display = Display::default();
        let mut broken = BrokenFlush(Vec::new());
        assert_eq!(
            display.write_line(&mut broken, 72).unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        let mut retry = Vec::new();
        display.write_line(&mut retry, 72).unwrap();
        assert_eq!(retry, b"\rBTCUSDT --  RSI --  --\x1b[K");
        assert_eq!(broken.0, retry);
    }

    #[test]
    fn test_update_rsi_live_then_offline_without_reading_then_live() {
        let mut line = Display::default();
        line.update_rsi(Rsi::new(90.0), true);
        assert_eq!(line.confirm, "90.00 (Long)");
        line.update_rsi(None, false);
        assert_eq!(line.confirm, "unavailable");
        line.update_rsi(Rsi::new(10.0), true);
        assert_eq!(line.confirm, "10.00 (Short)");
    }
}
