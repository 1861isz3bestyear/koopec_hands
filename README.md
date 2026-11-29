# Koopec

Koopec is a Rust workspace for financial calculations and a terminal monitor for Bybit BTCUSDT market data. The monitor reads two public feeds and requires no API key.

## Terminal monitor

The monitor updates two fields on one terminal line. They refer to different markets.

- **Price** shows the latest BTCUSDT spot trade in each WebSocket batch.
- **Imbalance** uses the BTCUSDT linear contract order book. At startup and every 60 seconds, the monitor sums the quantities across up to 50 levels per side. It subtracts the ask total from the bid total, then divides by the combined quantity.

A positive imbalance means the sampled book contains more bid quantity than ask quantity. Both fields start at `--`. A failed feed displays `offline` in its field. The trade stream retries after five seconds. The book displays `unavailable` when total quantity is zero.

**Build status.** An incomplete dependency declaration in [main.rs](crates/server-bot/src/main.rs) currently prevents the monitor from compiling. Once that build issue is resolved, start it from the workspace root with `cargo run -p server-bot` and stop it with Ctrl-C.

## Calculus library

[Calculus](crates/calculus/src/lib.rs) provides deterministic financial types. Decimal inputs for `Money`, `Price` and `Quantity` accept up to eight fractional digits. Calculated money values can retain additional precision.

The library's `book_rate` measures the bid share of total book **notional**. Each level contributes price times quantity. Equal bid and ask notionals yield 50%, and an empty side yields `Ok(None)`. Run the library tests independently with `cargo test -p calculus`.

## Workspace checks

The workspace pins Rust 1.100.0. Coverage uses the `cargo-llvm-cov` subcommand and must exceed 95% of executable lines.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo llvm-cov --workspace --summary-only
```
