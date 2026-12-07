use bram_core::CoreError;
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::SupabaseConfig;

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
