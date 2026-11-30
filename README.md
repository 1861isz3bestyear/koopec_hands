# Koopec

Koopec is a Rust workspace for financial calculations and a terminal monitor for Bybit BTCUSDT market data. The monitor reads two public feeds and requires no API key.

## Terminal monitor

Run `cargo run -p server-bot` from the workspace root. Both fields use Bybit BTCUSDT linear futures.

- **Price** is the latest trade price.
- **1m book imbalance** is the mean sampled ratio in the last closed UTC one-minute bucket. Each observation sums resting BTC quantities within ±3% of the best bid/ask midpoint, including the boundaries, and computes `(bids − asks) / (bids + asks)`.
- **RSI** is Wilder RSI(25) of those bar means, seeded with the first 25 changes. A flat series yields 50. The oscillator needs 26 valid bars to warm up.

The monitor reconstructs the 1,000-level book and samples the first update of each exchange second. Each sample uses the widest symmetric band visible on both sides, capped at ±3%. The live reading shows the actual band. The one-minute mean and RSI use these variable-depth samples. Empty or crossed books are unavailable. Missing observations are skipped. Bars average the valid observations received, including a partial startup bar. Reconnects rebuild the book from a fresh snapshot and retain the in-memory oscillator history.

The calculation follows the inspectable BTC five-minute futures RSI settings in [CryptoMetricsPro](https://cryptometricspro.com/ru/orderbook). BTC quantity, midpoint and within-bar sampling are local choices because the reference supplies precomputed source imbalances.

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
