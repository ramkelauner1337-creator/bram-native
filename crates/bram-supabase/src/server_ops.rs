use bram_core::CoreError;
use reqwest::Client;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::SupabaseConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerMemberEntry {
    pub user_id: String,
    pub display_name: String,
    pub role: String,
    pub online: bool,
}

#[derive(Debug, Deserialize)]
struct ProfileRow {
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ServerMemberRow {
    user_id: String,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    nickname: Option<String>,
    #[serde(default)]
    profile: Option<ProfileRow>,
}

#[derive(Clone)]
pub struct ServerOps {
    config: SupabaseConfig,
    http: Client,
}

impl ServerOps {
    pub fn new(config: SupabaseConfig) -> Result<Self, CoreError> {
        let http = Client::builder()
            .build()
            .map_err(|e| CoreError::Network(format!("HTTP client init failed: {e}")))?;
        Ok(Self { config, http })
    }

    pub async fn fetch_members(
        &self,
        access_token: &str,
        server_id: &str,
    ) -> Result<Vec<ServerMemberEntry>, CoreError> {
        let url = self.config.rest_url(&format!(
            "server_members?select=*,profile:profiles(*)&server_id=eq.{server_id}&limit=500"
        ));
        let resp = self
            .http
            .get(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_members failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "fetch_members returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let rows: Vec<ServerMemberRow> = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("fetch_members JSON failed: {e}")))?;

        let mut entries: Vec<ServerMemberEntry> = rows
            .into_iter()
            .map(|r| {
                let role = r
                    .role
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("member")
                    .to_string();

                let profile = r.profile.as_ref();
                let display_name = r
                    .nickname
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        profile
                            .and_then(|p| p.display_name.as_deref())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                    })
                    .or_else(|| {
                        profile
                            .and_then(|p| p.username.as_deref())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                    })
                    .unwrap_or("…")
                    .to_string();

                let online = matches!(
                    profile.and_then(|p| p.status.as_deref()),
                    Some("online" | "idle" | "dnd")
                );

                ServerMemberEntry {
                    user_id: r.user_id,
                    display_name,
                    role,
                    online,
                }
            })
            .collect();

        entries.sort_by(|a, b| {
            role_rank(&b.role).cmp(&role_rank(&a.role)).then_with(|| {
                a.display_name
                    .to_lowercase()
                    .cmp(&b.display_name.to_lowercase())
            })
        });

        Ok(entries)
    }

    pub async fn create_channel(
        &self,
        access_token: &str,
        server_id: &str,
        name: &str,
        kind: &str,
    ) -> Result<String, CoreError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("Channel name cannot be empty"));
        }
        let channel_type = if kind.trim().eq_ignore_ascii_case("voice") {
            "voice"
        } else {
            "text"
        };

        let url = self.config.rest_url("channels?select=id");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .header("Prefer", "return=representation")
            .bearer_auth(access_token)
            .json(&json!({
                "server_id": server_id,
                "name": trimmed,
                "type": channel_type,
                "is_private": false,
                "min_role": "member",
                "position": 0,
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("create_channel failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "create_channel returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let body: Value = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("create_channel JSON failed: {e}")))?;

        let id = body
            .as_array()
            .and_then(|arr| arr.first())
            .and_then(|row| row.get("id"))
            .or_else(|| body.get("id"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| {
                CoreError::Network("create_channel returned empty representation".into())
            })?;

        Ok(id)
    }

    pub async fn delete_channel(
        &self,
        access_token: &str,
        channel_id: &str,
    ) -> Result<(), CoreError> {
        let url = self
            .config
            .rest_url(&format!("channels?id=eq.{channel_id}"));
        let resp = self
            .http
            .delete(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("delete_channel failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "delete_channel returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }

    pub async fn create_invite(
        &self,
        access_token: &str,
        server_id: &str,
    ) -> Result<String, CoreError> {
        let url = self.config.rest_url("rpc/create_invite");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({
                "p_server": server_id,
                "p_max_uses": Value::Null,
                "p_expires_hours": 168,
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("create_invite failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "create_invite returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let code: String = resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("create_invite JSON failed: {e}")))?;

        Ok(format!("bram://invite/{}", code.trim()))
    }

    pub async fn leave_server(&self, access_token: &str, server_id: &str) -> Result<(), CoreError> {
        self.post_rpc_void(
            access_token,
            "leave_server",
            &json!({ "p_server": server_id }),
        )
        .await
    }

    pub async fn delete_server(
        &self,
        access_token: &str,
        server_id: &str,
    ) -> Result<(), CoreError> {
        self.post_rpc_void(
            access_token,
            "delete_server",
            &json!({ "p_server": server_id }),
        )
        .await
    }

    pub async fn kick_member(
        &self,
        access_token: &str,
        server_id: &str,
        user_id: &str,
    ) -> Result<(), CoreError> {
        self.post_rpc_void(
            access_token,
            "kick_member",
            &json!({ "p_server": server_id, "p_user": user_id }),
        )
        .await
    }

    pub async fn ban_member(
        &self,
        access_token: &str,
        server_id: &str,
        user_id: &str,
        reason: &str,
    ) -> Result<(), CoreError> {
        self.post_rpc_void(
            access_token,
            "ban_member",
            &json!({
                "p_server": server_id,
                "p_user": user_id,
                "p_reason": reason.trim(),
            }),
        )
        .await
    }

    async fn post_rpc_void(
        &self,
        access_token: &str,
        fn_name: &str,
        payload: &Value,
    ) -> Result<(), CoreError> {
        let url = self.config.rest_url(&format!("rpc/{fn_name}"));
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(payload)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("{fn_name} failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "{fn_name} returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }
}

fn role_rank(role: &str) -> u8 {
    match role {
        "owner" => 3,
        "admin" => 2,
        "moderator" => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_mock_server(responses: Vec<(u16, String)>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf).await;
                let reason = match status {
                    200 => "OK",
                    201 => "Created",
                    204 => "No Content",
                    _ => "Error",
                };
                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            }
        });
        port
    }

    #[tokio::test]
    async fn fetch_members_sorts_by_role_then_name() {
        let payload = json!([
            { "user_id": "u1", "role": "member", "nickname": null, "profile": { "display_name": "Zed", "status": "online" } },
            { "user_id": "u2", "role": "owner", "nickname": "Boss", "profile": { "display_name": "Alice", "status": "dnd" } },
            { "user_id": "u3", "role": "admin", "nickname": null, "profile": { "display_name": "Bob", "status": "invisible" } },
            { "user_id": "u4", "role": "moderator", "nickname": null, "profile": { "display_name": "Charlie", "status": "idle" } },
            { "user_id": "u5", "role": "member", "nickname": null, "profile": { "display_name": "anna", "status": "online" } }
        ])
        .to_string();

        let port = spawn_mock_server(vec![(200, payload)]).await;
        let cfg = SupabaseConfig::new(format!("http://127.0.0.1:{port}"), "anon".into()).unwrap();
        let ops = ServerOps::new(cfg).unwrap();

        let members = ops.fetch_members("tok", "srv-1").await.unwrap();
        let ordered: Vec<(&str, &str, bool)> = members
            .iter()
            .map(|m| (m.role.as_str(), m.display_name.as_str(), m.online))
            .collect();
        assert_eq!(
            ordered,
            vec![
                ("owner", "Boss", true),
                ("admin", "Bob", false),
                ("moderator", "Charlie", true),
                ("member", "anna", true),
                ("member", "Zed", true),
            ]
        );
    }

    #[tokio::test]
    async fn channel_invite_and_moderation_roundtrip() {
        let port = spawn_mock_server(vec![
            (201, r#"[{"id":"ch-42"}]"#.into()),
            (204, String::new()),
            (200, r#""ABC1234567""#.into()),
            (204, String::new()),
            (204, String::new()),
            (204, String::new()),
            (204, String::new()),
        ])
        .await;
        let cfg = SupabaseConfig::new(format!("http://127.0.0.1:{port}"), "anon".into()).unwrap();
        let ops = ServerOps::new(cfg).unwrap();

        let ch_id = ops
            .create_channel("tok", "srv-1", "dev-chat", "text")
            .await
            .unwrap();
        assert_eq!(ch_id, "ch-42");

        ops.delete_channel("tok", "ch-42").await.unwrap();

        let invite = ops.create_invite("tok", "srv-1").await.unwrap();
        assert_eq!(invite, "bram://invite/ABC1234567");

        ops.leave_server("tok", "srv-1").await.unwrap();
        ops.delete_server("tok", "srv-1").await.unwrap();
        ops.kick_member("tok", "srv-1", "u-9").await.unwrap();
        ops.ban_member("tok", "srv-1", "u-9", "spam").await.unwrap();
    }
}
