use aggregation::outcome::ClosedOscilatorSample;
use anyhow::Result;
use calculus::oscillators::rsi::Rsi;
use storage::{OscillatorSample, Store};

pub(crate) async fn save_closed_sample(
    store: &Store,
    exchange: &str,
    symbol: &str,
    indicator: &str,
    sample: &ClosedOscilatorSample,
) -> Result<()> {
    let row = OscillatorSample {
        exchange,
        symbol,
        indicator,
        frame_sqconds: i64::try_from(sample.frame.as_secs())?,
        end_second: i64::try_from(sample.end_second)?,
        mean: sample.mean,
        rsi: sample.rsi.map(Rsi::value),
    };
    store.save_samples(&row).await?;
    Ok(())
}
