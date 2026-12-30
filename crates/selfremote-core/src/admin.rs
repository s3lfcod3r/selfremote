//! SelfRemote access rule: only devices certified by the admin root key may
//! control a host. There is no password and no local trust list that could
//! replace the certificate.
//!
//! The root key signs one certificate per admin device. A certificate is public
//! and useless without that device's own secret key, because the host compares
//! it with the key the peer proved to hold on this very connection.
//!
//! Text formats (ASCII, safe in HTTP headers):
//!   certificate: `v1.<device key hex>.<expires ms>.<signature hex>`
//!   revocations: `v1.<issued ms>.<key hex>,<key hex>.<signature hex>`

use std::path::Path;
use std::str::FromStr;
use std::sync::RwLock;

use iroh::{PublicKey, SecretKey, Signature};

use crate::identity::now_epoch_ms;

/// Public half of the root key. The secret half never belongs into this
/// repository, a build, or Cloudflare. Not configurable, except in a
/// program that was built for any server and says whose it is (server.rs).
pub const ADMIN_ROOT_HEX: &str = "00f2b4f853c2a6d6d65347a6fad5faa6169f1da5e852767d51f482ade277d701";
pub const CERT_FILE: &str = "admin.cert";

const MAX_CERT_LEN: usize = 256;

static REVOKED: RwLock<(u64, Vec<PublicKey>)> = RwLock::new((0, Vec::new()));

pub fn root_key() -> PublicKey {
    crate::server::root()
}

fn cert_message(key: &str, expires_ms: &str) -> Vec<u8> {
    format!("selfremote-admin-v1:{key}:{expires_ms}").into_bytes()
}

fn revocation_message(issued_ms: &str, keys: &str) -> Vec<u8> {
    format!("selfremote-revoked-v1:{issued_ms}:{keys}").into_bytes()
}

fn sign(root: &SecretKey, message: &[u8]) -> String {
    hex::encode(root.sign(message).to_bytes())
}

fn signature_ok(root: &PublicKey, message: &[u8], sig_hex: &str) -> bool {
    hex::decode(sig_hex)
        .ok()
        .and_then(|b| <[u8; 64]>::try_from(b).ok())
        .is_some_and(|b| root.verify(message, &Signature::from_bytes(&b)).is_ok())
}

fn split_v1(raw: &str) -> Option<[&str; 3]> {
    let mut parts = raw.trim().split('.');
    if parts.next() != Some("v1") {
        return None;
    }
    let out = [parts.next()?, parts.next()?, parts.next()?];
    parts.next().is_none().then_some(out)
}

pub fn issue_cert(root: &SecretKey, device: &PublicKey, expires_ms: u64) -> String {
    let (key, expires) = (hex::encode(device.as_bytes()), expires_ms.to_string());
    let sig = sign(root, &cert_message(&key, &expires));
    format!("v1.{key}.{expires}.{sig}")
}

pub fn issue_revocations(root: &SecretKey, issued_ms: u64, keys: &[PublicKey]) -> String {
    let keys: Vec<String> = keys.iter().map(|k| hex::encode(k.as_bytes())).collect();
    let (issued, keys) = (issued_ms.to_string(), keys.join(","));
    let sig = sign(root, &revocation_message(&issued, &keys));
    format!("v1.{issued}.{keys}.{sig}")
}

/// Returns the certified device key when the certificate is genuine and current.
fn cert_key(root: &PublicKey, cert: &str, now_ms: u64) -> Option<PublicKey> {
    if cert.len() > MAX_CERT_LEN {
        return None;
    }
    let [key, expires, sig] = split_v1(cert)?;
    if !signature_ok(root, &cert_message(key, expires), sig) {
        return None;
    }
    (expires.parse::<u64>().ok()? > now_ms).then_some(())?;
    PublicKey::from_str(key).ok()
}

fn parse_revocations(root: &PublicKey, raw: &str) -> Option<(u64, Vec<PublicKey>)> {
    let [issued, keys, sig] = split_v1(raw)?;
    if !signature_ok(root, &revocation_message(issued, keys), sig) {
        return None;
    }
    let keys = keys
        .split(',')
        .filter(|k| !k.is_empty())
        .map(|k| PublicKey::from_str(k).ok())
        .collect::<Option<Vec<_>>>()?;
    Some((issued.parse().ok()?, keys))
}

/// Takes over a revocation list received from the coordination service. Only a
/// newer list signed by the root key counts, so the service cannot forge one.
pub fn apply_revocations(root: &PublicKey, raw: &str) {
    let Some(new) = parse_revocations(root, raw) else {
        return;
    };
    let mut current = REVOKED.write().unwrap_or_else(|e| e.into_inner());
    if new.0 > current.0 {
        *current = new;
    }
}

fn is_revoked(key: &PublicKey) -> bool {
    REVOKED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .1
        .contains(key)
}

/// The one access decision of a host. `proven_key` is the key the peer proved to
/// hold on this connection, never a value it merely claimed.
pub fn is_admin(root: &PublicKey, cert: &str, proven_key: Option<&str>) -> bool {
    let Some(proven) = proven_key.and_then(|k| PublicKey::from_str(k).ok()) else {
        return false;
    };
    cert_key(root, cert, now_epoch_ms()).is_some_and(|key| key == proven && !is_revoked(&key))
}

/// Root key and own certificate of a device. A help program has no certificate.
#[cfg(not(test))]
pub(crate) fn credentials(_secret: &SecretKey, config_dir: Option<&Path>) -> (PublicKey, String) {
    let cert = config_dir
        .and_then(|dir| std::fs::read_to_string(dir.join(CERT_FILE)).ok())
        .map(|raw| raw.trim().to_string())
        .unwrap_or_default();
    (root_key(), cert)
}

/// Unit tests: every identity is an admin device of one throwaway root key.
#[cfg(test)]
pub(crate) fn credentials(secret: &SecretKey, _config_dir: Option<&Path>) -> (PublicKey, String) {
    let root = SecretKey::from_bytes(&[7; 32]);
    (root.public(), issue_cert(&root, &secret.public(), u64::MAX))
}

/// How long a certificate made by [`enroll`] is valid. Afterwards the device is
/// set up once more with the root key file.
const ENROLL_VALID_MS: u64 = 2 * 365 * 24 * 3600 * 1000;

#[derive(Debug, PartialEq, Eq)]
pub enum EnrollError {
    /// The file cannot be read or holds no key.
    BadFile,
    /// A key or certificate, but not one for this program and device.
    WrongKey,
    NotSaved,
}

fn read_key_file(path: &Path) -> Option<String> {
    use std::io::Read;
    // Key and certificate are short; never load a huge file chosen by mistake.
    let mut raw = String::new();
    let limit = MAX_CERT_LEN as u64 + 2;
    std::fs::File::open(path).ok()?.take(limit).read_to_string(&mut raw).ok()?;
    Some(raw.trim().to_string())
}

/// A finished certificate only counts for the very device it was issued to.
fn cert_from_file(raw: &str, root: &PublicKey, device: &PublicKey) -> Result<String, EnrollError> {
    let now = now_epoch_ms();
    if raw.starts_with("v1.") {
        return match cert_key(root, raw, now) {
            Some(key) if key == *device => Ok(raw.to_string()),
            _ => Err(EnrollError::WrongKey),
        };
    }
    let bytes: [u8; 32] = hex::decode(raw)
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or(EnrollError::BadFile)?;
    let secret = SecretKey::from_bytes(&bytes);
    if secret.public() != *root {
        return Err(EnrollError::WrongKey);
    }
    Ok(issue_cert(&secret, device, now + ENROLL_VALID_MS))
}

/// Makes `device` an admin device and stores its certificate in `config_dir`.
/// `key_file` is either the root key, which is not kept or copied, or a
/// certificate issued for this device elsewhere, so that a phone never has to
/// hold the root key.
pub fn enroll(
    expected_root: &PublicKey,
    key_file: &Path,
    device: &PublicKey,
    config_dir: &Path,
) -> Result<String, EnrollError> {
    let raw = read_key_file(key_file).ok_or(EnrollError::BadFile)?;
    let cert = cert_from_file(&raw, expected_root, device)?;
    let target = config_dir.join(CERT_FILE);
    let temp = config_dir.join(format!("{CERT_FILE}.tmp"));
    std::fs::write(&temp, &cert)
        .and_then(|()| std::fs::rename(&temp, &target))
        .map_err(|_| EnrollError::NotSaved)?;
    Ok(cert)
}

#[cfg(test)]
#[path = "admin_tests.rs"]
mod tests;
