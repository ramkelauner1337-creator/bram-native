use std::path::Path;

use bram_core::CoreError;
use rand::RngCore;
use reqwest::Client;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::SupabaseConfig;
use crate::storage::MAX_ATTACHMENT_BYTES;

#[derive(Debug, Deserialize)]
struct ReserveAttachmentRow {
    path: String,
    #[serde(default)]
    max_bytes: Option<u64>,
}

#[derive(Clone)]
pub struct ChatOps {
    config: SupabaseConfig,
    http: Client,
}

impl ChatOps {
    pub fn new(config: SupabaseConfig) -> Result<Self, CoreError> {
        let http = Client::builder()
            .build()
            .map_err(|e| CoreError::Network(format!("HTTP client init failed: {e}")))?;
        Ok(Self { config, http })
    }

    pub async fn edit_message(
        &self,
        access_token: &str,
        message_id: &str,
        content: &str,
    ) -> Result<(), CoreError> {
        if message_id.trim().is_empty() {
            return Err(CoreError::InvalidInput("Message ID cannot be empty"));
        }
        if content.trim_end().chars().count() > 4000 {
            return Err(CoreError::InvalidInput(
                "Message content exceeds 4000 characters",
            ));
        }

        let url = self.config.rest_url("rpc/edit_message");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({
                "p_message": message_id,
                "p_content": content,
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("edit_message failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "edit_message returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }

    pub async fn delete_message(
        &self,
        access_token: &str,
        message_id: &str,
    ) -> Result<(), CoreError> {
        if message_id.trim().is_empty() {
            return Err(CoreError::InvalidInput("Message ID cannot be empty"));
        }

        let url = self.config.rest_url("rpc/delete_message");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({
                "p_message": message_id,
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("delete_message failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "delete_message returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }

    pub async fn add_reaction(
        &self,
        access_token: &str,
        message_id: &str,
        user_id: &str,
        emoji: &str,
    ) -> Result<(), CoreError> {
        if message_id.trim().is_empty() || user_id.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "Message ID and user ID cannot be empty",
            ));
        }
        let emoji_len = emoji.chars().count();
        if emoji_len == 0 || emoji_len > 32 {
            return Err(CoreError::InvalidInput(
                "Emoji must be between 1 and 32 characters",
            ));
        }

        let url = self.config.rest_url("message_reactions");
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({
                "message_id": message_id,
                "user_id": user_id,
                "emoji": emoji,
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("add_reaction failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "add_reaction returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }

    pub async fn remove_reaction(
        &self,
        access_token: &str,
        message_id: &str,
        user_id: &str,
        emoji: &str,
    ) -> Result<(), CoreError> {
        if message_id.trim().is_empty() || user_id.trim().is_empty() || emoji.is_empty() {
            return Err(CoreError::InvalidInput(
                "Message ID, user ID, and emoji cannot be empty",
            ));
        }

        let encoded_emoji = percent_encode_query_value(emoji);
        let url = self.config.rest_url(&format!(
            "message_reactions?message_id=eq.{message_id}&user_id=eq.{user_id}&emoji=eq.{encoded_emoji}"
        ));
        let resp = self
            .http
            .delete(url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("remove_reaction failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "remove_reaction returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }

    pub async fn upload_and_send_attachment(
        &self,
        access_token: &str,
        scope_kind: &str,
        scope_id: &str,
        author_id: &str,
        file_path: &Path,
        caption: &str,
    ) -> Result<(), CoreError> {
        if scope_kind != "channel" && scope_kind != "dm" {
            return Err(CoreError::InvalidInput(
                "scope_kind must be \"channel\" or \"dm\"",
            ));
        }
        if scope_id.trim().is_empty() || author_id.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "scope_id and author_id cannot be empty",
            ));
        }

        let raw_name = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.trim().is_empty())
            .ok_or(CoreError::InvalidInput("Attachment filename is invalid"))?;
        let safe_name: String = raw_name.chars().take(200).collect();
        let mime = detect_mime_type(file_path);

        let path_buf = file_path.to_path_buf();
        let bytes = tokio::task::spawn_blocking(move || std::fs::read(&path_buf))
            .await
            .map_err(|_| CoreError::Filesystem("Failed to join attachment file read task"))?
            .map_err(|_| CoreError::Filesystem("Failed to read attachment file"))?;

        let file_size = bytes.len();
        if file_size == 0 || file_size > MAX_ATTACHMENT_BYTES {
            return Err(CoreError::InvalidInput(
                "Attachment size out of allowed bounds (1..=50 MB)",
            ));
        }

        // 1. Reserve attachment path and verify quota
        let reserve_url = self.config.rest_url("rpc/reserve_attachment");
        let reserve_resp = self
            .http
            .post(reserve_url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({
                "p_scope_kind": scope_kind,
                "p_scope_id": scope_id,
                "p_name": safe_name,
                "p_size": file_size as i64,
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("reserve_attachment failed: {e}")))?;

        if !reserve_resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "reserve_attachment returned HTTP {}",
                reserve_resp.status().as_u16()
            )));
        }

        let reserve_val: Value = reserve_resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("reserve_attachment JSON failed: {e}")))?;
        let reserved: ReserveAttachmentRow = if reserve_val.is_array() {
            let mut rows: Vec<ReserveAttachmentRow> =
                serde_json::from_value(reserve_val).map_err(|e| {
                    CoreError::Network(format!("reserve_attachment decode failed: {e}"))
                })?;
            rows.pop().ok_or_else(|| {
                CoreError::Network("reserve_attachment returned empty array".into())
            })?
        } else {
            serde_json::from_value(reserve_val)
                .map_err(|e| CoreError::Network(format!("reserve_attachment decode failed: {e}")))?
        };

        if let Some(max_bytes) = reserved.max_bytes
            && (file_size as u64) > max_bytes
        {
            return Err(CoreError::InvalidInput(
                "Attachment exceeds reserved max_bytes limit",
            ));
        }

        // 2. Upload raw binary bytes (NOT multipart/form-data) to Storage bucket `attachments`
        let upload_url = self.config.storage_url(&format!(
            "object/attachments/{}",
            reserved.path.trim_start_matches('/')
        ));
        let upload_resp = self
            .http
            .post(upload_url)
            .header("apikey", &self.config.anon_key)
            .header("Content-Type", mime)
            .header("x-upsert", "false")
            .bearer_auth(access_token)
            .body(bytes)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("attachment upload failed: {e}")))?;

        if !upload_resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "attachment upload returned HTTP {}",
                upload_resp.status().as_u16()
            )));
        }

        // 3. Insert message referencing the uploaded attachment
        let message_id = generate_uuid_v4();
        let (channel_id, dm_id) = if scope_kind == "channel" {
            (Some(scope_id), None)
        } else {
            (None, Some(scope_id))
        };

        let msg_url = self.config.rest_url("messages?select=*");
        let msg_resp = self
            .http
            .post(msg_url)
            .header("apikey", &self.config.anon_key)
            .header("Prefer", "return=representation")
            .bearer_auth(access_token)
            .json(&json!({
                "id": message_id,
                "channel_id": channel_id,
                "dm_id": dm_id,
                "author_id": author_id,
                "kind": "default",
                "content": caption,
                "reply_to_id": Value::Null,
                "attachments": [
                    {
                        "path": reserved.path,
                        "name": safe_name,
                        "size": file_size,
                        "mime": mime,
                        "width": Value::Null,
                        "height": Value::Null,
                        "kind": "file",
                        "folder": Value::Null,
                    }
                ],
            }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("send attachment message failed: {e}")))?;

        if !msg_resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "send attachment message returned HTTP {}",
                msg_resp.status().as_u16()
            )));
        }

        Ok(())
    }
}

fn percent_encode_query_value(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn detect_mime_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("mp4") => "video/mp4",
        Some("webm") => "audio/webm",
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("pdf") => "application/pdf",
        Some("txt" | "log" | "md") => "text/plain",
        Some("json") => "application/json",
        Some("zip") => "application/zip",
        _ => "application/octet-stream",
    }
}

fn generate_uuid_v4() -> String {
    let mut b = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0],
        b[1],
        b[2],
        b[3],
        b[4],
        b[5],
        b[6],
        b[7],
        b[8],
        b[9],
        b[10],
        b[11],
        b[12],
        b[13],
        b[14],
        b[15]
    )
}
