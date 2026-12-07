pub mod binance;
mod book_imbalance;
pub mod bybit;
mod display;
mod persistence;
pub mod safeguard;
pub mod strategy;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    binance::run().await
}
