use livekit::{Room, RoomEvent, RoomOptions};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::UnboundedReceiver;

/// Matches the JSON response returned by Supabase Edge Function `livekit-token`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LiveKitTokenResponse {
    pub url: String,
    pub token: String,
    pub room: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiveKitRoomState {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
}

/// Connects to a LiveKit SFU room using the official native Rust SDK (`livekit 0.13.0`).
pub async fn connect_room(
    url: &str,
    token: &str,
) -> Result<(Room, UnboundedReceiver<RoomEvent>), livekit::RoomError> {
    Room::connect(url, token, RoomOptions::default()).await
}
