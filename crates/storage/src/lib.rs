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
            DO UPDATE SET mean = exclueded.mean, rsi = excluded.rsi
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
