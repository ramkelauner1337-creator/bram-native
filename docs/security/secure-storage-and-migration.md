# Bram Native — Secure Storage & Data Migration

## 1. Windows DPAPI Secure Storage (`crates/bram-storage`)
- **Path:** `%LOCALAPPDATA%\BramNative\auth\session.v1.bin` (isolated from Electron/Tauri `Bram` directories).
- **Protection:** `CryptProtectData` / `CryptUnprotectData` with `CRYPTPROTECT_UI_FORBIDDEN`.
- **Integrity & Safety:**
  - Versioned payload (`version: 1`), bounded key count (`MAX_KEYS = 32`), bounded value size (`512 KB`).
  - Atomic replacement via temporary file + `sync_all()` + `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)`.
  - Reparse-point rejection (`FILE_ATTRIBUTE_REPARSE_POINT`).
  - Corrupted ciphertext causes hard read/write error without overwriting or deleting existing data.

## 2. P2P Cryptography & Migration (`crates/bram-p2p`)
- **Identity:** Hybrid **Ed25519** (`ed25519-dalek`) + **ML-DSA-65** (`fips204`) with deterministic SHA-256 fingerprint.
- **Vault:** **AES-256-GCM** (`aes-gcm`) with random 96-bit IV, AAD authentication, and `zeroize` key drop.
- **TOFU:** `TofuRegistry` enforces first-use pinning, detects fingerprint substitution, and blocks revoked peers.
- **Migration Journal:** Persisted in DPAPI (`p2p:migration_journal`), tracks `Prepared` / `Committed` / `RolledBack`, and rejects replayed `migration_id` values.
