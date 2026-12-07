use bram_core::CoreError;
use reqwest::Client;

use crate::SupabaseConfig;

/// Matches Supabase `attachments` bucket policy (50 MB max).
pub const MAX_ATTACHMENT_BYTES: usize = 50 * 1024 * 1024;

pub struct SupabaseStorageClient {
    config: SupabaseConfig,
    http: Client,
}

impl SupabaseStorageClient {
    pub fn new(config: SupabaseConfig) -> Result<Self, CoreError> {
        let http = Client::builder()
            .build()
            .map_err(|e| CoreError::Network(format!("HTTP client init failed: {e}")))?;
        Ok(Self { config, http })
    }

    pub async fn upload_object(
        &self,
        access_token: &str,
        bucket: &str,
        object_path: &str,
        content_type: &str,
        bytes: Vec<u8>,
    ) -> Result<(), CoreError> {
        if bytes.is_empty() || bytes.len() > MAX_ATTACHMENT_BYTES {
            return Err(CoreError::InvalidInput(
                "Attachment size out of allowed bounds (1..=50 MB)",
            ));
        }
        let url = self.config.storage_url(&format!(
            "object/{bucket}/{}",
            object_path.trim_start_matches('/')
        ));
        let resp = self
            .http
            .post(url)
            .header("apikey", &self.config.anon_key)
            .header("Content-Type", content_type)
            .bearer_auth(access_token)
            .body(bytes)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("Storage upload failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "Storage upload returned HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }
}
