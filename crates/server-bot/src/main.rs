pub mod binance;
mod book_imbalance;
pub mod bybit;
mod display;
mod persistence;
pub mod safeguard;
mod status;
pub mod strategy;
use calculus::types::TimeFrame;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args == ["--status"] {
        println!(
            "{}",
            status::read_view(std::path::Path::new("/run/koopec/status.json"))?
        );
        return Ok(());
    }

    let frame = match args.as_slice() {
        [] => TimeFrame::default(),
        [flag, value] if flag == "--timeframe" => match value.parse::<TimeFrame>() {
            Ok(frame @ (TimeFrame::M1 | TimeFrame::M5)) => frame,
            _ => return Err("--timeframe expects 1m or 5m".into()),
        },
        _ => return Err("usage: koopec [--timeframe 1m| 5m]".into()),
    };
    binance::run(frame).await
}
