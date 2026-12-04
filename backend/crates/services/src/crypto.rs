//! Enkripsi kolom sensitif (FRD SEC-37): AES-256-GCM, KEK dari lingkungan, versi kunci, dan rotasi.
//! Format ciphertext: `[versi kunci u32 BE][nonce 12 byte][ciphertext + tag]`.
//! `aad` (konteks, mis. `totp:<user_id>`) mengikat ciphertext ke kolom/barisnya.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use std::collections::BTreeMap;

const NONCE_LEN: usize = 12;
const VERSION_LEN: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CryptoError {
    #[error("ciphertext rusak")]
    Malformed,
    #[error("versi kunci {0} tidak tersedia")]
    UnknownKeyVersion(u32),
    #[error("dekripsi gagal (kunci, konteks, atau data tidak cocok)")]
    Decrypt,
    #[error("enkripsi gagal")]
    Encrypt,
}

#[derive(Clone)]
pub struct Keyring {
    keys: BTreeMap<u32, [u8; 32]>,
    current: u32,
}

impl std::fmt::Debug for Keyring {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // kunci tidak pernah tercetak
        write!(
            f,
            "Keyring {{ versions: {:?}, current: {} }}",
            self.keys.keys().collect::<Vec<_>>(),
            self.current
        )
    }
}

impl Keyring {
    pub fn new<I: IntoIterator<Item = (u32, [u8; 32])>>(
        keys: I,
        current: u32,
    ) -> Result<Self, String> {
        let keys: BTreeMap<u32, [u8; 32]> = keys.into_iter().collect();
        if !keys.contains_key(&current) {
            return Err(format!("kunci aktif versi {current} tidak ada"));
        }
        Ok(Self { keys, current })
    }

    /// `spec` = `KEK_KEYS` (`1:<base64 32 byte>,2:<...>`), `current` = `KEK_CURRENT`.
    /// Galat menyebut nama variabel, tidak pernah isi kunci.
    pub fn from_spec(spec: &str, current: &str) -> Result<Self, String> {
        let mut keys = Vec::new();
        for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (ver, b64) = part
                .split_once(':')
                .ok_or("KEK_KEYS: format entri harus `versi:base64`")?;
            let ver: u32 = ver
                .parse()
                .map_err(|_| "KEK_KEYS: versi harus bilangan bulat")?;
            let raw = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|_| format!("KEK_KEYS: kunci versi {ver} bukan base64 valid"))?;
            let key: [u8; 32] = raw
                .try_into()
                .map_err(|_| format!("KEK_KEYS: kunci versi {ver} harus tepat 32 byte"))?;
            keys.push((ver, key));
        }
        if keys.is_empty() {
            return Err("KEK_KEYS wajib diisi".into());
        }
        let current: u32 = current
            .trim()
            .parse()
            .map_err(|_| "KEK_CURRENT harus bilangan bulat")?;
        Self::new(keys, current).map_err(|e| format!("KEK_CURRENT: {e}"))
    }

    pub fn current_version(&self) -> u32 {
        self.current
    }

    pub fn key_version_of(ciphertext: &[u8]) -> Option<u32> {
        ciphertext
            .get(..VERSION_LEN)
            .map(|b| u32::from_be_bytes(b.try_into().expect("4 byte")))
    }

    fn cipher(&self, version: u32) -> Result<Aes256Gcm, CryptoError> {
        let key = self
            .keys
            .get(&version)
            .ok_or(CryptoError::UnknownKeyVersion(version))?;
        Aes256Gcm::new_from_slice(key).map_err(|_| CryptoError::Decrypt)
    }

    pub fn encrypt(&self, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let cipher = self.cipher(self.current)?;
        let mut nonce = [0u8; NONCE_LEN];
        rand::fill(&mut nonce);
        let body = cipher
            .encrypt(
                &Nonce::try_from(&nonce[..]).map_err(|_| CryptoError::Encrypt)?,
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| CryptoError::Encrypt)?;
        let mut out = Vec::with_capacity(VERSION_LEN + NONCE_LEN + body.len());
        out.extend_from_slice(&self.current.to_be_bytes());
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&body);
        Ok(out)
    }

    pub fn decrypt(&self, ciphertext: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        // minimal: versi + nonce + tag 16 byte
        if ciphertext.len() < VERSION_LEN + NONCE_LEN + 16 {
            return Err(CryptoError::Malformed);
        }
        let version = Self::key_version_of(ciphertext).ok_or(CryptoError::Malformed)?;
        let cipher = self.cipher(version)?;
        let nonce = &ciphertext[VERSION_LEN..VERSION_LEN + NONCE_LEN];
        cipher
            .decrypt(
                &Nonce::try_from(nonce).map_err(|_| CryptoError::Malformed)?,
                Payload {
                    msg: &ciphertext[VERSION_LEN + NONCE_LEN..],
                    aad,
                },
            )
            .map_err(|_| CryptoError::Decrypt)
    }

    /// Enkripsi ulang dengan kunci aktif (rotasi data).
    pub fn rotate(&self, ciphertext: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.encrypt(&self.decrypt(ciphertext, aad)?, aad)
    }
}
