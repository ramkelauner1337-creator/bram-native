use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PhoenixMessage {
    pub topic: String,
    pub event: String,
    pub payload: Value,
    #[serde(rename = "ref")]
    pub msg_ref: Option<String>,
}

impl PhoenixMessage {
    pub fn phx_join(topic: &str, msg_ref: &str, access_token: &str) -> Self {
        Self {
            topic: topic.to_string(),
            event: "phx_join".to_string(),
            payload: json!({
                "config": { "broadcast": { "self": false }, "presence": { "key": "" } },
                "access_token": access_token,
            }),
            msg_ref: Some(msg_ref.to_string()),
        }
    }

    pub fn heartbeat(msg_ref: &str) -> Self {
        Self {
            topic: "phoenix".to_string(),
            event: "heartbeat".to_string(),
            payload: json!({}),
            msg_ref: Some(msg_ref.to_string()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReconnectBackoff {
    attempt: u32,
    base_ms: u64,
    max_ms: u64,
}

impl Default for ReconnectBackoff {
    fn default() -> Self {
        Self {
            attempt: 0,
            base_ms: 500,
            max_ms: 30_000,
        }
    }
}

impl ReconnectBackoff {
    pub fn next_delay(&mut self) -> Duration {
        let shift = self.attempt.min(10);
        let delay = self.base_ms.saturating_mul(1u64 << shift).min(self.max_ms);
        self.attempt = self.attempt.saturating_add(1);
        Duration::from_millis(delay)
    }

    pub fn reset(&mut self) {
        self.attempt = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phoenix_messages_and_backoff_cap() {
        let hb = PhoenixMessage::heartbeat("1");
        assert_eq!(hb.topic, "phoenix");
        assert_eq!(hb.event, "heartbeat");

        let mut bo = ReconnectBackoff::default();
        assert_eq!(bo.next_delay(), Duration::from_millis(500));
        assert_eq!(bo.next_delay(), Duration::from_millis(1000));
        for _ in 0..20 {
            assert!(bo.next_delay() <= Duration::from_millis(30_000));
        }
        bo.reset();
        assert_eq!(bo.next_delay(), Duration::from_millis(500));
    }
}
