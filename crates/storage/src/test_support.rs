use crate::Store;

#[derive(Debug, PartialEq, sqlx::FromRow)]
pub struct StoredSample {
    pub exchange: String,
    pub symbol: String,
    pub indicator: String,
    pub frame_seconds: i64,
    pub end_second: i64,
    pub mean: Option<f64>,
    pub rsi: Option<f64>,
}

pub async fn samples(store: &Store) -> Result<Vec<StoredSample>, sqlx::Error> {
    sqlx::query_as(
        "SELECT exchange, symbol, indicator, frame_seconds, end_second, mean, rsi
         FROM oscillator_samples ORDER BY exchange, symbol, indicator, frame_seconds, end_second",
    )
    .fetch_all(&store.pool)
    .await
}

pub async fn reject_sample_updates(store: &Store) -> Result<(), sqlx::Error> {
    sqlx::query(
        "CREATE TRIGGER reject_update BEFORE UPDATE ON oscillator_samples
                 BEGIN SELECT RAISE(ABORT, 'write failed'); END",
    )
    .execute(&store.pool)
    .await?;
    Ok(())
}

pub async fn allow_sample_updates(store: &Store) -> Result<(), sqlx::Error> {
    sqlx::query("DROP TRIGGER reject_update")
        .execute(&store.pool)
        .await?;
    Ok(())
}
