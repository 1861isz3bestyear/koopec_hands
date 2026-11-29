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
        self.write_line(io::stdout().lock())
    }

    fn write_line(&self, mut output: impl Write) -> io::Result<()> {
        write!(
            output,
            "\rBTCUSDT  Price: {}  Bid ask limit order disbalance: {}\x1b[K",
            self.price, self.imbalance
        )?;
        output.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_line_successive_field_updates() -> io::Result<()> {
        let mut line = Display::default();
        let mut output = Vec::new();
        line.write_line(&mut output)?;
        line.price = "61763.90".into();
        line.write_line(&mut output)?;
        line.imbalance = "32.89%".into();
        line.write_line(&mut output)?;
        line.price = "offline".into();
        line.write_line(&mut output)?;
        assert_eq!(
            output,
            b"\rBTCUSDT  Price: --  Bid ask limit order disbalance: --\x1b[K\rBTCUSDT  Price: 61763.90  Bid ask limit order disbalance: --\x1b[K\rBTCUSDT  Price: 61763.90  Bid ask limit order disbalance: 32.89%\x1b[K\rBTCUSDT  Price: offline  Bid ask limit order disbalance: 32.89%\x1b[K"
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
            display.write_line(&mut broken).unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        let mut retry = Vec::new();
        display.write_line(&mut retry).unwrap();
        assert_eq!(
            retry,
            b"\rBTCUSDT  Price: --  Bid ask limit order disbalance: --\x1b[K"
        );
        assert_eq!(broken.0, retry);
    }
}
