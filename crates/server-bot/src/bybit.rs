// use crate::display::Display;
// use anyhow::{Context, Result, bail};
// use crate::book_imbalance::BookImbalanceIndicator;
// use calculus::{oscillators::Imbalance, types::TimeFrame};
// use futures_util::{SinkExt, StreamExt};
// use rust_decimal::{Decimal, prelude::ToPrimitive};
// use serde::Deserialize;
// use std::cell::RefCell;
// use std::collections::BTreeMap;
// use std::time::Duration;
// use tokio::time::{self, MissedTickBehavior};
// use tokio_tungstenite::{connect_async, tungstenite::Message};
//
// const TRADE_WS: &str = "wss://fstream.binance.com/market/ws";
// const BINANCE_TRADE_TOPIC: &str = "btcusdt@aggTrade";
// const BOOK_WS: &str = "wss://fstream.binance.com/public/ws";
// const BOOK_TOPIC_BINANCE: &str = "btcusdt@depth@100ms";
// const BOOK_SNAPSHOT_URL: &str = "https://fapi.binance.com/fapi/v1/depth?symbol=BTCUSDT&limit=1000";
//
// //  CONNECT directly to each stream: format!("{TRADE_WS}/{TRADE_TOPIC}") and
// //  format!("{BOOK_WS}/{BOOK_TOPIC}")
// //  limit=1000 is initial depth per side
// const BOOK_FRAME: TimeFrame = TimeFrame::M5;
// const LINEAR_WS: &str = "wss://stream.bybit.com/v5/public/linear";
// const TRADE_TOPIC: &str = "publicTrade.BTCUSDT";
// const BOOK_TOPIC: &str = "orderbook.1000.BTCUSDT";
//
// pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
//     let display = RefCell::new(Display::default());
//     display.borrow().draw()?;
//     tokio::try_join!(
//         watch_trades(&display, LINEAR_WS),
//         watch_book(&display, LINEAR_WS)
//     )?;
//     Ok(())
// }
//
// async fn watch_trades(display: &RefCell<Display>, endpoint: &str) -> Result<()> {
//     loop {
//         if trade_session(endpoint, display).await.is_err() {
//             let mut line = display.borrow_mut();
//             line.price = "offline".into();
//             line.draw()?;
//         }
//         time::sleep(Duration::from_secs(5)).await;
//     }
// }
//
// #[derive(Deserialize)]
// struct Trade {
//     #[serde(rename = "p")]
//     price: String,
// }
//
// #[derive(Deserialize)]
// struct TradeBatch {
//     data: Vec<Trade>,
// }
//
// fn latest_trade_price(text: &str) -> Result<Option<String>> {
//     let event: serde_json::Value = serde_json::from_str(text)?;
//     if event["success"].as_bool() == Some(false) {
//         bail!("Exchange rejected request: {}", event["ret_msg"]);
//     }
//     if event["topic"].as_str() != Some(TRADE_TOPIC) {
//         return Ok(None);
//     }
//     let mut batch: TradeBatch = serde_json::from_value(event)?;
//     Ok(batch.data.pop().map(|trade| trade.price))
// }
//
// async fn trade_session(endpoint: &str, display: &RefCell<Display>) -> Result<()> {
//     let (mut socket, _) = connect_async(endpoint).await?;
//     let subscription = serde_json::json!({
//         "op": "subscribe",
//         "args": [TRADE_TOPIC]
//     });
//     socket.send(Message::text(subscription.to_string())).await?;
//     let mut heartbeat = time::interval(Duration::from_secs(20));
//     heartbeat.set_missed_tick_behavior(MissedTickBehavior::Skip);
//     heartbeat.tick().await;
//
//     loop {
//         tokio::select! {
//             _ = heartbeat.tick() => {
//                 socket.send(Message::text(r#"{"op":"ping"}"#)).await?;
//             }
//             incoming = socket.next() => {
//                 let message = incoming.context("Websocket stream ended")??;
//                 match message {
//                     Message::Text(text) => {
//                         if let Some(price) = latest_trade_price(&text)? {
//                             let mut line = display.borrow_mut();
//                             line.price = price;
//                             line.draw()?;
//                         }
//                     }
//                     Message::Ping(payload) => socket.send(Message::Pong(payload)).await?,
//                     Message::Close(_) => bail!("Exchange closed the connection"),
//                     _ => {}
//                 }
//             }
//         }
//     }
// }
//
// #[derive(Deserialize, Clone)]
// struct Book {
//     b: Vec<[String; 2]>,
//     a: Vec<[String; 2]>,
// }
//
// type Side = BTreeMap<Decimal, Decimal>;
//
// fn apply_side(side: &mut Side, changes: Vec<[String; 2]>) -> Result<()> {
//     for [price, size] in changes {
//         let price: Decimal = price.parse()?;
//         let quantity: Decimal = size.parse()?;
//         anyhow::ensure!(
//             price > Decimal::ZERO && quantity >= Decimal::ZERO,
//             "invalid book level"
//         );
//         if quantity.is_zero() {
//             side.remove(&price);
//         } else {
//             side.insert(price, quantity);
//         }
//     }
//     Ok(())
// }
//
// #[derive(Default)]
// struct Depth {
//     bids: Side,
//     asks: Side,
// }
//
// impl Depth {
//     fn ratio(&self) -> Option<(f64, Decimal)> {
//         let (&bid, _) = self.bids.last_key_value()?;
//         let (&ask, _) = self.asks.first_key_value()?;
//         if bid >= ask {
//             return None;
//         }
//         let mid = (bid + ask) / Decimal::TWO;
//         let band = (mid * Decimal::new(3, 2))
//             .min(mid - self.bids.first_key_value()?.0)
//             .min(self.asks.last_key_value()?.0 - mid);
//         let low = mid - band;
//         let high = mid + band;
//         let bids: Decimal = self.bids.range(low..).map(|(_, q)| q).sum();
//         let asks: Decimal = self.asks.range(..=high).map(|(_, q)| q).sum();
//         Some((
//             ((bids - asks).checked_div(bids + asks)?).to_f64()?,
//             band / mid * Decimal::ONE_HUNDRED,
//         ))
//     }
// }
//
// async fn book_session(
//     endpoint: &str,
//     display: &RefCell<Display>,
//     bars: &mut BookImbalanceIndicator,
// ) -> Result<()> {
//     let (mut socket, _) = connect_async(endpoint).await?;
//     socket
//         .send(Message::text(
//             serde_json::json!({
//                 "op": "subscribe", "args": [BOOK_TOPIC]
//             })
//             .to_string(),
//         ))
//         .await?;
//     let mut book: Option<Depth> = None;
//     let mut heartbeat = time::interval(Duration::from_secs(20));
//     heartbeat.set_missed_tick_behavior(MissedTickBehavior::Skip);
//     heartbeat.tick().await;
//
//     loop {
//         tokio::select! {
//             incoming = socket.next() => {
//                 match incoming.context("Order book stream ended")?? {
//                     Message::Text(text) => {
//                         let mut event: serde_json::Value = serde_json::from_str(&text)?;
//                         if event["success"].as_bool() == Some(false) {
//                             bail!("Bybit rejected subscription: {}", event["ret_msg"]);
//                         }
//                         if event["topic"].as_str() != Some(BOOK_TOPIC) {
//                             continue;
//                         }
//                         let update: Book = serde_json::from_value(event["data"].take())?;
//                         match event["type"].as_str() {
//                             Some("snapshot") => book = Some(Depth::default()),
//                             Some("delta") => {}
//                             _ => continue,
//                         }
//                         let current = book.as_mut().context("delta before snapshot")?;
//                         apply_side(&mut current.bids, update.b)?;
//                         apply_side(&mut current.asks, update.a)?;
//                         let second = event["ts"].as_u64().context("missing book timestamp")? / 1000;
//                         if bars.accepts(second) {
//                             let ratio = current.ratio().and_then(|(value, depth)| {
//                                 Imbalance::new(value).map(|imbalance| (imbalance, depth))
//                             });
//                             let reading = bars.observe(second, ratio.map(|(value, _)| value))
//                                 .map_err(|err| anyhow::anyhow!("book aggregation failed: {err:?}"))?;
//                             let mut line = display.borrow_mut();
//                             line.update_rsi(reading.rsi, ratio.is_some());
//                             line.update_imbalance(bars.frame(), ratio, reading.mean);
//                             line.draw()?;
//                         }
//                     }
//                     Message::Ping(data) => socket.send(Message::Pong(data)).await?,
//                     Message::Close(_) => bail!("Exchange closed order-book strategy"),
//                     _ => {}
//                 }
//             }
//             _ = heartbeat.tick() => {
//                 socket.send(Message::text(r#"{"op":"ping"}"#)).await?;
//             }
//         }
//     }
// }
//
// async fn watch_book(display: &RefCell<Display>, endpoint: &str) -> Result<()> {
//     let mut smooth = BookImbalanceIndicator::new(BOOK_FRAME);
//     loop {
//         if let Err(err) = book_session(endpoint, display, &mut smooth).await {
//             let mut line = display.borrow_mut();
//             line.imbalance = format!("offline: {err}");
//             line.draw()?;
//         }
//         time::sleep(Duration::from_secs(5)).await;
//     }
// }
//
// #[cfg(test)]
// mod tests {
//     use super::*;
//
//     #[test]
//     fn test_latest_trade_price_multiple_trades() -> Result<()> {
//         let batch = r#"{"topic":"publicTrade.BTCUSDT","data":[{"p":"10"},{"p":"11"}]}"#;
//         assert_eq!(latest_trade_price(batch)?.as_deref(), Some("11"));
//         Ok(())
//     }
//
//     #[test]
//     fn test_latest_trade_price_messages_without_trade_data() -> Result<()> {
//         for text in [
//             r#"{"success":true}"#,
//             r#"{"topic":"other","data":{}}"#,
//             r#"{"topic":"publicTrade.BTCUSDT","data":[]}"#,
//         ] {
//             assert_eq!(latest_trade_price(text)?, None);
//         }
//         Ok(())
//     }
//
//     #[test]
//     fn test_latest_trade_price_subscription_rejection() {
//         let rejection = r#"{"success":false,"ret_msg":"invalid topic"}"#;
//         assert!(
//             latest_trade_price(rejection)
//                 .unwrap_err()
//                 .to_string()
//                 .contains("invalid topic")
//         );
//     }
//
//     #[test]
//     fn test_latest_trade_price_malformed_json() {
//         assert!(latest_trade_price("{").is_err());
//     }
//
//     #[test]
//     fn test_latest_trade_price_missing_trade_price() {
//         assert!(latest_trade_price(r#"{"topic":"publicTrade.BTCUSDT","data":[{}]}"#).is_err());
//     }
//
//     #[test]
//     fn test_latest_trade_price_rejected_subscription_with_trade_data() {
//         let message = r#"{"success":false,"ret_msg":"subscription expired","topic":"publicTrade.BTCUSDT","data":[{"p":"10"}]}"#;
//         assert!(
//             latest_trade_price(message)
//                 .unwrap_err()
//                 .to_string()
//                 .contains("subscription expired")
//         );
//     }
//
//     #[test]
//     fn test_latest_trade_price_malformed_trade_before_valid_trade() {
//         let message = r#"{"topic":"publicTrade.BTCUSDT","data":[{},{"p":"11"}]}"#;
//         assert!(latest_trade_price(message).is_err());
//     }
//
//     fn levels(rows: &[(&str, &str)]) -> Vec<[String; 2]> {
//         rows.iter().map(|&(p, q)| [p.into(), q.into()]).collect()
//     }
//
//     #[test]
//     fn test_ratio_band_edges_and_delta_replacement() -> Result<()> {
//         let mut d = Depth::default();
//         assert_eq!(d.ratio(), None);
//         apply_side(
//             &mut d.bids,
//             levels(&[("99", "3"), ("97", "5"), ("96.99", "100")]),
//         )?;
//         apply_side(
//             &mut d.asks,
//             levels(&[("101", "1"), ("103", "1"), ("103.01", "200")]),
//         )?;
//         assert_eq!(d.ratio(), Some((0.6, Decimal::new(3, 0))));
//         apply_side(&mut d.bids, levels(&[("97.0", "0"), ("96.99", "0")]))?;
//         assert_eq!(d.ratio(), Some((0.5, Decimal::ONE)));
//         apply_side(&mut d.bids, levels(&[("105", "1")]))?;
//         assert_eq!(d.ratio(), None);
//         assert!(apply_side(&mut d.asks, levels(&[("101", "-1")])).is_err());
//         Ok(())
//     }
//
//     #[tokio::test]
//     async fn test_book_session_wss_starts_tls_handshake() -> Result<()> {
//         use tokio::io::AsyncReadExt;
//         let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
//         let endpoint = format!("wss://{}", listener.local_addr()?);
//         let exchange = async {
//             let (mut socket, _) = listener.accept().await?;
//             let mut header = [0; 6];
//             socket.read_exact(&mut header).await?;
//             assert_eq!(header[0], 22); // TLS handshake record
//             assert_eq!(header[5], 1); // ClientHello
//             Ok::<_, anyhow::Error>(())
//         };
//         let display = RefCell::new(Display::default());
//         let mut bars = BookImbalanceIndicator::new(BOOK_FRAME);
//         let (received, session) = time::timeout(Duration::from_secs(5), async {
//             tokio::join!(exchange, book_session(&endpoint, &display, &mut bars))
//         })
//         .await?;
//         received?;
//         assert!(session.is_err()); // Peer closed after receiving the ClientHello.
//         Ok(())
//     }
//
//     type Peer = tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>;
//
//     async fn subscribed_peer(listener: tokio::net::TcpListener, topic: &str) -> Result<Peer> {
//         let (connection, _) = listener.accept().await?;
//         let mut peer = tokio_tungstenite::accept_async(connection).await?;
//         let msg = peer.next().await.context("missing subscription")??;
//         let json: serde_json::Value = serde_json::from_str(msg.to_text()?)?;
//         assert_eq!(json, serde_json::json!({"op":"subscribe","args":[topic]}));
//         Ok(peer)
//     }
//
//     #[tokio::test]
//     async fn test_watch_trades_batch_ping_close_then_offline() -> Result<()> {
//         let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
//         let endpoint = format!("ws://{}", listener.local_addr()?);
//         let display = RefCell::new(Display::default());
//         let exchange = async {
//             let mut peer = subscribed_peer(listener, TRADE_TOPIC).await?;
//             peer.send(Message::text(
//                 r#"{"topic":"publicTrade.BTCUSDT","data":[{"p":"10"},{"p":"11"}]}"#,
//             ))
//             .await?;
//             peer.send(Message::Ping(vec![42].into())).await?;
//             assert_eq!(
//                 peer.next().await.context("missing pong")??,
//                 Message::Pong(vec![42].into())
//             );
//             assert_eq!(display.borrow().price, "11");
//             peer.close(None).await?;
//             while display.borrow().price != "offline" {
//                 tokio::task::yield_now().await;
//             }
//             assert_eq!(display.borrow().imbalance, "--");
//             Ok(())
//         };
//         time::timeout(Duration::from_secs(5),async {
//             tokio::select! { result=watch_trades(&display,&endpoint)=>result, result=exchange=>result }
//         }).await?
//     }
//
//     #[tokio::test]
//     async fn test_watch_book_snapshot_delta_report_close_then_offline() -> Result<()> {
//         let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
//         let endpoint = format!("ws://{}", listener.local_addr()?);
//         let display = RefCell::new(Display::default());
//         let exchange = async {
//             let mut peer = subscribed_peer(listener, BOOK_TOPIC).await?;
//             for (kind, bids, asks) in [
//                 ("snapshot", levels(&[]), levels(&[])),
//                 (
//                     "delta",
//                     levels(&[("99", "3"), ("97", "1")]),
//                     levels(&[("101", "1"), ("103", "1")]),
//                 ),
//             ] {
//                 let update = serde_json::json!({"topic":BOOK_TOPIC,"type":kind,"ts":if kind=="snapshot" {0} else {1000},"data":{"b":bids,"a":asks}});
//                 peer.send(Message::text(update.to_string())).await?;
//                 let expected = if kind == "snapshot" {
//                     "unavailable (empty or crossed book)".to_owned()
//                 } else {
//                     format!("live +0.3333 (±3.0000%)  {BOOK_FRAME} pending")
//                 };
//                 while display.borrow().imbalance != expected {
//                     tokio::task::yield_now().await;
//                 }
//             }
//             peer.close(None).await?;
//             while !display.borrow().imbalance.starts_with("offline:") {
//                 tokio::task::yield_now().await;
//             }
//             assert_eq!(display.borrow().price, "--");
//             Ok(())
//         };
//         time::timeout(Duration::from_secs(6), async {
//             tokio::select! {result=watch_book(&display,&endpoint)=>result, result=exchange=>result}
//         })
//         .await?
//     }
//
//     #[tokio::test]
//     async fn test_book_session_snapshot_then_bid_increase_then_ask_increase() -> Result<()> {
//         let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
//         let endpoint = format!("ws://{}", listener.local_addr()?);
//         let exchange = async {
//             let mut peer = subscribed_peer(listener, BOOK_TOPIC).await?;
//             for (ts, kind, bids, asks) in [
//                 (
//                     0,
//                     "snapshot",
//                     levels(&[("99", "1"), ("97", "1")]),
//                     levels(&[("101", "1"), ("103", "1")]),
//                 ),
//                 (1000, "delta", levels(&[("99", "5")]), vec![]),
//                 (1100, "delta", vec![], levels(&[("101", "99")])),
//                 (60000, "delta", vec![], vec![]),
//             ] {
//                 let event = serde_json::json!({"topic":BOOK_TOPIC,"ts":ts,"type":kind,"data":{"b":bids,"a":asks}});
//                 peer.send(Message::text(event.to_string())).await?;
//             }
//             peer.close(None).await?;
//             Ok::<_, anyhow::Error>(())
//         };
//         let display = RefCell::new(Display::default());
//         let mut smooth = BookImbalanceIndicator::new(BOOK_FRAME);
//         let (sent, session) = time::timeout(Duration::from_secs(5), async {
//             tokio::join!(exchange, book_session(&endpoint, &display, &mut smooth))
//         })
//         .await?;
//         sent?;
//         assert_eq!(
//             session.unwrap_err().to_string(),
//             "Exchange closed order-book strategy"
//         );
//         assert_eq!(smooth.reading().mean, Some(0.25));
//         Ok(())
//     }
//
//     #[tokio::test]
//     async fn test_book_session_delta_before_snapshot() -> Result<()> {
//         let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
//         let endpoint = format!("ws://{}", listener.local_addr()?);
//         let exchange = async {
//             let mut peer = subscribed_peer(listener, BOOK_TOPIC).await?;
//             let event =
//                 serde_json::json!({"topic":BOOK_TOPIC,"type":"delta","data":{"b":[],"a":[]}});
//             peer.send(Message::text(event.to_string())).await?;
//             Ok::<_, anyhow::Error>(peer)
//         };
//         let display = RefCell::new(Display::default());
//         let mut smooth = BookImbalanceIndicator::new(BOOK_FRAME);
//         let (peer, result) = time::timeout(Duration::from_secs(5), async {
//             tokio::join!(exchange, book_session(&endpoint, &display, &mut smooth))
//         })
//         .await?;
//         drop(peer?);
//         assert!(result.unwrap_err().to_string().contains("before snapshot"));
//         assert_eq!(display.borrow().imbalance, "--");
//         Ok(())
//     }
// }
