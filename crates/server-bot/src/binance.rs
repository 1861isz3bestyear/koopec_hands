use crate::book_imbalance::BookImbalanceIndicator;
use crate::display::Display;
use crate::persistence::save_closed_sample;
use aggregation::outcome::ClosedOscilatorSample;
use anyhow::{Context, Result, bail};
use calculus::oscillators::Imbalance;
use calculus::types::TimeFrame;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Duration;
use storage::Store;
use tokio::time;
use tokio_tungstenite::{connect_async, tungstenite::Message};

const BOOK_WS: &str = "wss://fstream.binance.com/public/ws";
const BOOK_TOPIC: &str = "btcusdt@depth@100ms";
const BOOK_SNAPSHOT_URL: &str = "https://fapi.binance.com/fapi/v1/depth?symbol=BTCUSDT&limit=1000";

pub async fn run(frame: TimeFrame) -> Result<(), Box<dyn std::error::Error>> {
    let endpoint = format!("{BOOK_WS}/{BOOK_TOPIC}");
    let display = RefCell::new(Display::default());
    let store = storage::Store::open("oscillators.sqlite").await?;
    display.borrow().draw()?;
    watch_book(&display, &endpoint, &store, frame).await?;
    Ok(())
}

#[derive(Deserialize, Clone)]
struct Book {
    b: Vec<[String; 2]>,
    a: Vec<[String; 2]>,
}

#[derive(Deserialize)]
struct BinanceSnapshot {
    #[serde(rename = "lastUpdateId")]
    last_update_id: u64,
    bids: Vec<[String; 2]>,
    asks: Vec<[String; 2]>,
}

#[derive(Deserialize)]
struct BinanceUpdate {
    #[serde(rename = "U")]
    first_id: u64,
    #[serde(rename = "u")]
    last_id: u64,
    #[serde(rename = "pu")]
    previous_id: u64,
    #[serde(rename = "E")]
    event_ms: u64,
    #[serde(flatten)]
    levels: Book,
}

type Side = BTreeMap<Decimal, Decimal>;

fn apply_side(side: &mut Side, changes: Vec<[String; 2]>) -> Result<()> {
    for [price, size] in changes {
        let price: Decimal = price.parse()?;
        let quantity: Decimal = size.parse()?;
        anyhow::ensure!(
            price > Decimal::ZERO && quantity >= Decimal::ZERO,
            "invalid book level"
        );
        if quantity.is_zero() {
            side.remove(&price);
        } else {
            side.insert(price, quantity);
        }
    }
    Ok(())
}

#[derive(Default)]
struct Depth {
    bids: Side,
    asks: Side,
}

impl Depth {
    fn ratio(&self) -> Result<Option<(Imbalance, Decimal)>> {
        let (Some((&bid, _)), Some((&ask, _))) =
            (self.bids.last_key_value(), self.asks.first_key_value())
        else {
            return Ok(None);
        };
        if bid >= ask {
            return Ok(None);
        }
        let mid = (bid + ask) / Decimal::TWO;
        let (&lowest_bid, _) = self.bids.first_key_value().context("missing lowest bid")?;
        let (&highest_ask, _) = self.asks.last_key_value().context("missing highest ask")?;
        let band = (mid * Decimal::new(3, 2))
            .min(mid - lowest_bid)
            .min(highest_ask - mid);
        let bids: Decimal = self.bids.range((mid - band)..).map(|(_, q)| q).sum();
        let asks: Decimal = self.asks.range(..=(mid + band)).map(|(_, q)| q).sum();
        let imbalance = Imbalance::from_depths(bids, asks).map_err(|_| {
            anyhow::anyhow!("Could not calculate imbalance from {bids} bid and {asks} ask depth")
        })?;
        Ok(imbalance.map(|value| (value, band / mid * Decimal::ONE_HUNDRED)))
    }
}

async fn flush_closed_sample(
    store: &Store,
    pending: &mut Option<ClosedOscilatorSample>,
) -> Result<()> {
    if let Some(sample) = pending.as_ref() {
        save_closed_sample(store, "binance", "BTCUSDT", "book_imbalance", sample).await?;
        *pending = None;
    }
    Ok(())
}

async fn book_session(
    endpoint: &str,
    snapshot_url: &str,
    display: &RefCell<Display>,
    indicator: &mut BookImbalanceIndicator,
    store: &Store,
    pending: &mut Option<ClosedOscilatorSample>,
) -> Result<()> {
    flush_closed_sample(store, pending).await?;
    let (mut socket, _) = connect_async(endpoint).await?;

    let snapshot: BinanceSnapshot = reqwest::Client::new()
        .get(snapshot_url)
        .timeout(Duration::from_secs(10))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let snapshot_id = snapshot.last_update_id;
    let mut current = Depth::default();
    apply_side(&mut current.bids, snapshot.bids)?;
    apply_side(&mut current.asks, snapshot.asks)?;

    let mut previous_id = None;

    loop {
        let message = socket.next().await.context("Binance book stream ended")??;
        let update: BinanceUpdate = match message {
            Message::Text(text) => serde_json::from_str(&text)?,
            Message::Ping(payload) => {
                socket.send(Message::Pong(payload)).await?;
                continue;
            }
            Message::Close(_) => bail!("Binance closed book stream"),
            _ => continue,
        };

        match previous_id {
            None if update.last_id < snapshot_id => continue,
            None if update.first_id > snapshot_id => {
                bail!("First Binance update does not overlap the snapshot");
            }
            Some(id) if update.previous_id != id => {
                bail!("Gap in Binance book updates");
            }
            _ => {}
        }
        apply_side(&mut current.bids, update.levels.b)?;
        apply_side(&mut current.asks, update.levels.a)?;
        previous_id = Some(update.last_id);

        let second = update.event_ms / 1000;
        if indicator.accepts(second) {
            let ratio = current.ratio()?;
            *pending = indicator
                .observe(second, ratio.map(|(value, _)| value))
                .map_err(|err| anyhow::anyhow!("book aggregation failed: {err:?}"))?;
            flush_closed_sample(store, pending).await?;
            let reading = indicator.reading();
            let mut line = display.borrow_mut();
            line.update_rsi(reading.rsi, ratio.is_some());
            line.update_imbalance(indicator.frame(), ratio, reading.mean);
            line.draw()?;
        }
    }
}

async fn watch_book(
    display: &RefCell<Display>,
    endpoint: &str,
    store: &Store,
    frame: TimeFrame,
) -> Result<()> {
    let mut pending = None;
    let mut indicator = BookImbalanceIndicator::new(frame);
    loop {
        if let Err(err) = book_session(
            endpoint,
            BOOK_SNAPSHOT_URL,
            display,
            &mut indicator,
            store,
            &mut pending,
        )
        .await
        {
            let mut line = display.borrow_mut();
            line.update_rsi(None, false);
            line.imbalance = format!("offline: {err}");
            line.draw()?;
        }
        time::sleep(Duration::from_secs(5)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels(rows: &[(&str, &str)]) -> Vec<[String; 2]> {
        rows.iter().map(|&(p, q)| [p.into(), q.into()]).collect()
    }

    #[test]
    fn test_ratio_band_edges_and_delta_replacement() -> Result<()> {
        let mut d = Depth::default();
        assert_eq!(d.ratio()?, None);
        apply_side(
            &mut d.bids,
            levels(&[("99", "3"), ("97", "5"), ("96.99", "100")]),
        )?;
        apply_side(
            &mut d.asks,
            levels(&[("101", "1"), ("103", "1"), ("103.01", "200")]),
        )?;
        assert_eq!(
            d.ratio()?.map(|(value, band)| (value.value(), band)),
            Some((0.6, Decimal::new(3, 0)))
        );
        apply_side(&mut d.bids, levels(&[("97.0", "0"), ("96.99", "0")]))?;
        assert_eq!(
            d.ratio()?.map(|(value, band)| (value.value(), band)),
            Some((0.5, Decimal::ONE))
        );
        apply_side(&mut d.bids, levels(&[("105", "1")]))?;
        assert_eq!(d.ratio()?, None);
        assert!(apply_side(&mut d.asks, levels(&[("101", "-1")])).is_err());
        Ok(())
    }

    #[tokio::test]
    async fn test_book_session_wss_starts_tls_handshake() -> Result<()> {
        use tokio::io::AsyncReadExt;
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let endpoint = format!("wss://{}", listener.local_addr()?);
        let exchange = async {
            let (mut socket, _) = listener.accept().await?;
            let mut header = [0; 6];
            socket.read_exact(&mut header).await?;
            assert_eq!(header[0], 22); // TLS handshake record
            assert_eq!(header[5], 1); // ClientHello
            Ok::<_, anyhow::Error>(())
        };
        let display = RefCell::new(Display::default());
        let store = Store::open(":memory:").await?;
        let mut pending = None;
        let mut bars = BookImbalanceIndicator::new(TimeFrame::M5);
        let (received, session) = time::timeout(Duration::from_secs(5), async {
            tokio::join!(
                exchange,
                book_session(
                    &endpoint,
                    BOOK_SNAPSHOT_URL,
                    &display,
                    &mut bars,
                    &store,
                    &mut pending
                )
            )
        })
        .await?;
        received?;
        assert!(session.is_err()); // Peer closed after receiving the ClientHello.
        Ok(())
    }

    async fn replay(messages: &[&str]) -> Result<(Display, BookImbalanceIndicator, anyhow::Error)> {
        let store = Store::open(":memory:").await?;
        replay_with_store(messages, &store).await
    }

    async fn replay_with_store(
        messages: &[&str],
        store: &Store,
    ) -> Result<(Display, BookImbalanceIndicator, anyhow::Error)> {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        use tokio::net::TcpListener;

        // Plain WS replay bypasses the TLS handshake that initializes rustls in production.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let ws = TcpListener::bind(("127.0.0.1", 0)).await?;
        let http = TcpListener::bind(("127.0.0.1", 0)).await?;
        let endpoint = format!("ws://{}", ws.local_addr()?);
        let snapshot_url = format!("http://{}/depth", http.local_addr()?);
        let exchange = async {
            let mut peer = tokio_tungstenite::accept_async(ws.accept().await?.0).await?;
            let (mut client, _) = http.accept().await?;
            let mut headers = BufReader::new(&mut client).lines();
            while let Some(line) = headers.next_line().await? {
                if line.is_empty() {
                    break;
                }
            }
            let body = r#"{"lastUpdateId":10,"bids":[["99","1"],["97","1"]],"asks":[["101","1"],["103","1"]]}"#;
            client
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await?;
            peer.send(Message::Ping(vec![42].into())).await?;
            assert_eq!(
                peer.next().await.context("missing pong")??,
                Message::Pong(vec![42].into())
            );
            for &msg in messages {
                peer.send(Message::text(msg.to_owned())).await?;
            }
            peer.close(None).await?;
            Ok::<_, anyhow::Error>(())
        };
        let display = RefCell::new(Display::default());
        let mut pending = None;
        let mut bars = BookImbalanceIndicator::new(TimeFrame::M5);
        let (sent, session) = time::timeout(Duration::from_secs(5), async {
            tokio::join!(
                exchange,
                book_session(
                    &endpoint,
                    &snapshot_url,
                    &display,
                    &mut bars,
                    store,
                    &mut pending
                )
            )
        })
        .await?;
        sent?;
        Ok((display.into_inner(), bars, session.unwrap_err()))
    }

    #[tokio::test]
    async fn test_book_session_stale_then_overlap_then_same_second_delta_then_bar_close()
    -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("oscillators.sqlite");
        let store = Store::open(&path).await?;
        let (display, bars, error) = replay_with_store(
            &[
                r#"{"U":8,"u":9,"pu":7,"E":0,"b":[["97","99"]],"a":[]}"#,
                r#"{"U":10,"u":10,"pu":9,"E":0,"b":[],"a":[]}"#,
                r#"{"U":11,"u":11,"pu":10,"E":100,"b":[["99","5"]],"a":[]}"#,
                r#"{"U":12,"u":12,"pu":11,"E":1000,"b":[],"a":[]}"#,
                r#"{"U":13,"u":13,"pu":12,"E":300000,"b":[],"a":[]}"#,
            ],
            &store,
        )
        .await?;
        assert!(error.to_string().contains("closed book stream"));
        let options = sqlx::sqlite::SqliteConnectOptions::new().filename(&path);
        let db = sqlx::SqlitePool::connect_with(options).await?;
        type StoredRow = (String, String, String, i64, i64, Option<f64>, Option<f64>);
        let rows: Vec<StoredRow> =
            sqlx::query_as("SELECT exchange, symbol, indicator, frame_seconds, end_second, mean, rsi FROM oscillator_samples")
                .fetch_all(&db).await?;
        assert_eq!(
            rows,
            vec![(
                "binance".into(),
                "BTCUSDT".into(),
                "book_imbalance".into(),
                300,
                300,
                Some(0.25),
                None
            )]
        );
        assert_eq!(bars.reading().mean, Some(0.25));
        assert_eq!(display.imbalance, "live +0.5000 (±3.0000%)  5m +0.2500");
        assert_eq!(display.confirm, "warming up");
        Ok(())
    }

    #[tokio::test]
    async fn test_flush_closed_sample_failed_write_then_retry_existing_key() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("retry.sqlite");
        let store = Store::open(&path).await?;
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(&path),
        )
        .await?;
        sqlx::query("INSERT INTO oscillator_samples VALUES ('binance','BTCUSDT',60,'book_imbalance',60,NULL,NULL)").execute(&db).await?;
        sqlx::query("CREATE TRIGGER reject_update BEFORE UPDATE ON oscillator_samples BEGIN SELECT RAISE(ABORT, 'write failed'); END").execute(&db).await?;
        let mut pending = Some(ClosedOscilatorSample {
            frame: TimeFrame::M1,
            end_second: 60,
            mean: Some(0.25),
            rsi: calculus::oscillators::rsi::Rsi::new(75.0),
        });
        assert!(flush_closed_sample(&store, &mut pending).await.is_err());
        assert!(pending.is_some());
        sqlx::query("DROP TRIGGER reject_update")
            .execute(&db)
            .await?;
        flush_closed_sample(&store, &mut pending).await?;
        assert!(pending.is_none());
        let rows: Vec<(f64, f64)> = sqlx::query_as("SELECT mean, rsi FROM oscillator_samples")
            .fetch_all(&db)
            .await?;
        assert_eq!(rows, vec![(0.25, 75.0)]);
        Ok(())
    }

    #[tokio::test]
    async fn test_book_session_first_update_above_snapshot() -> Result<()> {
        let (display, _, error) =
            replay(&[r#"{"U":11,"u":12,"pu":10,"E":0,"b":[],"a":[]}"#]).await?;
        assert!(error.to_string().contains("does not overlap"));
        assert_eq!(display.imbalance, "--");
        Ok(())
    }

    #[tokio::test]
    async fn test_book_session_overlap_then_gap() -> Result<()> {
        let (display, bars, error) = replay(&[
            r#"{"U":9,"u":11,"pu":8,"E":0,"b":[["104","1"]],"a":[]}"#,
            r#"{"U":13,"u":13,"pu":12,"E":300000,"b":[["104","0"]],"a":[]}"#,
        ])
        .await?;
        assert!(error.to_string().contains("Gap"));
        assert_eq!(display.imbalance, "unavailable (empty or crossed book)");
        assert_eq!(display.confirm, "unavailable");
        assert_eq!(bars.reading().mean, None);
        Ok(())
    }

    #[tokio::test]
    async fn test_book_session_crossed_book_then_crossing_bid_removed() -> Result<()> {
        let (display, _, error) = replay(&[
            r#"{"U":10,"u":10,"pu":9,"E":0,"b":[["104","1"]],"a":[]}"#,
            r#"{"U":11,"u":11,"pu":10,"E":1000,"b":[["104","0"]],"a":[]}"#,
        ])
        .await?;
        assert!(error.to_string().contains("closed book stream"));
        assert!(display.imbalance.starts_with("live +0.0000"));
        assert_eq!(display.confirm, "warming up");
        Ok(())
    }
}
