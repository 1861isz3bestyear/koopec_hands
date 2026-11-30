use crate::display::Display;
use anyhow::{Context, Result, bail};
use calculus::{Asset, BookLevel, Currency, Price, Ticker, book_rate};
use futures_util::{SinkExt, StreamExt};
use reqwest::Client;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Duration;
use tokio::time::{self, MissedTickBehavior};
use tokio_tungstenite::{connect_async, tungstenite::Message};

const SPOT_WS: &str = "wss://stream.bybit.com/v5/public/spot";
const LINEAR_WS: &str = "wss://streamt.bybit.com/v5/public/linear";

const BOOK_URL: &str = "https://api.bybit.com/v5/market/orderbook";
const TRADE_TOPIC: &str = "publicTrade.BTCUSDT";
const BOOK_TOPIC: &str = "orderbook.50.BTCUSDT";

pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::builder().timeout(Duration::from_secs(10)).build()?;
    let display = RefCell::new(Display::default());
    display.borrow().draw()?;
    tokio::try_join!(watch_trades(&display), report_order_book(&client, &display))?;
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BookResponse {
    ret_code: i64,
    ret_msg: String,
    result: serde_json::Value,
}

#[derive(Deserialize)]
struct Book {
    b: Vec<[String; 2]>,
    a: Vec<[String; 2]>,
}

fn parse_levels(rows: &[[String; 2]]) -> anyhow::Result<Vec<BookLevel>> {
    let ticker = Ticker::new(Asset::BTC, Currency::USDT);
    rows.iter()
        .map(|[price, size]| {
            let price = Price::parse(price, ticker)
                .map_err(|err| anyhow::anyhow!("Invalid book price {price}: {err:?}"))?;
            let quantity = size.parse::<f64>().context("Invalid book quantity")?;
            Ok(BookLevel { price, quantity })
        })
        .collect()
}

fn imbalance(book: &Book) -> anyhow::Result<Option<f64>> {
    let bids = parse_levels(&book.b)?;
    let asks = parse_levels(&book.a)?;
    book_rate(&bids, &asks).map_err(|err| anyhow::anyhow!("Can't calculate bid share: {err:?}"))
}

fn total_quantity(levels: &[[String; 2]]) -> Result<f64> {
    levels.iter().try_fold(0.0, |sum, [_, size]| {
        let quantity = size.parse::<f64>().context("Invalid book quantity")?;
        if !quantity.is_finite() || quantity < 0.0 {
            bail!("Book quantity must be finite and nonnegative");
        }
        let total = sum + quantity;
        if !total.is_finite() {
            bail!("Book quantity total overflowed");
        }
        Ok(total)
    })
}

async fn fetch_book(client: &Client) -> Result<Book> {
    let response: BookResponse = client
        .get(BOOK_URL)
        .query(&[
            ("category", "linear"),
            ("symbol", "BTCUSDT"),
            ("limit", "50"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if response.ret_code != 0 {
        bail!("Bybit error {}: {}", response.ret_code, response.ret_msg);
    }
    Ok(serde_json::from_value(response.result)?)
}

async fn fetch_imbalance(client: &Client) -> Result<Option<f64>> {
    let book = fetch_book(client).await?;
    let bids = total_quantity(&book.b)?;
    let asks = total_quantity(&book.a)?;
    let total = bids + asks;
    Ok((total > 0.0).then(|| (bids - asks) / total))
}

async fn report_order_book(client: &Client, display: &RefCell<Display>) -> Result<()> {
    let mut second = time::interval(Duration::from_secs(1));
    second.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        second.tick().await;
        let imbalance_text = match fetch_book(client).await {
            Ok(book) => match imbalance(&book) {
                Ok(Some(rate)) => format!("{rate:.2}%"),
                Ok(None) | Err(_) => "unavailable".to_owned(),
            },
            Err(_) => "offline".to_owned(),
        };
        let mut line = display.borrow_mut();
        line.imbalance = imbalance_text;
        line.draw()?;
    }
}

//BLOCK BELLOW HAS TO BE REWRITTEN WITH FINE DDD ARCHITECTURE
//CHANGE CYCLE TO ITER
fn apply_side(side: &mut Vec<[String; 2]>, changes: Vec<[String; 2]>) -> Result<()> {
    for [price, size] in changes {
        let quantity: f64 = size.parse().context("Invalid")?;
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

async fn book_session(display: &RefCell<Display>) -> Result<()> {
    let (mut socket, _) = connect_async(LINEAR_WS).await?;
    let subscription = serde_json::json!({
        "op": "subscribe",
        "args": [BOOK_TOPIC]
    });
    socket.send(Message::text(subscription.to_string())).await?;
    let mut book: Option<Book> = None;
    let mut report = time::interval(Duration::from_secs(1));
    let mut heartbeat = time::interval(Duration::from_secs(20));
    report.set_missed_tick_behavior(MissedTickBehavior::Skip);
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    heartbeat.tick().await;

    loop {
        tokio::select! {
            incoming = socket.next() => {
                match incoming.context("Order-book stream ended")?? {
                    Message::Text(text) => {
                        let mut event: serde_json::Value = serde_json::from_str(&text)?;
                        if event["success"].as_bool() == Some(false) {
                            bail!("Bubit rejected subscription: {}", event["ret_msg"]);
                        }
                        if event ["topic"].as_str() != Some(BOOK_TOPIC) {
                            continue;
                        }
                        let update: Book = serde_json::from_value(event["data"].take())?;
                        match event["type"].as_str() {
                            Some("snapshot") => book = Some(update),
                            Some("delta") => {
                                let current = book.as_mut().context("Delta before snapshot")?;
                                apply_side(&mut current.b, update.b)?;
                                apply_side(&mut current.a, update.a)?;
                            }
                            _ => {}
                        }
                    }
                    Message::Ping(data) => socket.send(Message::Pong(data)).await?,
                    Message::Close(_) => bail!("Bybit closed order-book stream"),
                    _ => {}
                }
            }
            _ = report.tick() => {
                if let Some(current) =&book {
                    let value = match imbalance(current)? {
                        Some(rate) => format!("{rate:.2}%"),
                        None => "unavailable".to_owned(),
                    };
                    let mut line = display.borrow_mut();
                    line.imbalance = value;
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
        if book_session(display).await.is_err() {
            let mut line = display.borrow_mut();
            line.imbalance = "offline".into();
            line.draw()?;
        }
        time::sleep(Duration::from_secs(5)).await;
    }
}
//BLOCK END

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

    #[test]
    fn test_total_quantity_empty_book() {
        assert_eq!(total_quantity(&[]).unwrap(), 0.0);
    }

    #[test]
    fn test_total_quantity_fractional_sizes() {
        let levels = [["90".into(), "0.25".into()], ["91".into(), "1.5".into()]];
        assert_eq!(total_quantity(&levels).unwrap(), 1.75);
    }

    #[test]
    fn test_total_quantity_malformed_size_after_valid_level() {
        let levels = [["90".into(), "0.25".into()], ["92".into(), "bad".into()]];
        assert!(total_quantity(&levels).is_err());
    }

    #[test]
    fn test_total_quantity_negative_size() {
        assert!(total_quantity(&[["90".into(), "-1".into()]]).is_err());
    }

    #[test]
    fn test_total_quantity_nan_size() {
        assert!(total_quantity(&[["90".into(), "NaN".into()]]).is_err());
    }

    #[test]
    fn test_total_quantity_infinite_size() {
        assert!(total_quantity(&[["90".into(), "inf".into()]]).is_err());
    }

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

    #[test]
    fn test_total_quantity_finite_sizes_with_overflowing_sum() {
        let levels = [["90".into(), "1e308".into()], ["89".into(), "1e308".into()]];
        assert!(total_quantity(&levels).is_err());
    }

    #[tokio::test]
    async fn test_report_order_book_transport_loss_after_valid_snapshot() -> Result<()> {
        let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let client = Client::builder()
            .proxy(reqwest::Proxy::all(format!(
                "http://{}",
                proxy.local_addr()?
            ))?)
            .retry(reqwest::retry::never())
            .build()?;
        let display = RefCell::new(Display {
            price: "100".into(),
            imbalance: "75.00%".into(),
        });
        let observed = async {
            let (connection, _) = proxy.accept().await?;
            drop(connection);
            while display.borrow().imbalance != "offline" {
                tokio::task::yield_now().await;
            }
            assert_eq!(display.borrow().price, "100");
            Ok::<(), anyhow::Error>(())
        };
        time::timeout(Duration::from_secs(5), async {
            tokio::select! {
                result = report_order_book(&client, &display) => panic!("poller stopped: {result:?}"),
                result = observed => result,
            }
        }).await??;
        Ok(())
    }

    struct BookFixture {
        server: std::process::Child,
        client: Client,
    }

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
