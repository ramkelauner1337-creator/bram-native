use bram_core::CoreError;
use bram_core::models::{ChannelKind, ChannelSummary, ChatMessage, ServerSummary};
use reqwest::Client;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::SupabaseConfig;

#[derive(Debug, Clone, Deserialize)]
pub struct LiveKitGrant {
    pub url: String,
    pub token: String,
    #[serde(default)]
    pub can_speak: bool,
}

#[derive(Debug, Clone)]
pub struct FriendEntry {
    pub friendship_id: String,
    pub peer_id: String,
    pub display_name: String,
    pub status: String, // "accepted" | "incoming" | "outgoing"
}

#[derive(Debug, Clone)]
pub struct DmEntry {
    pub dm_id: String,
    pub peer_id: String,
    pub display_name: String,
}

#[derive(Debug, Deserialize)]
struct ServerRow {
    id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct ChannelRow {
    id: String,
    server_id: String,
    name: String,
    #[serde(rename = "type")]
    kind: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MessageRow {
    id: String,
    channel_id: String,
    author_id: Option<String>,
    content: String,
    created_at: Option<String>,
    edited_at: Option<String>,
}

#[derive(Clone)]
pub struct SupabaseRestClient {
    config: SupabaseConfig,
    http: Client,
}

impl SupabaseRestClient {
    pub fn new(config: SupabaseConfig) -> Result<Self, CoreError> {
        let http = Client::builder()
            .build()
            .map_err(|e| CoreError::Network(format!("HTTP client init failed: {e}")))?;
        Ok(Self { config, http })
    }

    pub async fn fetch_servers(&self, access_token: &str) -> Result<Vec<ServerSummary>, CoreError> {
        let url = self
            .config
            .rest_url("servers?select=id,name&order=name.asc");
        let resp = self
            .http
            .get(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_servers failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "fetch_servers returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let rows: Vec<ServerRow> = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_servers JSON failed: {e}")))?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let initials: String = r
                    .name
                    .split_whitespace()
                    .filter_map(|w| w.chars().next())
                    .take(2)
                    .collect::<String>()
                    .to_uppercase();
                ServerSummary {
                    id: r.id,
                    name: r.name,
                    initials: if initials.is_empty() {
                        "SV".into()
                    } else {
                        initials
                    },
                }
            })
            .collect())
    }

    pub async fn create_server(&self, access_token: &str, name: &str) -> Result<String, CoreError> {
        let url = self.config.rest_url("rpc/create_server");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({ "p_name": name.trim(), "p_description": "" }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("create_server failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "create_server returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let id: String = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("create_server JSON failed: {e}")))?;
        Ok(id)
    }

    pub async fn join_server(&self, access_token: &str, code: &str) -> Result<String, CoreError> {
        let url = self.config.rest_url("rpc/join_server");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({ "p_code": code.trim() }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("join_server failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "join_server returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let id: String = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("join_server JSON failed: {e}")))?;
        Ok(id)
    }

    pub async fn update_profile_display_name(
        &self,
        access_token: &str,
        user_id: &str,
        display_name: &str,
    ) -> Result<(), CoreError> {
        let url = self.config.rest_url(&format!("profiles?id=eq.{user_id}"));
        let resp = self
            .http
            .patch(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({ "display_name": display_name.trim() }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("update_profile failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "update_profile returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }

    pub async fn request_livekit_grant(
        &self,
        access_token: &str,
        channel_id: &str,
    ) -> Result<LiveKitGrant, CoreError> {
        let url = self.config.functions_url("livekit-token");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({ "channel_id": channel_id }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("livekit-token failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "livekit-token returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let grant: LiveKitGrant = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("livekit-token JSON failed: {e}")))?;
        if !grant.url.starts_with("wss://") || grant.token.is_empty() {
            return Err(CoreError::Network(
                "Сервер LiveKit не вернул защищённый wss:// адрес или токен".into(),
            ));
        }
        Ok(grant)
    }

    pub async fn fetch_me(&self, access_token: &str) -> Result<(String, String), CoreError> {
        let url = self.config.auth_url("user");
        let resp = self
            .http
            .get(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_me failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(CoreError::Auth(format!(
                "fetch_me returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        let val: Value = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_me JSON failed: {e}")))?;
        let id = val
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let name = val
            .get("user_metadata")
            .and_then(|m| {
                m.get("name")
                    .or_else(|| m.get("preferred_username"))
                    .or_else(|| m.get("full_name"))
            })
            .and_then(|v| v.as_str())
            .or_else(|| val.get("email").and_then(|v| v.as_str()))
            .unwrap_or("User")
            .to_string();
        Ok((id, name))
    }

    async fn fetch_profile_names(
        &self,
        access_token: &str,
        ids: &[String],
    ) -> std::collections::HashMap<String, String> {
        let mut map = std::collections::HashMap::new();
        if ids.is_empty() {
            return map;
        }
        let joined = ids.join(",");
        let url = self.config.rest_url(&format!(
            "profiles?id=in.({joined})&select=id,display_name,username"
        ));
        if let Ok(resp) = self
            .http
            .get(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            && resp.status().is_success()
            && let Ok(rows) = resp.json::<Vec<Value>>().await
        {
            for r in rows {
                if let Some(id) = r.get("id").and_then(|v| v.as_str()) {
                    let name = r
                        .get("display_name")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .or_else(|| r.get("username").and_then(|v| v.as_str()))
                        .unwrap_or(id);
                    map.insert(id.to_string(), name.to_string());
                }
            }
        }
        map
    }

    pub async fn fetch_friends(
        &self,
        access_token: &str,
        me: &str,
    ) -> Result<Vec<FriendEntry>, CoreError> {
        let url = self
            .config
            .rest_url("friendships?select=id,requester_id,addressee_id,status");
        let resp = self
            .http
            .get(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_friends failed: {e}")))?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        #[derive(Deserialize)]
        struct Row {
            id: String,
            requester_id: String,
            addressee_id: String,
            status: String,
        }
        let rows: Vec<Row> = resp.json().await.unwrap_or_default();
        let peer_ids: Vec<String> = rows
            .iter()
            .map(|r| {
                if r.requester_id == me {
                    r.addressee_id.clone()
                } else {
                    r.requester_id.clone()
                }
            })
            .collect();
        let names = self.fetch_profile_names(access_token, &peer_ids).await;
        Ok(rows
            .into_iter()
            .map(|r| {
                let is_requester = r.requester_id == me;
                let peer_id = if is_requester {
                    r.addressee_id
                } else {
                    r.requester_id
                };
                let display_name = names
                    .get(&peer_id)
                    .cloned()
                    .unwrap_or_else(|| peer_id.chars().take(8).collect());
                let status = if r.status == "accepted" {
                    "accepted".into()
                } else if is_requester {
                    "outgoing".into()
                } else {
                    "incoming".into()
                };
                FriendEntry {
                    friendship_id: r.id,
                    peer_id,
                    display_name,
                    status,
                }
            })
            .collect())
    }

    pub async fn fetch_dms(&self, access_token: &str, me: &str) -> Result<Vec<DmEntry>, CoreError> {
        let url = self.config.rest_url(
            "dm_conversations?select=id,user_low,user_high&order=last_message_at.desc&limit=100",
        );
        let resp = self
            .http
            .get(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_dms failed: {e}")))?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        #[derive(Deserialize)]
        struct Row {
            id: String,
            user_low: String,
            user_high: String,
        }
        let rows: Vec<Row> = resp.json().await.unwrap_or_default();
        let peer_ids: Vec<String> = rows
            .iter()
            .map(|r| {
                if r.user_low == me {
                    r.user_high.clone()
                } else {
                    r.user_low.clone()
                }
            })
            .collect();
        let names = self.fetch_profile_names(access_token, &peer_ids).await;
        Ok(rows
            .into_iter()
            .map(|r| {
                let peer_id = if r.user_low == me {
                    r.user_high
                } else {
                    r.user_low
                };
                let display_name = names
                    .get(&peer_id)
                    .cloned()
                    .unwrap_or_else(|| peer_id.chars().take(8).collect());
                DmEntry {
                    dm_id: r.id,
                    peer_id,
                    display_name,
                }
            })
            .collect())
    }

    pub async fn send_friend_request(
        &self,
        access_token: &str,
        username: &str,
    ) -> Result<(), CoreError> {
        let clean = username.trim().trim_start_matches('@');
        let url = self.config.rest_url("rpc/send_friend_request");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({ "p_username": clean }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("send_friend_request failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "send_friend_request returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }

    pub async fn respond_friend_request(
        &self,
        access_token: &str,
        friendship_id: &str,
        accept: bool,
    ) -> Result<(), CoreError> {
        let url = self.config.rest_url("rpc/respond_friend_request");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({ "p_id": friendship_id, "p_accept": accept }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("respond_friend_request failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "respond_friend_request returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }

    pub async fn open_dm(&self, access_token: &str, peer_id: &str) -> Result<String, CoreError> {
        let url = self.config.rest_url("rpc/open_dm");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({ "p_user": peer_id }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("open_dm failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "open_dm returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        let id: String = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("open_dm JSON failed: {e}")))?;
        Ok(id)
    }

    pub async fn fetch_dm_messages(
        &self,
        access_token: &str,
        dm_id: &str,
        limit: usize,
    ) -> Result<Vec<ChatMessage>, CoreError> {
        let url = self.config.rest_url(&format!(
            "messages?dm_id=eq.{dm_id}&select=id,channel_id,author_id,content,created_at,edited_at&order=created_at.asc&limit={limit}"
        ));
        let resp = self
            .http
            .get(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_dm_messages failed: {e}")))?;
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }
        let rows: Vec<Value> = resp.json().await.unwrap_or_default();
        Ok(rows
            .into_iter()
            .map(|r| ChatMessage {
                id: r
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .into(),
                channel_id: dm_id.to_string(),
                author: r
                    .get("author_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("User")
                    .into(),
                content: r
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .into(),
                timestamp: r
                    .get("created_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .into(),
                edited: r.get("edited_at").is_some_and(|v| !v.is_null()),
            })
            .collect())
    }

    pub async fn send_dm_message(
        &self,
        access_token: &str,
        dm_id: &str,
        content: &str,
    ) -> Result<ChatMessage, CoreError> {
        let url = self.config.rest_url("messages");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .header("Prefer", "return=representation")
            .bearer_auth(access_token)
            .json(&json!({ "dm_id": dm_id, "content": content }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("send_dm_message failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "send_dm_message returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        let rows: Vec<Value> = resp.json().await.unwrap_or_default();
        let r = rows.into_iter().next().unwrap_or(Value::Null);
        Ok(ChatMessage {
            id: r
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .into(),
            channel_id: dm_id.to_string(),
            author: r
                .get("author_id")
                .and_then(|v| v.as_str())
                .unwrap_or("Me")
                .into(),
            content: content.to_string(),
            timestamp: r
                .get("created_at")
                .and_then(|v| v.as_str())
                .unwrap_or("сейчас")
                .into(),
            edited: false,
        })
    }

    pub async fn fetch_channels(
        &self,
        access_token: &str,
        server_id: &str,
    ) -> Result<Vec<ChannelSummary>, CoreError> {
        let url = self.config.rest_url(&format!(
            "channels?server_id=eq.{server_id}&select=id,server_id,name,type&order=position.asc"
        ));
        let resp = self
            .http
            .get(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_channels failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "fetch_channels returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let rows: Vec<ChannelRow> = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_channels JSON failed: {e}")))?;
        Ok(rows
            .into_iter()
            .map(|r| ChannelSummary {
                id: r.id,
                server_id: r.server_id,
                name: r.name,
                kind: if r.kind.as_deref() == Some("voice") {
                    ChannelKind::Voice
                } else {
                    ChannelKind::Text
                },
                unread: 0,
            })
            .collect())
    }

    pub async fn fetch_messages(
        &self,
        access_token: &str,
        channel_id: &str,
        limit: usize,
    ) -> Result<Vec<ChatMessage>, CoreError> {
        let url = self.config.rest_url(&format!(
            "messages?channel_id=eq.{channel_id}&select=id,channel_id,author_id,content,created_at,edited_at&order=created_at.asc&limit={limit}"
        ));
        let resp = self
            .http
            .get(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_messages failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "fetch_messages returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let rows: Vec<MessageRow> = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_messages JSON failed: {e}")))?;
        Ok(rows.into_iter().map(row_to_chat_message).collect())
    }

    pub async fn send_message(
        &self,
        access_token: &str,
        channel_id: &str,
        content: &str,
    ) -> Result<ChatMessage, CoreError> {
        if content.trim().is_empty() {
            return Err(CoreError::InvalidInput("Message content cannot be empty"));
        }
        let url = self.config.rest_url("messages");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .header("Prefer", "return=representation")
            .bearer_auth(access_token)
            .json(&json!({
                "channel_id": channel_id,
                "content": content,
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("send_message failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "send_message returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let mut rows: Vec<MessageRow> = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("send_message JSON failed: {e}")))?;
        let row = rows.pop().ok_or_else(|| {
            CoreError::Network("send_message returned empty representation".into())
        })?;
        Ok(row_to_chat_message(row))
    }

    pub async fn rpc<T: DeserializeOwned>(
        &self,
        access_token: &str,
        fn_name: &str,
        params: &Value,
    ) -> Result<T, CoreError> {
        let url = self.config.rest_url(&format!("rpc/{fn_name}"));
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(params)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("RPC {fn_name} failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "RPC {fn_name} returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        resp.json::<T>()
            .await
            .map_err(|e| CoreError::Network(format!("RPC {fn_name} JSON decode failed: {e}")))
    }

    pub async fn invoke_edge_function<T: DeserializeOwned>(
        &self,
        access_token: &str,
        fn_name: &str,
        payload: &Value,
    ) -> Result<T, CoreError> {
        let url = self.config.functions_url(fn_name);
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(payload)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("Edge fn {fn_name} failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "Edge fn {fn_name} returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        resp.json::<T>()
            .await
            .map_err(|e| CoreError::Network(format!("Edge fn {fn_name} JSON decode failed: {e}")))
    }
}

fn row_to_chat_message(r: MessageRow) -> ChatMessage {
    ChatMessage {
        id: r.id,
        channel_id: r.channel_id,
        author: r.author_id.unwrap_or_else(|| "unknown".into()),
        timestamp: r.created_at.unwrap_or_default(),
        content: r.content,
        edited: r.edited_at.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn rest_fetch_servers_channels_and_send_message_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            for _ in 0..3 {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = if req.starts_with("GET /rest/v1/servers") {
                    r#"[{"id":"s1","name":"Bram HQ"}]"#
                } else if req.starts_with("GET /rest/v1/channels") {
                    r#"[{"id":"c1","server_id":"s1","name":"general","type":"text"},{"id":"c2","server_id":"s1","name":"voice","type":"voice"}]"#
                } else {
                    r#"[{"id":"m1","channel_id":"c1","author_id":"u1","content":"hello native","created_at":"2026-12-07T19:58:00Z","edited_at":null}]"#
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                sock.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        let cfg =
            SupabaseConfig::new(format!("http://127.0.0.1:{port}"), "anon-key".into()).unwrap();
        let rest = SupabaseRestClient::new(cfg).unwrap();

        let servers = rest.fetch_servers("tok").await.unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].initials, "BH");

        let channels = rest.fetch_channels("tok", "s1").await.unwrap();
        assert_eq!(channels.len(), 2);
        assert_eq!(channels[0].kind, ChannelKind::Text);
        assert_eq!(channels[1].kind, ChannelKind::Voice);

        let sent = rest
            .send_message("tok", "c1", "hello native")
            .await
            .unwrap();
        assert_eq!(sent.id, "m1");
        assert_eq!(sent.content, "hello native");

        server.await.unwrap();
    }
}
