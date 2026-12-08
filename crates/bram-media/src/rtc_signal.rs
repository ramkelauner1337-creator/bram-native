use bram_core::CoreError;
use futures_util::StreamExt;
use tokio::sync::oneshot;
use tokio_tungstenite::connect_async;

/// Lightweight pure-Rust LiveKit RTC WebSocket session handle (zero C++ / zero idle CPU).
pub struct LiveKitSignalHandle {
    shutdown_tx: Option<oneshot::Sender<()>>,
}

impl LiveKitSignalHandle {
    /// Connects to the LiveKit RTC signaling endpoint over WSS and keeps the session alive
    /// until `disconnect()` is called or the remote closes.
    pub async fn connect(wss_url: &str, token: &str) -> Result<Self, CoreError> {
        let base = wss_url.trim_end_matches('/');
        let full_url =
            format!("{base}/rtc?access_token={token}&auto_subscribe=1&sdk=rust&version=0.3.0");
        let (ws_stream, _resp) = connect_async(&full_url)
            .await
            .map_err(|e| CoreError::Network(format!("LiveKit WSS connect failed: {e}")))?;

        let (tx, mut rx) = oneshot::channel::<()>();
        tokio::spawn(async move {
            let (_write, mut read) = ws_stream.split();
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    msg = read.next() => {
                        if msg.is_none() {
                            break;
                        }
                    }
                }
            }
        });

        Ok(Self {
            shutdown_tx: Some(tx),
        })
    }

    pub fn disconnect(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for LiveKitSignalHandle {
    fn drop(&mut self) {
        self.disconnect();
    }
}
