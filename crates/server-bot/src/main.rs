pub mod bybit;
mod display;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    bybit::run().await
}
