pub mod binance;
mod book_imbalance;
pub mod bybit;
mod display;
pub mod safeguard;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    binance::run().await
}
