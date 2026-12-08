use std::path::Path;
use std::time::Duration;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

pub struct Store {
    pool: SqlitePool,
}

pub struct OscillatorSample<'a> {
    pub exchange: &'a str,
    pub symbol: &'a str,
    pub frame_sqconds: i64,
    pub indicator: &'a str,
    pub end_second: i64,
    pub mean: Option<f64>,
    pub rsi: Option<f64>,
}

impl Store {
    pub async fn open(path: impl AsRef<Path>) -> Result<Self, sqlx::Error> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;
        sqlx::migrate!().run(&pool).await?;
        Ok(Self { pool })
    }

    pub async fn save_samples(&self, sample: &OscillatorSample<'_>) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO oscillator_samples (exchange, symbol, frame_seconds, indicator, end_second, mean, rsi)
            VALUES (?,?,?,?,?,?,?)
            ON CONFLICT (exchange, symbol, frame_seconds, indicator, end_second)
            DO UPDATE SET mean = excluded.mean, rsi = excluded.rsi
            "#,
        )
        .bind(sample.exchange)
        .bind(sample.symbol)
        .bind(sample.frame_sqconds)
        .bind(sample.indicator)
        .bind(sample.end_second)
        .bind(sample.mean)
        .bind(sample.rsi)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[cfg(feature = "test-support")]
pub mod test_support;

pub async fn latest_sample_end(
    path: &Path,
    exchange: &str,
    symbol: &str,
    indicator: &str,
    frame_seconds: i64,
) -> Result<Option<i64>, sqlx::Error> {
    use sqlx::{Connection, SqliteConnection};
    if !path.try_exists()? {
        return Ok(None);
    }
    let options = SqliteConnectOptions::new()
        .filename(path)
        .read_only(true)
        .busy_timeout(Duration::from_secs(3));
    let mut db = SqliteConnection::connect_with(&options).await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='oscillator_samples')",
    ).fetch_one(&mut db).await?;
    if !exists {
        return Ok(None);
    }
    sqlx::query_scalar("SELECT MAX(end_second) FROM oscillator_samples WHERE exchange=? AND symbol=? AND indicator=? AND frame_seconds=?")
        .bind(exchange).bind(symbol).bind(indicator).bind(frame_seconds)
        .fetch_one(&mut db).await
}
