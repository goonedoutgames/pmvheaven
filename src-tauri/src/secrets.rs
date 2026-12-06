//! Device-local secrets (PMVHaven session, cloud OAuth tokens).
//!
//! Stored as one AES-256-GCM encrypted JSON file in the app data dir. The key
//! lives in the OS keychain when available (Windows Credential Manager, macOS
//! Keychain, Secret Service); otherwise a key file next to the data is used.
//! Secrets never leave the device and are never written to the sync folder.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use parking_lot::Mutex;
use rand::RngCore;
use serde_json::{Map, Value};
use std::path::PathBuf;

const SERVICE: &str = "com.pmvheaven.desktop";
const ACCOUNT: &str = "secrets-key-v3";

pub struct Secrets {
    path: PathBuf,
    key: [u8; 32],
    data: Mutex<Map<String, Value>>,
}

impl Secrets {
    pub fn open(dir: &std::path::Path) -> Self {
        let key = load_key(dir);
        let path = dir.join("secrets.bin");
        let data = std::fs::read(&path)
            .ok()
            .and_then(|raw| decrypt(&key, &raw))
            .and_then(|plain| serde_json::from_slice::<Map<String, Value>>(&plain).ok())
            .unwrap_or_default();
        Self { path, key, data: Mutex::new(data) }
    }

    pub fn get(&self, k: &str) -> Option<Value> {
        self.data.lock().get(k).cloned()
    }

    pub fn get_as<T: serde::de::DeserializeOwned>(&self, k: &str) -> Option<T> {
        self.get(k).and_then(|v| serde_json::from_value(v).ok())
    }

    pub fn set(&self, k: &str, v: Value) {
        let mut d = self.data.lock();
        if v.is_null() {
            d.remove(k);
        } else {
            d.insert(k.to_string(), v);
        }
        self.flush(&d);
    }

    pub fn remove(&self, k: &str) {
        self.set(k, Value::Null);
    }

    fn flush(&self, d: &Map<String, Value>) {
        let plain = serde_json::to_vec(d).unwrap_or_default();
        let enc = encrypt(&self.key, &plain);
        let tmp = self.path.with_extension("tmp");
        if std::fs::write(&tmp, enc).is_ok() {
            let _ = std::fs::rename(&tmp, &self.path);
        }
    }
}

fn encrypt(key: &[u8; 32], plain: &[u8]) -> Vec<u8> {
    let cipher = Aes256Gcm::new_from_slice(key).expect("key len");
    let mut nonce = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce);
    let mut out = nonce.to_vec();
    out.extend(cipher.encrypt(Nonce::from_slice(&nonce), plain).unwrap_or_default());
    out
}

fn decrypt(key: &[u8; 32], raw: &[u8]) -> Option<Vec<u8>> {
    if raw.len() < 13 {
        return None;
    }
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    cipher.decrypt(Nonce::from_slice(&raw[..12]), &raw[12..]).ok()
}

fn decode_key(s: &str) -> Option<[u8; 32]> {
    let v = B64.decode(s.trim()).ok()?;
    v.try_into().ok()
}

fn new_key() -> [u8; 32] {
    let mut k = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut k);
    k
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn keychain_key() -> Option<[u8; 32]> {
    let entry = keyring::Entry::new(SERVICE, ACCOUNT).ok()?;
    match entry.get_password() {
        Ok(s) => decode_key(&s),
        Err(keyring::Error::NoEntry) => {
            let k = new_key();
            entry.set_password(&B64.encode(k)).ok()?;
            // Read back to make sure the backend actually persists.
            entry.get_password().ok().and_then(|s| decode_key(&s))
        }
        Err(_) => None,
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn keychain_key() -> Option<[u8; 32]> {
    None
}

fn load_key(dir: &std::path::Path) -> [u8; 32] {
    let key_file = dir.join("secrets.key");
    // A key file from an earlier run wins so secrets stay readable.
    if let Some(k) = std::fs::read_to_string(&key_file).ok().and_then(|s| decode_key(&s)) {
        return k;
    }
    if let Some(k) = keychain_key() {
        return k;
    }
    let _ = SERVICE;
    let k = new_key();
    let _ = std::fs::write(&key_file, B64.encode(k));
    k
}
