pub mod bybit;
mod display;
calculus = { path = }

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    bybit::run().await
}
