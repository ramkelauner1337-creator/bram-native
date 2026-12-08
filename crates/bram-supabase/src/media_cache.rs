use std::path::{Path, PathBuf};

use bram_core::CoreError;
use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::SupabaseConfig;
use crate::storage::MAX_ATTACHMENT_BYTES;

const ALLOWED_IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "avif", "ico", "svg",
];

#[derive(Debug, Deserialize)]
struct SignedUrlResponse {
    #[serde(alias = "signedURL", alias = "signedUrl", alias = "signed_url")]
    signed_url: String,
}

pub struct MediaCache {
    config: SupabaseConfig,
    http: Client,
    cache_dir: PathBuf,
}

impl MediaCache {
    /// Creates a `MediaCache` backed by `%LOCALAPPDATA%\BramNative\cache\media\`.
    pub fn new(config: SupabaseConfig) -> Result<Self, CoreError> {
        let base_dir = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let cache_dir = base_dir.join("BramNative").join("cache").join("media");
        Self::with_cache_dir(config, cache_dir)
    }

    /// Creates a `MediaCache` using an explicit cache directory.
    pub fn with_cache_dir(config: SupabaseConfig, cache_dir: PathBuf) -> Result<Self, CoreError> {
        std::fs::create_dir_all(&cache_dir)
            .map_err(|_| CoreError::Filesystem("Failed to create media cache directory"))?;
        let http = Client::builder()
            .build()
            .map_err(|e| CoreError::Network(format!("HTTP client init failed: {e}")))?;
        Ok(Self {
            config,
            http,
            cache_dir,
        })
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    /// Normalizes a storage object path and rejects traversal attempts.
    pub fn sanitize_storage_path(path: &str) -> Result<String, CoreError> {
        let trimmed = path.trim().replace('\\', "/");
        let trimmed = trimmed.trim_matches('/');
        if trimmed.is_empty() {
            return Err(CoreError::InvalidInput("Storage path cannot be empty"));
        }
        let mut clean_segments = Vec::new();
        for seg in trimmed.split('/') {
            if seg.is_empty() || seg == "." {
                continue;
            }
            if seg == ".." || seg.contains('\0') {
                return Err(CoreError::InvalidInput(
                    "Storage path contains invalid traversal segment",
                ));
            }
            clean_segments.push(seg);
        }
        if clean_segments.is_empty() {
            return Err(CoreError::InvalidInput("Storage path cannot be empty"));
        }
        Ok(clean_segments.join("/"))
    }

    /// Builds a deterministic, filesystem-safe cache filename (`<sha256>.<ext>`).
    pub fn cache_filename(namespace: &str, normalized_path: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(namespace.as_bytes());
        hasher.update(b":");
        hasher.update(normalized_path.as_bytes());
        let digest = hex::encode(hasher.finalize());

        let ext = normalized_path
            .rsplit('/')
            .next()
            .and_then(|name| name.rsplit_once('.'))
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .filter(|ext| ALLOWED_IMAGE_EXTENSIONS.contains(&ext.as_str()))
            .unwrap_or_else(|| "img".to_string());

        format!("{digest}.{ext}")
    }

    /// Computes the deterministic local cache path for a given namespace and storage path.
    pub fn cache_path_for(&self, namespace: &str, path: &str) -> Result<PathBuf, CoreError> {
        let normalized = Self::sanitize_storage_path(path)?;
        let filename = Self::cache_filename(namespace, &normalized);
        Ok(self.cache_dir.join(filename))
    }

    /// Fetches a public object from Supabase Storage, returning the local cached file path.
    pub async fn fetch_public_image(&self, bucket: &str, path: &str) -> Result<PathBuf, CoreError> {
        let clean_bucket = Self::sanitize_storage_path(bucket)?;
        let normalized_path = Self::sanitize_storage_path(path)?;
        let namespace = format!("public:{clean_bucket}");
        let cached_path = self
            .cache_dir
            .join(Self::cache_filename(&namespace, &normalized_path));

        if is_valid_cached_file(&cached_path) {
            return Ok(cached_path);
        }

        let url = self
            .config
            .storage_url(&format!("object/public/{clean_bucket}/{normalized_path}"));
        let resp = self
            .http
            .get(&url)
            .header("apikey", &self.config.anon_key)
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("Public image fetch failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "Public image fetch returned HTTP {}",
                resp.status().as_u16()
            )));
        }

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| CoreError::Network(format!("Failed reading public image body: {e}")))?;
        write_cache_file(&cached_path, &bytes).await?;
        Ok(cached_path)
    }

    /// Authorizes, signs, downloads, and caches an image from the private `attachments` bucket.
    pub async fn fetch_signed_attachment(
        &self,
        access_token: &str,
        path: &str,
    ) -> Result<PathBuf, CoreError> {
        if access_token.trim().is_empty() {
            return Err(CoreError::Auth(
                "Missing access token for attachment".into(),
            ));
        }
        let normalized_path = Self::sanitize_storage_path(path)?;
        let cached_path = self
            .cache_dir
            .join(Self::cache_filename("signed:attachments", &normalized_path));

        if is_valid_cached_file(&cached_path) {
            return Ok(cached_path);
        }

        // Step 1: Authorize attachment download via RPC.
        let rpc_url = self.config.rest_url("rpc/request_attachment_download");
        let rpc_resp = self
            .http
            .post(&rpc_url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({ "p_path": normalized_path }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("Attachment download RPC failed: {e}")))?;

        if !rpc_resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "Attachment download RPC returned HTTP {}",
                rpc_resp.status().as_u16()
            )));
        }

        // Step 2: Request a short-lived signed URL from Supabase Storage.
        let sign_url = self
            .config
            .storage_url(&format!("object/sign/attachments/{normalized_path}"));
        let sign_resp = self
            .http
            .post(&sign_url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(access_token)
            .json(&json!({ "expiresIn": 120 }))
            .send()
            .await
            .map_err(|e| CoreError::Network(format!("Attachment sign request failed: {e}")))?;

        if !sign_resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "Attachment sign request returned HTTP {}",
                sign_resp.status().as_u16()
            )));
        }

        let signed: SignedUrlResponse = sign_resp
            .json()
            .await
            .map_err(|e| CoreError::Network(format!("Invalid signed URL response: {e}")))?;

        let download_url = self.resolve_signed_url(&signed.signed_url)?;

        // Step 3: Download the signed image bytes and persist to disk cache.
        let img_resp =
            self.http.get(&download_url).send().await.map_err(|e| {
                CoreError::Network(format!("Signed attachment download failed: {e}"))
            })?;

        if !img_resp.status().is_success() {
            return Err(CoreError::Network(format!(
                "Signed attachment download returned HTTP {}",
                img_resp.status().as_u16()
            )));
        }

        let bytes = img_resp
            .bytes()
            .await
            .map_err(|e| CoreError::Network(format!("Failed reading attachment body: {e}")))?;
        write_cache_file(&cached_path, &bytes).await?;
        Ok(cached_path)
    }

    fn resolve_signed_url(&self, signed_url: &str) -> Result<String, CoreError> {
        let trimmed = signed_url.trim();
        if trimmed.is_empty() {
            return Err(CoreError::Network(
                "Supabase returned an empty signedURL".into(),
            ));
        }
        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            Ok(trimmed.to_string())
        } else if trimmed.starts_with("/storage/v1/") {
            Ok(format!("{}{}", self.config.url, trimmed))
        } else {
            Ok(self.config.storage_url(trimmed))
        }
    }
}

fn is_valid_cached_file(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

async fn write_cache_file(target: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    if bytes.is_empty() || bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(CoreError::InvalidInput(
            "Downloaded image size out of allowed bounds",
        ));
    }
    let target = target.to_path_buf();
    let data = bytes.to_vec();
    tokio::task::spawn_blocking(move || {
        let tmp_name = format!(
            "{}.{}.tmp",
            target
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("media"),
            rand::random::<u32>()
        );
        let tmp_path = target
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(tmp_name);

        std::fs::write(&tmp_path, &data)
            .map_err(|_| CoreError::Filesystem("Failed to write temporary media cache file"))?;

        if std::fs::rename(&tmp_path, &target).is_err() {
            // On Windows, rename over an existing file can fail if another task raced us.
            if is_valid_cached_file(&target) {
                let _ = std::fs::remove_file(&tmp_path);
                return Ok(());
            }
            let _ = std::fs::remove_file(&tmp_path);
            return Err(CoreError::Filesystem("Failed to finalize media cache file"));
        }

        Ok(())
    })
    .await
    .map_err(|_| CoreError::Internal("Media cache write task panicked"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_storage_path_normalizes_and_rejects_traversal() {
        assert_eq!(
            MediaCache::sanitize_storage_path("/avatars/user-1/pic.PNG").unwrap(),
            "avatars/user-1/pic.PNG"
        );
        assert_eq!(
            MediaCache::sanitize_storage_path("folder\\sub//photo.webp").unwrap(),
            "folder/sub/photo.webp"
        );
        assert!(MediaCache::sanitize_storage_path("").is_err());
        assert!(MediaCache::sanitize_storage_path("///").is_err());
        assert!(MediaCache::sanitize_storage_path("../secret.png").is_err());
        assert!(MediaCache::sanitize_storage_path("a/../../etc/passwd").is_err());
    }

    #[test]
    fn cache_filename_and_path_are_deterministic_and_sanitized() {
        let cfg = SupabaseConfig::new("https://proj.supabase.co".into(), "anon-key".into())
            .expect("valid config");
        let dir = std::env::temp_dir().join(format!("bram-media-test-{}", rand::random::<u32>()));
        let cache = MediaCache::with_cache_dir(cfg, dir.clone()).expect("cache init");

        let p1 = cache
            .cache_path_for("public:avatars", "/u1/Avatar.PNG")
            .unwrap();
        let p2 = cache
            .cache_path_for("public:avatars", "u1\\Avatar.PNG")
            .unwrap();
        assert_eq!(p1, p2);
        assert_eq!(p1.parent(), Some(dir.as_path()));
        assert_eq!(p1.extension().and_then(|e| e.to_str()), Some("png"));

        // Different namespaces produce different cache files for the same path.
        let p3 = cache
            .cache_path_for("signed:attachments", "u1/Avatar.PNG")
            .unwrap();
        assert_ne!(p1, p3);

        // Unknown/unsafe extensions fall back to `.img`.
        let p4 = cache
            .cache_path_for("public:avatars", "u1/file.exe")
            .unwrap();
        assert_eq!(p4.extension().and_then(|e| e.to_str()), Some("img"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
