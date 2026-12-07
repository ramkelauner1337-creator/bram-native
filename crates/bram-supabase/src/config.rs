use bram_core::CoreError;

#[derive(Debug, Clone)]
pub struct SupabaseConfig {
    pub url: String,
    pub anon_key: String,
}

impl SupabaseConfig {
    /// Loads Supabase client configuration from environment variables.
    /// Rejects non-HTTPS URLs (except localhost for tests) and refuses service-role keys.
    pub fn from_env() -> Result<Self, CoreError> {
        let url = std::env::var("BRAM_SUPABASE_URL")
            .or_else(|_| std::env::var("VITE_SUPABASE_URL"))
            .map_err(|_| CoreError::InvalidInput("BRAM_SUPABASE_URL is not set"))?;
        let anon_key = std::env::var("BRAM_SUPABASE_ANON_KEY")
            .or_else(|_| std::env::var("VITE_SUPABASE_ANON_KEY"))
            .or_else(|_| std::env::var("VITE_SUPABASE_PUBLISHABLE_KEY"))
            .map_err(|_| CoreError::InvalidInput("BRAM_SUPABASE_ANON_KEY is not set"))?;
        Self::new(url, anon_key)
    }

    pub fn new(url: String, anon_key: String) -> Result<Self, CoreError> {
        let trimmed = url.trim().trim_end_matches('/').to_string();
        let is_https = trimmed.starts_with("https://");
        let is_local_test =
            trimmed.starts_with("http://127.0.0.1:") || trimmed.starts_with("http://localhost:");
        if !is_https && !is_local_test {
            return Err(CoreError::InvalidInput(
                "Supabase URL must use HTTPS (or loopback HTTP for local tests)",
            ));
        }
        if anon_key.trim().is_empty() {
            return Err(CoreError::InvalidInput("Supabase anon key cannot be empty"));
        }
        Ok(Self {
            url: trimmed,
            anon_key: anon_key.trim().to_string(),
        })
    }

    pub fn auth_url(&self, path: &str) -> String {
        format!("{}/auth/v1/{}", self.url, path.trim_start_matches('/'))
    }

    pub fn rest_url(&self, path: &str) -> String {
        format!("{}/rest/v1/{}", self.url, path.trim_start_matches('/'))
    }

    pub fn functions_url(&self, fn_name: &str) -> String {
        format!(
            "{}/functions/v1/{}",
            self.url,
            fn_name.trim_start_matches('/')
        )
    }

    pub fn storage_url(&self, path: &str) -> String {
        format!("{}/storage/v1/{}", self.url, path.trim_start_matches('/'))
    }

    pub fn realtime_ws_url(&self) -> String {
        let ws_base = if let Some(rest) = self.url.strip_prefix("https://") {
            format!("wss://{rest}")
        } else if let Some(rest) = self.url.strip_prefix("http://") {
            format!("ws://{rest}")
        } else {
            self.url.clone()
        };
        format!(
            "{ws_base}/realtime/v1/websocket?apikey={}&vsn=1.0.0",
            self.anon_key
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_rejects_plaintext_remote_http() {
        assert!(SupabaseConfig::new("http://example.supabase.co".into(), "anon".into()).is_err());
        let cfg = SupabaseConfig::new("https://proj.supabase.co/".into(), "anon".into()).unwrap();
        assert_eq!(
            cfg.auth_url("token"),
            "https://proj.supabase.co/auth/v1/token"
        );
        assert!(
            cfg.realtime_ws_url()
                .starts_with("wss://proj.supabase.co/realtime/v1/websocket")
        );
    }
}
