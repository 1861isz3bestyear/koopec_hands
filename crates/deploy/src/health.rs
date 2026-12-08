use anyhow::Result;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_AGE_SECONDS: i64 = 420;

pub fn now() -> Result<i64> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH)?;
    Ok(i64::try_from(elapsed.as_secs())?)
}

pub async fn latest_bar(database: &Path) -> Result<Option<i64>> {
    Ok(storage::latest_sample_end(database, "binance", "BTCUSDT", "book_imbalance", 300).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use storage::{OscillatorSample, Store};

    #[tokio::test]
    async fn test_latest_bar_missing_then_unmigrated_database() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("oscillators.sqlite");
        assert_eq!(latest_bar(&path).await?, None);
        assert!(!path.exists());
        std::fs::File::create(&path)?;
        assert_eq!(latest_bar(&path).await?, None);
        assert_eq!(std::fs::metadata(path)?.len(), 0);
        Ok(())
    }

    #[tokio::test]
    async fn test_latest_bar_multiple_series_then_out_of_order_matching_samples() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("oscillators.sqlite");
        let store = Store::open(&path).await?;
        let sample = OscillatorSample {
            exchange: "binance",
            symbol: "BTCUSDT",
            indicator: "book_imbalance",
            frame_sqconds: 300,
            end_second: 900,
            mean: None,
            rsi: None,
        };
        for other in [
            OscillatorSample {
                exchange: "other",
                ..sample
            },
            OscillatorSample {
                symbol: "ETHUSDT",
                ..sample
            },
            OscillatorSample {
                indicator: "other",
                ..sample
            },
            OscillatorSample {
                frame_sqconds: 60,
                ..sample
            },
        ] {
            store.save_samples(&other).await?;
        }
        assert_eq!(latest_bar(&path).await?, None);
        for end_second in [600, 300] {
            store
                .save_samples(&OscillatorSample {
                    end_second,
                    ..sample
                })
                .await?;
        }
        assert_eq!(latest_bar(&path).await?, Some(600));
        Ok(())
    }

    #[tokio::test]
    async fn test_latest_bar_corrupt_database() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("oscillators.sqlite");
        std::fs::write(&path, [0xff; 512])?;
        assert!(latest_bar(&path).await.is_err());
        Ok(())
    }
}
