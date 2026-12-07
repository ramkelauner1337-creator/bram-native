use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::Write,
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
    ptr,
    sync::Mutex,
};

use bram_core::CoreError;
use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
    Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        MoveFileExW,
    },
};

pub const MAX_KEYS: usize = 32;
pub const MAX_VALUE: usize = 512 * 1024;
const MAX_TOTAL_PLAINTEXT: usize = 17 * 1024 * 1024;
const MAX_CIPHERTEXT: usize = 20 * 1024 * 1024;
const FORMAT_VERSION: u32 = 1;

static STORE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Serialize, Deserialize)]
struct StorePayload {
    version: u32,
    entries: BTreeMap<String, String>,
}

impl Default for StorePayload {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            entries: BTreeMap::new(),
        }
    }
}

pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
}

#[derive(Debug, Clone)]
pub struct SecureStore {
    path: PathBuf,
}

impl SecureStore {
    /// Default Bram Native DPAPI store path (`%LOCALAPPDATA%\BramNative\auth\session.v1.bin`).
    /// Kept isolated from Electron/Tauri `Bram` profile directories.
    pub fn default_native() -> Self {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        Self {
            path: base.join("BramNative").join("auth").join("session.v1.bin"),
        }
    }

    pub fn at_path(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn read(&self, key: &str) -> Result<Option<String>, CoreError> {
        if !valid_key(key) {
            return Err(CoreError::InvalidInput("Invalid storage key"));
        }
        let _guard = STORE_LOCK
            .lock()
            .map_err(|_| CoreError::Internal("Secure store lock poisoned"))?;
        let store = load_store_from(&self.path)?;
        Ok(store.entries.get(key).cloned())
    }

    pub fn write(&self, key: &str, value: &str) -> Result<(), CoreError> {
        if !valid_key(key) || value.len() > MAX_VALUE {
            return Err(CoreError::InvalidInput("Invalid storage key or value"));
        }
        let _guard = STORE_LOCK
            .lock()
            .map_err(|_| CoreError::Internal("Secure store lock poisoned"))?;
        let mut store = load_store_from(&self.path)?;
        if !store.entries.contains_key(key) && store.entries.len() >= MAX_KEYS {
            return Err(CoreError::Conflict("Maximum key count reached"));
        }
        store.entries.insert(key.to_string(), value.to_string());
        save_store_to(&self.path, &store)
    }

    pub fn remove(&self, key: &str) -> Result<(), CoreError> {
        if !valid_key(key) {
            return Err(CoreError::InvalidInput("Invalid storage key"));
        }
        let _guard = STORE_LOCK
            .lock()
            .map_err(|_| CoreError::Internal("Secure store lock poisoned"))?;
        if !self.path.exists() {
            return Ok(());
        }
        let mut store = load_store_from(&self.path)?;
        if store.entries.remove(key).is_some() {
            save_store_to(&self.path, &store)?;
        }
        Ok(())
    }
}

fn ensure_no_reparse(path: &Path) -> Result<(), CoreError> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
    {
        return Err(CoreError::Filesystem("Reparse point is not allowed"));
    }
    Ok(())
}

fn dpapi_protect(plaintext: &[u8]) -> Result<Vec<u8>, CoreError> {
    if plaintext.is_empty() || plaintext.len() > MAX_TOTAL_PLAINTEXT {
        return Err(CoreError::InvalidInput("Invalid plaintext length"));
    }
    let len_u32 = u32::try_from(plaintext.len())
        .map_err(|_| CoreError::InvalidInput("Plaintext exceeds u32::MAX"))?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: len_u32,
        pbData: plaintext.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &input,
            ptr::null(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 || output.pbData.is_null() {
        return Err(CoreError::Platform("DPAPI encryption failed"));
    }

    let encrypted = unsafe {
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(output.pbData as *mut _);
        vec
    };
    Ok(encrypted)
}

fn dpapi_unprotect(ciphertext: &[u8]) -> Result<Vec<u8>, CoreError> {
    if ciphertext.is_empty() || ciphertext.len() > MAX_CIPHERTEXT {
        return Err(CoreError::Filesystem("Invalid ciphertext length"));
    }
    let len_u32 = u32::try_from(ciphertext.len())
        .map_err(|_| CoreError::Filesystem("Ciphertext exceeds u32::MAX"))?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: len_u32,
        pbData: ciphertext.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &input,
            ptr::null_mut(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 || output.pbData.is_null() {
        return Err(CoreError::Filesystem("DPAPI decryption failed"));
    }

    let decrypted = unsafe {
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(output.pbData as *mut _);
        vec
    };
    Ok(decrypted)
}

fn load_store_from(path: &Path) -> Result<StorePayload, CoreError> {
    if let Some(parent) = path.parent() {
        ensure_no_reparse(parent)?;
    }
    if !path.exists() {
        return Ok(StorePayload::default());
    }
    ensure_no_reparse(path)?;
    let bytes = fs::read(path).map_err(|_| CoreError::Filesystem("Failed to read secure store"))?;
    if bytes.is_empty() {
        return Err(CoreError::Filesystem("Secure store file is empty"));
    }
    let plaintext = dpapi_unprotect(&bytes)?;
    let payload: StorePayload = serde_json::from_slice(&plaintext)
        .map_err(|_| CoreError::Filesystem("Secure store format is invalid"))?;
    if payload.version != FORMAT_VERSION {
        return Err(CoreError::Filesystem("Unsupported secure store version"));
    }
    if payload.entries.len() > MAX_KEYS {
        return Err(CoreError::Filesystem("Secure store exceeds key limit"));
    }
    for (k, v) in &payload.entries {
        if !valid_key(k) || v.len() > MAX_VALUE {
            return Err(CoreError::Filesystem("Secure store contains invalid entry"));
        }
    }
    Ok(payload)
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<(), CoreError> {
    let parent = path
        .parent()
        .ok_or(CoreError::Filesystem("Invalid store path"))?;
    fs::create_dir_all(parent)
        .map_err(|_| CoreError::Filesystem("Failed to create store directory"))?;
    ensure_no_reparse(parent)?;
    if path.exists() {
        ensure_no_reparse(path)?;
    }

    let tmp_path = path.with_extension("v1.bin.tmp");
    ensure_no_reparse(&tmp_path)?;
    {
        let mut file: File = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp_path)
            .map_err(|_| CoreError::Filesystem("Failed to open temporary store file"))?;
        file.write_all(data)
            .map_err(|_| CoreError::Filesystem("Failed to write temporary store file"))?;
        file.sync_all()
            .map_err(|_| CoreError::Filesystem("Failed to sync temporary store file"))?;
    }

    let src_w: Vec<u16> = tmp_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let dst_w: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let moved = unsafe {
        MoveFileExW(
            src_w.as_ptr(),
            dst_w.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if moved == 0 {
        let _ = fs::remove_file(&tmp_path);
        return Err(CoreError::Filesystem("Failed to replace secure store file"));
    }
    Ok(())
}

fn save_store_to(path: &Path, payload: &StorePayload) -> Result<(), CoreError> {
    let json = serde_json::to_vec(payload)
        .map_err(|_| CoreError::Internal("Failed to serialize secure store"))?;
    if json.len() > MAX_TOTAL_PLAINTEXT {
        return Err(CoreError::Conflict("Secure store size limit exceeded"));
    }
    let encrypted = dpapi_protect(&json)?;
    atomic_write(path, &encrypted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn temp_store() -> SecureStore {
        let path = std::env::temp_dir()
            .join(format!("bram-native-dpapi-{}", Uuid::new_v4()))
            .join("session.v1.bin");
        SecureStore::at_path(path)
    }

    #[test]
    fn dpapi_round_trip_and_corruption_rejection() {
        let pt = br#"{"version":1,"entries":{"sb-rv-auth":"synthetic-token"}}"#;
        let ct = dpapi_protect(pt).expect("protect");
        assert_ne!(ct, pt);
        assert_eq!(dpapi_unprotect(&ct).expect("unprotect"), pt);

        let mut bad = ct.clone();
        bad[0] ^= 0xFF;
        assert!(dpapi_unprotect(&bad).is_err());
        assert!(dpapi_unprotect(&[]).is_err());
    }

    #[test]
    fn corrupted_store_is_not_overwritten_or_deleted() {
        let store = temp_store();
        fs::create_dir_all(store.path().parent().unwrap()).unwrap();
        fs::write(store.path(), b"corrupted-ciphertext").unwrap();

        assert!(store.read("sb-rv-auth").is_err());
        assert!(store.write("sb-rv-auth", "new").is_err());
        assert_eq!(fs::read(store.path()).unwrap(), b"corrupted-ciphertext");
        let _ = fs::remove_dir_all(store.path().parent().unwrap());
    }

    #[test]
    fn p2p_and_auth_keys_persist_and_stay_isolated() {
        let store = temp_store();
        store.write("sb-rv-auth", "auth-val").unwrap();
        store.write("p2p:identity", "id-val").unwrap();
        store.write("p2p:vault", "vault-val").unwrap();

        assert_eq!(
            store.read("sb-rv-auth").unwrap().as_deref(),
            Some("auth-val")
        );
        assert_eq!(
            store.read("p2p:identity").unwrap().as_deref(),
            Some("id-val")
        );
        assert_eq!(
            store.read("p2p:vault").unwrap().as_deref(),
            Some("vault-val")
        );

        store.remove("sb-rv-auth").unwrap();
        assert_eq!(store.read("sb-rv-auth").unwrap(), None);
        assert_eq!(
            store.read("p2p:identity").unwrap().as_deref(),
            Some("id-val")
        );
        let _ = fs::remove_dir_all(store.path().parent().unwrap());
    }
}
