use serde::{Deserialize, Serialize};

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
