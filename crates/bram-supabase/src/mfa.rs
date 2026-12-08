use bram_core::CoreError;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{AuthSession, SupabaseConfig};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MfaEnrollResult {
    pub factor_id: String,
    pub secret: String,
    pub uri: String,
}

#[derive(Debug, Deserialize)]
struct GoTrueEnrollResponse {
    id: String,
    totp: GoTrueTotpData,
}

#[derive(Debug, Deserialize)]
struct GoTrueTotpData {
    secret: String,
    uri: String,
}

#[derive(Debug, Deserialize)]
struct GoTrueChallengeResponse {
    id: String,
}

#[derive(Debug, Deserialize)]
struct GoTrueVerifyResponse {
    access_token: String,
    refresh_token: String,
    #[serde(default = "default_expires_in")]
    expires_in: u64,
    #[serde(default = "default_token_type")]
    token_type: String,
    user: Option<GoTrueVerifyUser>,
}

#[derive(Debug, Deserialize)]
struct GoTrueVerifyUser {
    id: String,
}

fn default_expires_in() -> u64 {
    3600
}

fn default_token_type() -> String {
    "bearer".to_string()
}

pub struct MfaClient {
    config: SupabaseConfig,
    http: Client,
}

impl MfaClient {
    pub fn new(config: SupabaseConfig) -> Result<Self, CoreError> {
        let http = Client::builder()
            .build()
            .map_err(|e| CoreError::Network(format!("MFA HTTP client init failed: {e}")))?;
        Ok(Self { config, http })
    }

    /// Starts TOTP 2FA enrollment (`POST /auth/v1/factors`).
    pub async fn enroll_totp(&self, access_token: &str) -> Result<MfaEnrollResult, CoreError> {
        let url = self.config.auth_url("factors");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({
                "factor_type": "totp",
                "friendly_name": "Bram Native"
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("MFA enroll request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Auth(format!(
                "MFA enroll rejected with HTTP {}",
                resp.status().as_u16()
            )));
        }

        let body: GoTrueEnrollResponse = resp
            .json()
            .await
            .map_err(|e| CoreError::Auth(format!("Invalid MFA enroll response: {e}")))?;

        Ok(MfaEnrollResult {
            factor_id: body.id,
            secret: body.totp.secret,
            uri: body.totp.uri,
        })
    }

    /// Challenges and verifies a 6-digit TOTP code (`POST /auth/v1/factors/{id}/challenge` then `/verify`),
    /// returning the upgraded `aal2` [`AuthSession`].
    pub async fn verify_totp(
        &self,
        access_token: &str,
        factor_id: &str,
        code: &str,
    ) -> Result<AuthSession, CoreError> {
        let cleaned_code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        if cleaned_code.len() != 6 || !cleaned_code.chars().all(|c| c.is_ascii_digit()) {
            return Err(CoreError::InvalidInput("TOTP code must be 6 digits"));
        }

        let challenge_url = self
            .config
            .auth_url(&format!("factors/{factor_id}/challenge"));
        let challenge_resp = self
            .http
            .post(challenge_url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({}))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("MFA challenge request failed: {e}")))?;

        if !challenge_resp.status().is_success() {
            return Err(CoreError::Auth(format!(
                "MFA challenge rejected with HTTP {}",
                challenge_resp.status().as_u16()
            )));
        }

        let challenge: GoTrueChallengeResponse = challenge_resp
            .json()
            .await
            .map_err(|e| CoreError::Auth(format!("Invalid MFA challenge response: {e}")))?;

        let verify_url = self.config.auth_url(&format!("factors/{factor_id}/verify"));
        let verify_resp = self
            .http
            .post(verify_url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({
                "challenge_id": challenge.id,
                "code": cleaned_code
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("MFA verify request failed: {e}")))?;

        if !verify_resp.status().is_success() {
            return Err(CoreError::Auth(format!(
                "MFA verify rejected with HTTP {}",
                verify_resp.status().as_u16()
            )));
        }

        let body: GoTrueVerifyResponse = verify_resp
            .json()
            .await
            .map_err(|e| CoreError::Auth(format!("Invalid MFA verify response: {e}")))?;

        Ok(AuthSession {
            access_token: body.access_token,
            refresh_token: body.refresh_token,
            expires_in: body.expires_in,
            token_type: body.token_type,
            user_id: body.user.map(|u| u.id),
        })
    }

    /// Removes a TOTP factor (`DELETE /auth/v1/factors/{id}`).
    pub async fn unenroll_totp(
        &self,
        access_token: &str,
        factor_id: &str,
    ) -> Result<(), CoreError> {
        let url = self.config.auth_url(&format!("factors/{factor_id}"));
        let resp = self
            .http
            .delete(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("MFA unenroll request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Auth(format!(
                "MFA unenroll rejected with HTTP {}",
                resp.status().as_u16()
            )));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn enroll_verify_and_unenroll_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            // 1. POST /auth/v1/factors
            {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.contains("POST /auth/v1/factors "));
                let body = r#"{"id":"fac-1","totp":{"secret":"JBSWY3DPEHPK3PXP","uri":"otpauth://totp/Bram"}}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                sock.write_all(resp.as_bytes()).await.unwrap();
            }
            // 2. POST /auth/v1/factors/fac-1/challenge
            {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.contains("POST /auth/v1/factors/fac-1/challenge "));
                let body = r#"{"id":"chal-1"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                sock.write_all(resp.as_bytes()).await.unwrap();
            }
            // 3. POST /auth/v1/factors/fac-1/verify
            {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.contains("POST /auth/v1/factors/fac-1/verify "));
                let body = r#"{"access_token":"aal2-tok","refresh_token":"ref-2","expires_in":3600,"token_type":"bearer","user":{"id":"u-1"}}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                sock.write_all(resp.as_bytes()).await.unwrap();
            }
            // 4. DELETE /auth/v1/factors/fac-1
            {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.contains("DELETE /auth/v1/factors/fac-1 "));
                let body = r#"{"id":"fac-1"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                sock.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        let cfg = SupabaseConfig::new(format!("http://127.0.0.1:{port}"), "test-anon-key".into())
            .unwrap();
        let client = MfaClient::new(cfg).unwrap();

        let enrolled = client.enroll_totp("tok-1").await.unwrap();
        assert_eq!(enrolled.factor_id, "fac-1");
        assert_eq!(enrolled.secret, "JBSWY3DPEHPK3PXP");

        let session = client
            .verify_totp("tok-1", "fac-1", "123 456")
            .await
            .unwrap();
        assert_eq!(session.access_token, "aal2-tok");
        assert_eq!(session.user_id.as_deref(), Some("u-1"));

        client.unenroll_totp("aal2-tok", "fac-1").await.unwrap();
        server.await.unwrap();
    }
}
