use bram_core::CoreError;
use bram_storage::SecureStore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::SupabaseConfig;

pub const AUTH_STORAGE_KEY: &str = "sb-rv-auth";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthSession {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
    pub token_type: String,
    pub user_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoTrueTokenResponse {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
    token_type: String,
    user: Option<GoTrueUser>,
}

#[derive(Debug, Deserialize)]
struct GoTrueUser {
    id: String,
}

pub struct SupabaseAuthClient {
    config: SupabaseConfig,
    http: Client,
}

impl SupabaseAuthClient {
    pub fn new(config: SupabaseConfig) -> Result<Self, CoreError> {
        let http = Client::builder()
            .build()
            .map_err(|e| CoreError::Network(format!("HTTP client init failed: {e}")))?;
        Ok(Self { config, http })
    }

    pub async fn sign_in_with_password(
        &self,
        email: &str,
        password: &str,
    ) -> Result<AuthSession, CoreError> {
        let url = format!("{}?grant_type=password", self.config.auth_url("token"));
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .json(&json!({ "email": email, "password": password }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("Auth request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Auth(format!(
                "Sign in rejected with HTTP {}",
                resp.status().as_u16()
            )));
        }

        let body: GoTrueTokenResponse = resp
            .json()
            .await
            .map_err(|e| CoreError::Auth(format!("Invalid auth response: {e}")))?;
        Ok(AuthSession {
            access_token: body.access_token,
            refresh_token: body.refresh_token,
            expires_in: body.expires_in,
            token_type: body.token_type,
            user_id: body.user.map(|u| u.id),
        })
    }

    pub async fn refresh_session(&self, refresh_token: &str) -> Result<AuthSession, CoreError> {
        let url = format!("{}?grant_type=refresh_token", self.config.auth_url("token"));
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .json(&json!({ "refresh_token": refresh_token }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("Refresh request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Auth(format!(
                "Token refresh rejected with HTTP {}",
                resp.status().as_u16()
            )));
        }

        let body: GoTrueTokenResponse = resp
            .json()
            .await
            .map_err(|e| CoreError::Auth(format!("Invalid refresh response: {e}")))?;
        Ok(AuthSession {
            access_token: body.access_token,
            refresh_token: body.refresh_token,
            expires_in: body.expires_in,
            token_type: body.token_type,
            user_id: body.user.map(|u| u.id),
        })
    }

    pub fn persist_session(store: &SecureStore, session: &AuthSession) -> Result<(), CoreError> {
        let json = serde_json::to_string(session)
            .map_err(|_| CoreError::Internal("Failed to serialize session"))?;
        store.write(AUTH_STORAGE_KEY, &json)
    }

    pub fn load_session(store: &SecureStore) -> Result<Option<AuthSession>, CoreError> {
        let Some(raw) = store.read(AUTH_STORAGE_KEY)? else {
            return Ok(None);
        };
        let session = serde_json::from_str(&raw)
            .map_err(|_| CoreError::Auth("Stored auth session JSON is malformed".into()))?;
        Ok(Some(session))
    }

    pub fn clear_session(store: &SecureStore) -> Result<(), CoreError> {
        store.remove(AUTH_STORAGE_KEY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn sign_in_and_dpapi_session_persistence_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 2048];
            let n = sock.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.contains("POST /auth/v1/token?grant_type=password"));
            assert!(req.contains("apikey: test-anon-key"));
            let body = r#"{"access_token":"tok-1","refresh_token":"ref-1","expires_in":3600,"token_type":"bearer","user":{"id":"u-1"}}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
        });

        let cfg = SupabaseConfig::new(format!("http://127.0.0.1:{port}"), "test-anon-key".into())
            .unwrap();
        let client = SupabaseAuthClient::new(cfg).unwrap();
        let session = client
            .sign_in_with_password("user@bram.test", "pw")
            .await
            .expect("sign in");
        server.await.unwrap();

        assert_eq!(session.access_token, "tok-1");
        assert_eq!(session.user_id.as_deref(), Some("u-1"));

        let tmp = std::env::temp_dir()
            .join(format!("bram-sb-auth-test-{port}"))
            .join("session.v1.bin");
        let store = SecureStore::at_path(tmp.clone());
        SupabaseAuthClient::persist_session(&store, &session).unwrap();
        let loaded = SupabaseAuthClient::load_session(&store).unwrap();
        assert_eq!(loaded, Some(session));
        SupabaseAuthClient::clear_session(&store).unwrap();
        assert_eq!(SupabaseAuthClient::load_session(&store).unwrap(), None);
        let _ = fs::remove_dir_all(tmp.parent().unwrap());
    }
}
