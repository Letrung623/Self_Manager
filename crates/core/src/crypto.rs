//! Thin helpers over reviewed primitives: Argon2id and XChaCha20-Poly1305.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};
use crate::platform::RandomSource;

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 24;
pub const SALT_LEN: usize = 16;

pub type Key = Zeroizing<[u8; KEY_LEN]>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    pub m: u32,
    pub t: u32,
    pub p: u32,
}

impl Default for KdfParams {
    /// 64 MiB, 3 passes, 1 lane.
    fn default() -> Self {
        Self { m: 64 * 1024, t: 3, p: 1 }
    }
}

impl KdfParams {
    /// Parameters can come from a file or a peer, so refuse values that would exhaust memory.
    fn is_sane(&self) -> bool {
        (8 * 1024..=256 * 1024).contains(&self.m) && (1..=10).contains(&self.t) && self.p == 1
    }
}

fn crypto_error() -> AppError {
    AppError::io("Không mã hóa được dữ liệu", "crypto_failed")
}

pub fn random_key(random: &dyn RandomSource) -> Key {
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    random.fill_bytes(key.as_mut());
    key
}

pub fn random_salt(random: &dyn RandomSource) -> [u8; SALT_LEN] {
    let mut salt = [0u8; SALT_LEN];
    random.fill_bytes(&mut salt);
    salt
}

/// Runs off the async threads because it is deliberately slow.
pub async fn derive_key(
    password: &str,
    salt: &[u8],
    secret: Option<&[u8]>,
    params: KdfParams,
) -> AppResult<Key> {
    if !params.is_sane() || salt.len() < 8 {
        return Err(AppError::validation(
            "Dữ liệu mã hóa không hợp lệ",
            "invalid_kdf_params",
        ));
    }
    let password = Zeroizing::new(password.as_bytes().to_vec());
    let salt = salt.to_vec();
    let secret = secret.map(|s| Zeroizing::new(s.to_vec()));
    tokio::task::spawn_blocking(move || {
        let p = Params::new(params.m, params.t, params.p, Some(KEY_LEN)).map_err(|_| crypto_error())?;
        let argon = match secret.as_ref() {
            Some(s) => Argon2::new_with_secret(s, Algorithm::Argon2id, Version::V0x13, p)
                .map_err(|_| crypto_error())?,
            None => Argon2::new(Algorithm::Argon2id, Version::V0x13, p),
        };
        let mut out = Zeroizing::new([0u8; KEY_LEN]);
        argon
            .hash_password_into(&password, &salt, out.as_mut())
            .map_err(|_| crypto_error())?;
        Ok(out)
    })
    .await
    .map_err(|_| crypto_error())?
}

/// Returns `(nonce, ciphertext)`.
pub fn seal(
    key: &Key,
    plaintext: &[u8],
    aad: &[u8],
    random: &dyn RandomSource,
) -> AppResult<([u8; NONCE_LEN], Vec<u8>)> {
    let mut nonce = [0u8; NONCE_LEN];
    random.fill_bytes(&mut nonce);
    let ct = seal_with_nonce(key, &nonce, plaintext, aad)?;
    Ok((nonce, ct))
}

/// The nonce must be fresh and random for every call.
pub fn seal_with_nonce(
    key: &Key,
    nonce: &[u8; NONCE_LEN],
    plaintext: &[u8],
    aad: &[u8],
) -> AppResult<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new_from_slice(key.as_ref()).map_err(|_| crypto_error())?;
    cipher
        .encrypt(&XNonce::from(*nonce), Payload { msg: plaintext, aad })
        .map_err(|_| crypto_error())
}

/// `None` means the key, the associated data or the ciphertext is wrong.
pub fn open(key: &Key, nonce: &[u8], ciphertext: &[u8], aad: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let nonce: [u8; NONCE_LEN] = nonce.try_into().ok()?;
    let cipher = XChaCha20Poly1305::new_from_slice(key.as_ref()).ok()?;
    cipher
        .decrypt(&XNonce::from(nonce), Payload { msg: ciphertext, aad })
        .ok()
        .map(Zeroizing::new)
}

/// Seals into one blob: nonce followed by ciphertext.
pub fn seal_blob(
    key: &Key,
    plaintext: &[u8],
    aad: &[u8],
    random: &dyn RandomSource,
) -> AppResult<Vec<u8>> {
    let (nonce, ct) = seal(key, plaintext, aad, random)?;
    let mut out = nonce.to_vec();
    out.extend(ct);
    Ok(out)
}

pub fn open_blob(key: &Key, blob: &[u8], aad: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    if blob.len() <= NONCE_LEN {
        return None;
    }
    open(key, &blob[..NONCE_LEN], &blob[NONCE_LEN..], aad)
}

pub fn to_key(bytes: &[u8]) -> Option<Key> {
    let arr: [u8; KEY_LEN] = bytes.try_into().ok()?;
    Some(Zeroizing::new(arr))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}
