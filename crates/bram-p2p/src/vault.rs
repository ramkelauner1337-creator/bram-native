use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use bram_core::CoreError;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

#[derive(Clone, Zeroize)]
#[zeroize(drop)]
pub struct VaultKey {
    bytes: [u8; 32],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EncryptedRecord {
    pub iv_b64: String,
    pub ct_b64: String,
}

impl VaultKey {
    pub fn generate() -> Self {
        let mut bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        Self { bytes }
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self { bytes }
    }

    pub fn encrypt(&self, plaintext: &[u8], aad: &[u8]) -> Result<EncryptedRecord, CoreError> {
        let cipher = Aes256Gcm::new_from_slice(&self.bytes)
            .map_err(|_| CoreError::Crypto("Invalid AES-256-GCM key"))?;
        let mut iv = [0u8; 12];
        rand::rngs::OsRng.fill_bytes(&mut iv);
        let nonce = Nonce::from_slice(&iv);
        let ct = cipher
            .encrypt(
                nonce,
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| CoreError::Crypto("AES-256-GCM encryption failed"))?;
        Ok(EncryptedRecord {
            iv_b64: B64.encode(iv),
            ct_b64: B64.encode(ct),
        })
    }

    pub fn decrypt(&self, record: &EncryptedRecord, aad: &[u8]) -> Result<Vec<u8>, CoreError> {
        let iv = B64
            .decode(&record.iv_b64)
            .map_err(|_| CoreError::Crypto("Invalid IV base64"))?;
        if iv.len() != 12 {
            return Err(CoreError::Crypto("Invalid AES-GCM IV length"));
        }
        let ct = B64
            .decode(&record.ct_b64)
            .map_err(|_| CoreError::Crypto("Invalid ciphertext base64"))?;
        let cipher = Aes256Gcm::new_from_slice(&self.bytes)
            .map_err(|_| CoreError::Crypto("Invalid AES-256-GCM key"))?;
        cipher
            .decrypt(Nonce::from_slice(&iv), Payload { msg: &ct, aad })
            .map_err(|_| CoreError::Crypto("AES-256-GCM authentication failed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_roundtrip_and_aad_tamper_rejection() {
        let key = VaultKey::generate();
        let rec = key.encrypt(b"secret-dm", b"m:123").expect("encrypt");
        assert_eq!(key.decrypt(&rec, b"m:123").expect("decrypt"), b"secret-dm");
        assert!(key.decrypt(&rec, b"m:wrong-aad").is_err());

        let other = VaultKey::generate();
        assert!(other.decrypt(&rec, b"m:123").is_err());
    }
}
