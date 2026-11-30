use std::io::{self, Write};

pub(crate) struct Display {
    pub(crate) price: String,
    pub(crate) imbalance: String,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            price: "--".into(),
            imbalance: "--".into(),
        }
    }
}

impl Display {
    pub(crate) fn draw(&self) -> io::Result<()> {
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
        let status = format!("BTCUSDT {}  {}", self.price, self.imbalance);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_line_narrow_terminal_during_warmup() -> io::Result<()> {
        let line = Display {
            price: "59011.40".into(),
            imbalance: "live +0.0567 (±0.4376%)  1m pending  RSI warming up".into(),
        };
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
                assert!(visible.ends_with("RSI warming up"));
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
            b"\rBTCUSDT --  --\x1b[K\rBTCUSDT 61763.90  --\x1b[K\rBTCUSDT 61763.90  32.89%\x1b[K\rBTCUSDT offline  32.89%\x1b[K"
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
        assert_eq!(retry, b"\rBTCUSDT --  --\x1b[K");
        assert_eq!(broken.0, retry);
    }
}
