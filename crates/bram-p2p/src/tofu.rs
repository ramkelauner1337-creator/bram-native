use bram_core::CoreError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KnownKey {
    pub user_id: String,
    pub fingerprint: String,
    pub verified: bool,
    pub revoked: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TofuRegistry {
    entries: BTreeMap<String, KnownKey>,
}

impl TofuRegistry {
    pub fn observe(&mut self, user_id: &str, fingerprint: &str) -> Result<&KnownKey, CoreError> {
        if let Some(existing) = self.entries.get(user_id) {
            if existing.revoked {
                return Err(CoreError::Crypto("Peer identity is revoked"));
            }
            if existing.fingerprint != fingerprint {
                return Err(CoreError::Crypto(
                    "TOFU fingerprint mismatch: possible key substitution",
                ));
            }
            return Ok(self.entries.get(user_id).unwrap());
        }
        let entry = KnownKey {
            user_id: user_id.to_string(),
            fingerprint: fingerprint.to_string(),
            verified: false,
            revoked: false,
        };
        self.entries.insert(user_id.to_string(), entry);
        Ok(self.entries.get(user_id).unwrap())
    }

    pub fn mark_verified(&mut self, user_id: &str) -> Result<(), CoreError> {
        let e = self
            .entries
            .get_mut(user_id)
            .ok_or(CoreError::InvalidInput("Unknown TOFU user"))?;
        if e.revoked {
            return Err(CoreError::Conflict("Cannot verify a revoked key"));
        }
        e.verified = true;
        Ok(())
    }

    pub fn revoke(&mut self, user_id: &str) -> Result<(), CoreError> {
        let e = self
            .entries
            .get_mut(user_id)
            .ok_or(CoreError::InvalidInput("Unknown TOFU user"))?;
        e.revoked = true;
        e.verified = false;
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tofu_detects_key_substitution_and_revocation() {
        let mut reg = TofuRegistry::default();
        reg.observe("alice", "fp-1").expect("first use");
        reg.observe("alice", "fp-1").expect("same fp");
        assert!(reg.observe("alice", "fp-evil").is_err());

        reg.mark_verified("alice").expect("verify");
        reg.revoke("alice").expect("revoke");
        assert!(reg.observe("alice", "fp-1").is_err());
    }
}
