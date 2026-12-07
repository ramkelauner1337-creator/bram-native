use bram_core::CoreError;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use tokio_tungstenite::{connect_async, tungstenite::Message as WsMessage};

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

/// Connects to a Supabase Phoenix Realtime WebSocket, sends `phx_join`, and receives the next
/// server message (e.g. `phx_reply` or `postgres_changes`).
pub async fn join_realtime_once(
    ws_url: &str,
    topic: &str,
    access_token: &str,
) -> Result<PhoenixMessage, CoreError> {
    let (mut ws, _) = connect_async(ws_url)
        .await
        .map_err(|e| CoreError::Network(format!("Realtime WebSocket connect failed: {e}")))?;

    let join = PhoenixMessage::phx_join(topic, "1", access_token);
    let join_text = serde_json::to_string(&join)
        .map_err(|_| CoreError::Internal("Failed to serialize phx_join"))?;
    ws.send(WsMessage::Text(join_text.into()))
        .await
        .map_err(|e| CoreError::Network(format!("Realtime phx_join send failed: {e}")))?;

    while let Some(frame) = ws.next().await {
        let msg = frame
            .map_err(|e| CoreError::Network(format!("Realtime WebSocket read failed: {e}")))?;
        if let WsMessage::Text(txt) = msg {
            let parsed: PhoenixMessage = serde_json::from_str(&txt)
                .map_err(|e| CoreError::Network(format!("Invalid Phoenix frame: {e}")))?;
            let _ = ws.close(None).await;
            return Ok(parsed);
        }
    }
    Err(CoreError::Network(
        "Realtime WebSocket closed before reply".into(),
    ))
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
    use tokio::net::TcpListener;
    use tokio_tungstenite::accept_async;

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

    #[tokio::test]
    async fn realtime_ws_phx_join_handshake_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let srv = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut ws = accept_async(stream).await.unwrap();
            if let Some(Ok(WsMessage::Text(txt))) = ws.next().await {
                let req: PhoenixMessage = serde_json::from_str(&txt).unwrap();
                assert_eq!(req.event, "phx_join");
                assert_eq!(req.topic, "realtime:public:messages");
                let reply = PhoenixMessage {
                    topic: req.topic,
                    event: "phx_reply".into(),
                    payload: json!({ "status": "ok" }),
                    msg_ref: req.msg_ref,
                };
                ws.send(WsMessage::Text(
                    serde_json::to_string(&reply).unwrap().into(),
                ))
                .await
                .unwrap();
            }
        });

        let url = format!("ws://127.0.0.1:{port}/realtime/v1/websocket");
        let reply = join_realtime_once(&url, "realtime:public:messages", "tok-1")
            .await
            .expect("join");
        assert_eq!(reply.event, "phx_reply");
        assert_eq!(reply.payload["status"], "ok");
        srv.await.unwrap();
    }
}
