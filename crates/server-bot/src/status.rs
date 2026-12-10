use aggregation::outcome::ClosedOscilatorSample;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Snapshot {
    offline: bool,
    updated: Option<u64>,
    live: Option<f64>,
    bar_end: Option<u64>,
    mean: Option<f64>,
    rsi: Option<f64>,
}

impl Snapshot {
    pub(crate) fn update(
        &mut self,
        second: u64,
        live: Option<f64>,
        bar: Option<&ClosedOscilatorSample>,
    ) {
        self.offline = false;
        self.updated = Some(second);
        self.live = live;
        if let Some(bar) = bar {
            self.bar_end = Some(bar.end_second);
            self.mean = bar.mean;
            self.rsi = bar.rsi.map(|r| r.value());
        }
    }

    pub(crate) fn disconnect(&mut self) {
        self.offline = true;
        self.live = None;
    }

    pub(crate) fn publish(&self, dir: &Path) -> io::Result<()> {
        let pending = dir.join("status.tmp");
        fs::write(&pending, serde_json::to_vec(self)?)?;
        fs::rename(pending, dir.join("status.json"))
    }

    fn render(&self, now: u64) -> String {
        let state = match self.updated {
            _ if self.offline => "offline",
            None => "waiting for first market update",
            Some(t) if now.saturating_sub(t) > 10 => "stale",
            _ => "online",
        };
        let utc = |time: Option<u64>| {
            time.map_or_else(
                || "--".into(),
                |t| format!("{:02}:{:02}:{:02} UTC", t / 3600 % 24, t / 60 % 60, t % 60),
            )
        };
        let ratio = |v: Option<f64>| v.map_or_else(|| "unavailable".into(), |v| format!("{v:+.4}"));
        let rsi = self.rsi.map_or_else(
            || {
                if self.bar_end.is_some() && self.mean.is_none() {
                    "unavailable".into()
                } else {
                    "warming up".into()
                }
            },
            |v| format!("{v:.2}"),
        );
        format!(
            "BTCUSDT · Binance Futures    Feed {state}\n\nLive imbalance          {}    last update {}\nLast closed 5m mean     {}    bar closed {}\nRSI (25)                {rsi}",
            ratio(self.live),
            utc(self.updated),
            ratio(self.mean),
            utc(self.bar_end)
        )
    }
}

pub(crate) fn read_view(path: &Path) -> anyhow::Result<String> {
    let bytes = match fs::read(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Ok("Waiting for first market update".into());
        }
        other => other?,
    };
    let snapshot: Snapshot = serde_json::from_slice(&bytes)?;
    Ok(snapshot.render(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use calculus::{oscillators::rsi::Rsi, types::TimeFrame};

    #[test]
    fn test_render_update_stall_disconnect_reconnect() {
        let mut s = Snapshot::default();
        assert!(s.render(0).contains("waiting for first market update"));
        let bar = ClosedOscilatorSample {
            frame: TimeFrame::M5,
            end_second: 300,
            mean: Some(-0.2),
            rsi: Rsi::new(54.25),
        };
        s.update(305, Some(0.1), Some(&bar));
        let text = s.render(315);
        for expected in [
            "Feed online",
            "+0.1000",
            "-0.2000",
            "54.25",
            "00:05:00 UTC",
            "00:05:05 UTC",
        ] {
            assert!(text.contains(expected));
        }
        assert!(s.render(316).contains("Feed stale"));
        s.disconnect();
        assert!(s.render(316).contains("Feed offline"));
        s.update(320, None, None);
        let text = s.render(320);
        assert!(
            text.contains("Feed online") && text.contains("unavailable") && text.contains("54.25")
        );
    }

    #[test]
    fn test_publish_missing_then_replaced_then_corrupt_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("status.json");
        assert!(read_view(&path).unwrap().contains("Waiting"));
        let mut s = Snapshot::default();
        s.publish(dir.path()).unwrap();
        assert!(read_view(&path).unwrap().contains("warming up"));
        s.disconnect();
        s.publish(dir.path()).unwrap();
        assert!(read_view(&path).unwrap().contains("offline"));
        fs::write(&path, "invalid").unwrap();
        assert!(read_view(&path).is_err());
    }
}
