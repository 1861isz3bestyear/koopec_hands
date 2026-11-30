use crate::display::Display;
use anyhow::{Context, Result, bail};
use calculus::{Asset, BookLevel, Currency, Price, Ticker, book_rate};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Duration;
use tokio::time::{self, MissedTickBehavior};
use tokio_tungstenite::{connect_async, tungstenite::Message};

const SPOT_WS: &str = "wss://stream.bybit.com/v5/public/spot";
const LINEAR_WS: &str = "wss://stream.bybit.com/v5/public/linear";

const TRADE_TOPIC: &str = "publicTrade.BTCUSDT";
const BOOK_TOPIC: &str = "orderbook.50.BTCUSDT";

//CONFIG FOR SMMOTH BID ASK
const TOP_LEVELS: usize = 10; //only top n levels
const DEPTH_TAU: f64 = 4.0; //weight w_i = exp(-i/tau)
const MEDIAN_WINDOW: usize = 5; //median through n snapshots
const EMA_ALPHA: f64 = 0.2; //EMA

pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let display = RefCell::new(Display::default());
    display.borrow().draw()?;
    tokio::try_join!(watch_trades(&display), watch_book(&display))?;
    Ok(())
}

async fn watch_trades(display: &RefCell<Display>) -> Result<()> {
    loop {
        if trade_session(display).await.is_err() {
            let mut line = display.borrow_mut();
            line.price = "offline".into();
            line.draw()?;
        }
        time::sleep(Duration::from_secs(5)).await;
    }
}

#[derive(Deserialize)]
struct Trade {
    #[serde(rename = "p")]
    price: String,
}

#[derive(Deserialize)]
struct TradeBatch {
    data: Vec<Trade>,
}

fn latest_trade_price(text: &str) -> Result<Option<String>> {
    let event: serde_json::Value = serde_json::from_str(text)?;
    if event["success"].as_bool() == Some(false) {
        bail!("Bybit rejected request: {}", event["ret_msg"]);
    }
    if event["topic"].as_str() != Some(TRADE_TOPIC) {
        return Ok(None);
    }
    let mut batch: TradeBatch = serde_json::from_value(event)?;
    Ok(batch.data.pop().map(|trade| trade.price))
}

async fn trade_session(display: &RefCell<Display>) -> Result<()> {
    let (mut socket, _) = connect_async(SPOT_WS).await?;
    let subscription = serde_json::json!({
        "op": "subscribe",
        "args": [TRADE_TOPIC]
    });
    socket.send(Message::text(subscription.to_string())).await?;
    let mut heartbeat = time::interval(Duration::from_secs(20));
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Skip);
    heartbeat.tick().await;

    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                socket.send(Message::text(r#"{"op":"ping"}"#)).await?;
            }
            incoming = socket.next() => {
                let message = incoming.context("Websocket stream ended")??;
                match message {
                    Message::Text(text) => {
                        if let Some(price) = latest_trade_price(&text)? {
                            let mut line = display.borrow_mut();
                            line.price = price;
                            line.draw()?;
                        }
                    }
                    Message::Ping(payload) => socket.send(Message::Pong(payload)).await?,
                    Message::Close(_) => bail!("Bybit closed the connection"),
                    _ => {}
                }
            }
        }
    }
}

#[derive(Deserialize, Clone)]
struct Book {
    b: Vec<[String; 2]>,
    a: Vec<[String; 2]>,
}

//1st SMOOTHER
fn weighted_imbalance(book: &Book) -> Result<Option<f64>> {
    fn weighted_sum(rows: &[[String; 2]]) -> Result<f64> {
        let mut sum = 0.0;
        for (i, [_p, size]) in rows.iter().take(TOP_LEVELS).enumerate() {
            let q: f64 = size.parse().context("bad qty")?;
            if !q.is_finite() || q < 0.0 {
                bail!("bad qty");
            }
            sum += (-(i as f64) / DEPTH_TAU).exp() * q;
        }
        Ok(sum)
    }
    let vb = weighted_sum(&book.b)?;
    let va = weighted_sum(&book.a)?;
    let total = vb + va;
    Ok((total > 0.0).then(|| (vb - va) / total))
}

//2nd SMOOTHER. OFI between snapshots. Cont-Kukanov-Stolikov
fn compute_ofi(prev: &Book, curr: &Book) -> Result<f64> {
    fn side_delta(prev: &[[String; 2]], curr: &[[String; 2]], is_bid: bool) -> Result<f64> {
        let pm: BTreeMap<&str, f64> = prev
            .iter()
            .map(|[p, s]| Ok((p.as_str(), s.parse::<f64>()?)))
            .collect::<anyhow::Result<_>>()?;
        let cm: BTreeMap<&str, f64> = curr
            .iter()
            .map(|[p, s]| Ok((p.as_str(), s.parse::<f64>()?)))
            .collect::<anyhow::Result<_>>()?;
        let mut delta = 0.0;
        for (price, q) in &cm {
            let prev_q = pm.get(price).copied().unwrap_or(0.0);
            let d = q - prev_q;
            delta += if is_bid { d } else { -d };
        }
        for (price, q) in &pm {
            if !cm.contains_key(price) {
                delta += if is_bid { -q } else { *q };
            }
        }
        Ok(delta)
    }
    Ok(side_delta(&prev.b, &curr.b, true)? + side_delta(&prev.a, &curr.a, false)?)
}

//3rd SMOOTHER. MEDIAN FILTER + EMA
fn median(buf: &[f64]) -> Option<f64> {
    let mut v: Vec<f64> = buf.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_unstable_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    })
}

struct Smoothing {
    median_buf: Vec<f64>,
    ema: Option<f64>,
    ofi_acc: f64,
}

impl Smoothing {
    fn new() -> Self {
        Self {
            median_buf: Vec::with_capacity(MEDIAN_WINDOW),
            ema: None,
            ofi_acc: 0.0,
        }
    }

    fn push(&mut self, raw_obi: Option<f64>, ofi_delta: f64) -> Option<f64> {
        self.ofi_acc += ofi_delta;
        let Some(raw) = raw_obi else {
            return self.ema;
        };
        self.median_buf.push(raw);
        if self.median_buf.len() > MEDIAN_WINDOW {
            self.median_buf.remove(0);
        }
        let Some(med) = median(&self.median_buf) else {
            return self.ema;
        };
        self.ema = Some(match self.ema {
            Some(prev) => EMA_ALPHA * med + (1.0 - EMA_ALPHA) * prev,
            None => med,
        });
        self.ema
    }
}

fn apply_side(side: &mut Vec<[String; 2]>, changes: Vec<[String; 2]>) -> Result<()> {
    for [price, size] in changes {
        let quantity: f64 = size.parse().context("Invalid size")?;
        match side.iter().position(|level| level[0] == price) {
            Some(i) if quantity == 0.0 => {
                side.remove(i);
            }
            Some(i) => side[i][1] = size,
            None if quantity > 0.0 => side.push([price, size]),
            None => {}
        }
    }
    Ok(())
}

async fn book_session(display: &RefCell<Display>, smooth: &mut Smoothing) -> Result<()> {
    let (mut socket, _) = connect_async(LINEAR_WS).await?;
    socket
        .send(Message::text(
            serde_json::json!({
                "op": "subscribe", "args": [BOOK_TOPIC]
            })
            .to_string(),
        ))
        .await?;
    let mut book: Option<Book> = None;
    let mut report = time::interval(Duration::from_secs(1));
    let mut heartbeat = time::interval(Duration::from_secs(20));
    report.set_missed_tick_behavior(MissedTickBehavior::Skip);
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Skip);
    heartbeat.tick().await;

    loop {
        tokio::select! {
            incoming = socket.next() => {
                match incoming.context("Order book stream ended")?? {
                    Message::Text(text) => {
                        let mut event: serde_json::Value = serde_json::from_str(&text)?;
                        if event["success"].as_bool() == Some(false) {
                            bail!("Bybit rejected subscription: {}", event["ret_msg"]);
                        }
                        if event["topic"].as_str() != Some(BOOK_TOPIC) {
                            continue;
                        }
                        let update: Book = serde_json::from_value(event["data"].take())?;
                        match event["type"].as_str() {
                            Some("snapshot") => book = Some(update),
                            Some("delta") => {
                                let current = book.as_mut().context("Delat before snapshot")?;
                                let prey = current.clone();
                                apply_side(&mut current.b, update.b)?;
                                apply_side(&mut current.a, update.a)?;
                                let ofi = compute_ofi(&prey, current)?;
                                let _ = smooth.push(weighted_imbalance(current)?, ofi);
                            }
                            _ => {}
                        }
                    }
                    Message::Ping(data) => socket.send(Message::Pong(data)).await?,
                    Message::Close(_) => bail!("Bybit closed order-book strategy"),
                    _ => {}
                }
            }
            _ = report.tick() => {
                if book.is_some() {
                    let text = match smooth.ema {
                        Some(v) => format!("{:.2}%", v * 100.0),
                        None => "unavailable".to_owned(),
                    };
                    let mut line = display.borrow_mut();
                    line.imbalance = text;
                    line.draw()?;
                }
            }
            _ = heartbeat.tick() => {
                socket.send(Message::text(r#"{"op":"ping"}"#)).await?;
            }
        }
    }
}

async fn watch_book(display: &RefCell<Display>) -> Result<()> {
    loop {
        let mut smooth = Smoothing::new();
        if let Err(err) = book_session(display, &mut smooth).await {
            let mut line = display.borrow_mut();
            line.imbalance = format!("offline: {err}");
            line.draw()?;
        }
        time::sleep(Duration::from_secs(5)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_latest_trade_price_multiple_trades() -> Result<()> {
        let batch = r#"{"topic":"publicTrade.BTCUSDT","data":[{"p":"10"},{"p":"11"}]}"#;
        assert_eq!(latest_trade_price(batch)?.as_deref(), Some("11"));
        Ok(())
    }

    #[test]
    fn test_latest_trade_price_messages_without_trade_data() -> Result<()> {
        for text in [
            r#"{"success":true}"#,
            r#"{"topic":"other","data":{}}"#,
            r#"{"topic":"publicTrade.BTCUSDT","data":[]}"#,
        ] {
            assert_eq!(latest_trade_price(text)?, None);
        }
        Ok(())
    }

    #[test]
    fn test_latest_trade_price_subscription_rejection() {
        let rejection = r#"{"success":false,"ret_msg":"invalid topic"}"#;
        assert!(
            latest_trade_price(rejection)
                .unwrap_err()
                .to_string()
                .contains("invalid topic")
        );
    }

    #[test]
    fn test_latest_trade_price_malformed_json() {
        assert!(latest_trade_price("{").is_err());
    }

    #[test]
    fn test_latest_trade_price_missing_trade_price() {
        assert!(latest_trade_price(r#"{"topic":"publicTrade.BTCUSDT","data":[{}]}"#).is_err());
    }

    // #[test]
    // fn test_total_quantity_empty_book() {
    //     assert_eq!(total_quantity(&[]).unwrap(), 0.0);
    // }
    //
    // #[test]
    // fn test_total_quantity_fractional_sizes() {
    //     let levels = [["90".into(), "0.25".into()], ["91".into(), "1.5".into()]];
    //     assert_eq!(total_quantity(&levels).unwrap(), 1.75);
    // }
    //
    // #[test]
    // fn test_total_quantity_malformed_size_after_valid_level() {
    //     let levels = [["90".into(), "0.25".into()], ["92".into(), "bad".into()]];
    //     assert!(total_quantity(&levels).is_err());
    // }
    //
    // #[test]
    // fn test_total_quantity_negative_size() {
    //     assert!(total_quantity(&[["90".into(), "-1".into()]]).is_err());
    // }
    //
    // #[test]
    // fn test_total_quantity_nan_size() {
    //     assert!(total_quantity(&[["90".into(), "NaN".into()]]).is_err());
    // }
    //
    // #[test]
    // fn test_total_quantity_infinite_size() {
    //     assert!(total_quantity(&[["90".into(), "inf".into()]]).is_err());
    // }

    #[test]
    fn test_latest_trade_price_rejected_subscription_with_trade_data() {
        let message = r#"{"success":false,"ret_msg":"subscription expired","topic":"publicTrade.BTCUSDT","data":[{"p":"10"}]}"#;
        assert!(
            latest_trade_price(message)
                .unwrap_err()
                .to_string()
                .contains("subscription expired")
        );
    }

    #[test]
    fn test_latest_trade_price_malformed_trade_before_valid_trade() {
        let message = r#"{"topic":"publicTrade.BTCUSDT","data":[{},{"p":"11"}]}"#;
        assert!(latest_trade_price(message).is_err());
    }

    // #[test]
    // fn test_total_quantity_finite_sizes_with_overflowing_sum() {
    //     let levels = [["90".into(), "1e308".into()], ["89".into(), "1e308".into()]];
    //     assert!(total_quantity(&levels).is_err());
    // }
    //
    // #[tokio::test]
    // async fn test_report_order_book_transport_loss_after_valid_snapshot() -> Result<()> {
    //     let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    //     let client = Client::builder()
    //         .proxy(reqwest::Proxy::all(format!(
    //             "http://{}",
    //             proxy.local_addr()?
    //         ))?)
    //         .retry(reqwest::retry::never())
    //         .build()?;
    //     let display = RefCell::new(Display {
    //         price: "100".into(),
    //         imbalance: "75.00%".into(),
    //     });
    //     let observed = async {
    //         let (connection, _) = proxy.accept().await?;
    //         drop(connection);
    //         while display.borrow().imbalance != "offline" {
    //             tokio::task::yield_now().await;
    //         }
    //         assert_eq!(display.borrow().price, "100");
    //         Ok::<(), anyhow::Error>(())
    //     };
    //     time::timeout(Duration::from_secs(5), async {
    //         tokio::select! {
    //             result = report_order_book(&client, &display) => panic!("poller stopped: {result:?}"),
    //             result = observed => result,
    //         }
    //     }).await??;
    //     Ok(())
    // }
    //
    // struct BookFixture {
    //     server: std::process::Child,
    //     client: Client,
    // }
    //
    impl Drop for BookFixture {
        fn drop(&mut self) {
            let _ = self.server.kill();
            let _ = self.server.wait();
        }
    }

    impl BookFixture {
        fn start(status: u16, body: &str) -> Result<Self> {
            use std::io::{BufRead, BufReader};
            use std::process::{Command, Stdio};

            let script = r#"
import http.server, json, pathlib, ssl, subprocess, sys, tempfile
from urllib.parse import parse_qs, urlsplit

class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        url = urlsplit(self.path)
        query = {"category": ["linear"], "symbol": ["BTCUSDT"], "limit": ["50"]}
        if url.path != "/v5/market/orderbook" or parse_qs(url.query) != query:
            self.send_error(400, "unexpected order book request")
            return
        self.send_response(int(sys.argv[1]))
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(sys.argv[2].encode())))
        self.end_headers()
        self.wfile.write(sys.argv[2].encode())

    def log_message(self, *args):
        pass

with tempfile.TemporaryDirectory() as dirname:
    key, cert = (pathlib.Path(dirname) / name for name in ("key.pem", "cert.pem"))
    subprocess.run(["openssl", "req", "-x509", "-newkey", "ec",
                    "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-days", "1",
                    "-subj", "/CN=api.bybit.com", "-addext", "subjectAltName=DNS:api.bybit.com",
                    "-addext", "basicConstraints=CA:FALSE", "-keyout", key, "-out", cert],
                   check=True, stderr=subprocess.DEVNULL)
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain(cert, key)
    pem = cert.read_text()

with http.server.HTTPServer(("127.0.0.1", 0), Handler) as server:
    server.socket = tls.wrap_socket(server.socket, server_side=True)
    print(json.dumps([server.server_port, pem]), flush=True)
    server.timeout = 5
    server.handle_request()
"#;
            let mut server = Command::new("python3")
                .args(["-c", script, &status.to_string(), body])
                .stdout(Stdio::piped())
                .spawn()?;
            let mut ready = String::new();
            BufReader::new(server.stdout.take().context("fixture stdout")?)
                .read_line(&mut ready)?;
            if ready.is_empty() {
                bail!("HTTPS fixture failed to start: {}", server.wait()?);
            }
            let (port, pem): (u16, String) = serde_json::from_str(&ready)?;
            let client = Client::builder()
                .no_proxy()
                .resolve("api.bybit.com", ([127, 0, 0, 1], port).into())
                .tls_certs_only([reqwest::Certificate::from_pem(pem.as_bytes())?])
                .timeout(Duration::from_secs(5))
                .build()?;
            Ok(Self { server, client })
        }

        fn book(bids: &[(&str, &str)], asks: &[(&str, &str)]) -> Result<Self> {
            let response = serde_json::json!({
                "retCode": 0, "retMsg": "OK", "result": {"b": bids, "a": asks}
            });
            Self::start(200, &response.to_string())
        }
    }

    #[tokio::test]
    async fn test_fetch_imbalance_three_bid_units_to_one_ask_unit() -> Result<()> {
        let fixture = BookFixture::book(&[("90", "2"), ("89", "1")], &[("91", "1")])?;
        assert_eq!(fetch_imbalance(&fixture.client).await?, Some(0.5));
        Ok(())
    }

    #[tokio::test]
    async fn test_fetch_imbalance_ask_only_at_minus_one() -> Result<()> {
        let fixture = BookFixture::book(&[], &[("91", "2")])?;
        assert_eq!(fetch_imbalance(&fixture.client).await?, Some(-1.0));
        Ok(())
    }

    #[tokio::test]
    async fn test_fetch_imbalance_bid_only_at_plus_one() -> Result<()> {
        let fixture = BookFixture::book(&[("90", "2")], &[])?;
        assert_eq!(fetch_imbalance(&fixture.client).await?, Some(1.0));
        Ok(())
    }

    #[tokio::test]
    async fn test_fetch_book_exchange_rejection_with_unusable_result() -> Result<()> {
        let fixture = BookFixture::start(
            200,
            r#"{"retCode":10001,"retMsg":"invalid parameter","result":null}"#,
        )?;
        let err = fetch_book(&fixture.client)
            .await
            .err()
            .context("expected rejection")?;
        assert_eq!(err.to_string(), "Bybit error 10001: invalid parameter");
        Ok(())
    }

    #[tokio::test]
    async fn test_fetch_book_http_503_with_invalid_json() -> Result<()> {
        let fixture = BookFixture::start(503, "unavailable")?;
        let err = fetch_book(&fixture.client)
            .await
            .err()
            .context("expected HTTP failure")?;
        assert_eq!(
            err.downcast_ref::<reqwest::Error>()
                .and_then(|e| e.status()),
            Some(reqwest::StatusCode::SERVICE_UNAVAILABLE)
        );
        Ok(())
    }

    async fn assert_reported_book(fixture: BookFixture, expected: &str) -> Result<()> {
        let display = RefCell::new(Display {
            price: "100".into(),
            imbalance: "--".into(),
        });
        let observe = async {
            while display.borrow().imbalance == "--" {
                tokio::task::yield_now().await;
            }
            assert_eq!(display.borrow().imbalance, expected);
            assert_eq!(display.borrow().price, "100");
        };
        time::timeout(Duration::from_secs(6), async {
            tokio::select! {
                result = report_order_book(&fixture.client, &display) => panic!("poller stopped: {result:?}"),
                () = observe => {}
            }
        }).await?;
        Ok(())
    }

    #[tokio::test]
    async fn test_report_order_book_both_sides_empty() -> Result<()> {
        assert_reported_book(BookFixture::book(&[], &[])?, "unavailable").await
    }

    #[tokio::test]
    async fn test_report_order_book_one_bid_unit_to_two_ask_units() -> Result<()> {
        assert_reported_book(
            BookFixture::book(&[("99", "1")], &[("101", "2")])?,
            "32.89%",
        )
        .await
    }

    #[tokio::test]
    async fn test_report_order_book_empty_bid_side() -> Result<()> {
        assert_reported_book(BookFixture::book(&[], &[("90", "1")])?, "unavailable").await
    }

    #[tokio::test]
    async fn test_report_order_book_empty_ask_side() -> Result<()> {
        assert_reported_book(BookFixture::book(&[("90", "1")], &[])?, "unavailable").await
    }

    #[tokio::test]
    async fn test_report_order_book_both_sides_zero_quantity() -> Result<()> {
        assert_reported_book(
            BookFixture::book(&[("90", "0")], &[("91", "0")])?,
            "unavailable",
        )
        .await
    }

    #[tokio::test]
    async fn test_report_order_book_malformed_bid_price() -> Result<()> {
        assert_reported_book(
            BookFixture::book(&[("bad", "1")], &[("91", "1")])?,
            "unavailable",
        )
        .await
    }

    #[tokio::test]
    async fn test_report_order_book_malformed_ask_size() -> Result<()> {
        assert_reported_book(
            BookFixture::book(&[("90", "1")], &[("91", "bad")])?,
            "unavailable",
        )
        .await
    }

    #[tokio::test]
    async fn test_report_order_book_negative_bid_size() -> Result<()> {
        assert_reported_book(
            BookFixture::book(&[("90", "-1")], &[("91", "1")])?,
            "unavailable",
        )
        .await
    }

    #[tokio::test]
    async fn test_report_order_book_multiple_bid_levels_equal_ask_notional() -> Result<()> {
        assert_reported_book(
            BookFixture::book(&[("90", "0.5"), ("80", "1")], &[("125", "1")])?,
            "50.00%",
        )
        .await
    }
}
