use bram_core::CoreError;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use fips204::ml_dsa_65;
use fips204::traits::{SerDes, Signer as MlSigner, Verifier as MlVerifier};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HybridPublicKey {
    pub ed25519: Vec<u8>,
    pub ml_dsa_65: Vec<u8>,
}

impl HybridPublicKey {
    /// Deterministic SHA-256 fingerprint over both public keys.
    pub fn fingerprint(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"bram-p2p-fp-v1:");
        h.update((self.ed25519.len() as u32).to_be_bytes());
        h.update(&self.ed25519);
        h.update((self.ml_dsa_65.len() as u32).to_be_bytes());
        h.update(&self.ml_dsa_65);
        hex::encode(h.finalize())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HybridSignature {
    pub ed25519: Vec<u8>,
    pub ml_dsa_65: Vec<u8>,
}

pub struct HybridIdentity {
    ed_signing: SigningKey,
    ml_pk: ml_dsa_65::PublicKey,
    ml_sk: ml_dsa_65::PrivateKey,
}

impl HybridIdentity {
    pub fn generate() -> Result<Self, CoreError> {
        let ed_signing = SigningKey::generate(&mut OsRng);
        let (ml_pk, ml_sk) = ml_dsa_65::try_keygen()
            .map_err(|_| CoreError::Crypto("ML-DSA-65 key generation failed"))?;
        Ok(Self {
            ed_signing,
            ml_pk,
            ml_sk,
        })
    }

    pub fn public_key(&self) -> HybridPublicKey {
        HybridPublicKey {
            ed25519: self.ed_signing.verifying_key().to_bytes().to_vec(),
            ml_dsa_65: self.ml_pk.clone().into_bytes().to_vec(),
        }
    }

    pub fn fingerprint(&self) -> String {
        self.public_key().fingerprint()
    }

    pub fn sign(&self, message: &[u8]) -> Result<HybridSignature, CoreError> {
        let ed_sig = self.ed_signing.sign(message).to_bytes().to_vec();
        let ml_sig = self
            .ml_sk
            .try_sign(message, b"bram-p2p")
            .map_err(|_| CoreError::Crypto("ML-DSA-65 signing failed"))?
            .to_vec();
        Ok(HybridSignature {
            ed25519: ed_sig,
            ml_dsa_65: ml_sig,
        })
    }

    pub fn verify(
        pk: &HybridPublicKey,
        message: &[u8],
        sig: &HybridSignature,
    ) -> Result<(), CoreError> {
        let ed_pk_bytes: [u8; 32] = pk
            .ed25519
            .as_slice()
            .try_into()
            .map_err(|_| CoreError::Crypto("Invalid Ed25519 public key length"))?;
        let ed_vk = VerifyingKey::from_bytes(&ed_pk_bytes)
            .map_err(|_| CoreError::Crypto("Invalid Ed25519 public key"))?;
        let ed_sig_bytes: [u8; 64] = sig
            .ed25519
            .as_slice()
            .try_into()
            .map_err(|_| CoreError::Crypto("Invalid Ed25519 signature length"))?;
        let ed_sig = Signature::from_bytes(&ed_sig_bytes);
        ed_vk
            .verify(message, &ed_sig)
            .map_err(|_| CoreError::Crypto("Ed25519 signature verification failed"))?;

        let ml_pk_bytes: [u8; ml_dsa_65::PK_LEN] = pk
            .ml_dsa_65
            .as_slice()
            .try_into()
            .map_err(|_| CoreError::Crypto("Invalid ML-DSA-65 public key length"))?;
        let ml_pk = ml_dsa_65::PublicKey::try_from_bytes(ml_pk_bytes)
            .map_err(|_| CoreError::Crypto("Invalid ML-DSA-65 public key"))?;
        let ml_sig_bytes: [u8; ml_dsa_65::SIG_LEN] = sig
            .ml_dsa_65
            .as_slice()
            .try_into()
            .map_err(|_| CoreError::Crypto("Invalid ML-DSA-65 signature length"))?;
        if !ml_pk.verify(message, &ml_sig_bytes, b"bram-p2p") {
            return Err(CoreError::Crypto("ML-DSA-65 signature verification failed"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hybrid_ed25519_and_ml_dsa_65_sign_verify_and_reject_forgery() {
        let id = HybridIdentity::generate().expect("keygen");
        let pk = id.public_key();
        let fp = id.fingerprint();
        assert_eq!(fp.len(), 64);

        let msg = b"bram-native-e2ee-message";
        let sig = id.sign(msg).expect("sign");
        HybridIdentity::verify(&pk, msg, &sig).expect("valid signature");

        // Tampered message
        assert!(HybridIdentity::verify(&pk, b"tampered", &sig).is_err());

        // Tampered Ed25519 sig
        let mut bad_ed = sig.clone();
        bad_ed.ed25519[0] ^= 0x01;
        assert!(HybridIdentity::verify(&pk, msg, &bad_ed).is_err());

        // Tampered ML-DSA-65 sig
        let mut bad_ml = sig.clone();
        bad_ml.ml_dsa_65[0] ^= 0x01;
        assert!(HybridIdentity::verify(&pk, msg, &bad_ml).is_err());
    }
}
