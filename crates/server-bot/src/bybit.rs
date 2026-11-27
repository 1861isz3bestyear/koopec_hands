use crate::display::Display;
use anyhow::{Context, Result, bail};
use futures_util::{SinkExt, StreamExt};
use reqwest::Client;
use serde::Deserialize;
use std::cell::RefCell;
use std::time::Duration;
use tokio::time::{self, MissedTickBehavior};
use tokio_tungstenite::{connect_async, tungstenite::Message};

const SPOT_WS: &str = "wss://stream.bybit.com/v5/public/spot";
const BOOK_URL: &str = "https://api.bybit.com/v5/market/orderbook";
const TRADE_TOPIC: &str = "publicTrade.BTCUSDT";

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

fn total_quantity(levels: &[[String; 2]]) -> Result<f64> {
    levels.iter().try_fold(0.0, |sum, [_, size]| {
        Ok(sum + size.parse::<f64>().context("Invalid book quantity")?)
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
    let mut minute = time::interval(Duration::from_secs(60));
    minute.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        minute.tick().await;
        let imbalance = match fetch_imbalance(client).await {
            Ok(Some(value)) => format!("{value:.4}"),
            Ok(None) => "unavailable".into(),
            Err(_) => "offline".into(),
        };
        let mut line = display.borrow_mut();
        line.imbalance = imbalance;
        line.draw()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_the_last_trade_price() -> Result<()> {
        let batch = r#"{"topic":"publicTrade.BTCUSDT","data":[{"p":"10"},{"p":"11"}]}"#;
        assert_eq!(latest_trade_price(batch)?.as_deref(), Some("11"));
        Ok(())
    }

    #[test]
    fn ignores_messages_without_a_price_update() -> Result<()> {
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
    fn reports_rejections_and_invalid_trade_messages() {
        let rejection = r#"{"success":false,"ret_msg":"invalid topic"}"#;
        assert!(
            latest_trade_price(rejection)
                .unwrap_err()
                .to_string()
                .contains("invalid topic")
        );
        assert!(latest_trade_price("{").is_err());
        assert!(latest_trade_price(r#"{"topic":"publicTrade.BTCUSDT","data":[{}]}"#).is_err());
    }
}
