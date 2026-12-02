pub mod binance;
pub mod bybit;
mod display;
pub mod safeguard;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    binance::run().await
}
