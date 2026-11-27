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
            "\rBTCUSDT  Price: {}  Imbalance: {}\x1b[K",
            self.price, self.imbalance
        )?;
        output.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redraws_each_field_without_scrolling() -> io::Result<()> {
        let mut line = Display::default();
        let mut output = Vec::new();
        line.write_line(&mut output)?;
        line.price = "61763.90".into();
        line.write_line(&mut output)?;
        line.imbalance = "0.1692".into();
        line.write_line(&mut output)?;
        line.price = "offline".into();
        line.write_line(&mut output)?;
        assert_eq!(
            output,
            b"\rBTCUSDT  Price: --  Imbalance: --\x1b[K\rBTCUSDT  Price: 61763.90  Imbalance: --\x1b[K\rBTCUSDT  Price: 61763.90  Imbalance: 0.1692\x1b[K\rBTCUSDT  Price: offline  Imbalance: 0.1692\x1b[K"
        );
        Ok(())
    }
}
