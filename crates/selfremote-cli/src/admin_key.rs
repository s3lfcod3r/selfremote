//! Manages the SelfRemote admin keys. Secret keys are written to files and
//! never printed.

use std::error::Error;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::str::FromStr;

use iroh::{PublicKey, SecretKey};
use selfremote_core::admin::{issue_cert, issue_revocations};
use selfremote_core::identity::{now_epoch_ms, DeviceIdentity};

const USAGE: &str = "usage:
  selfremote-cli admin-key init <root file>                        create the root key, print its public half
  selfremote-cli admin-key device                                  print this device's public key
  selfremote-cli admin-key issue <root file> <device key> <days> <cert file>
  selfremote-cli admin-key revoke <root file> <device key>...      print the signed list (always name ALL revoked keys)";
const DAY_MS: u64 = 24 * 3600 * 1000;

fn create_new(path: &str, content: &str) -> Result<(), Box<dyn Error>> {
    // create_new: an existing key or certificate is never overwritten.
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(content.as_bytes())?;
    file.sync_all()?;
    Ok(())
}

fn read_root(path: &str) -> Result<SecretKey, Box<dyn Error>> {
    let raw = std::fs::read_to_string(Path::new(path))?;
    let bytes = hex::decode(raw.trim()).map_err(|_| "root file is damaged")?;
    let bytes: [u8; 32] = bytes.try_into().map_err(|_| "root file is damaged")?;
    Ok(SecretKey::from_bytes(&bytes))
}

fn public_hex(key: &PublicKey) -> String {
    hex::encode(key.as_bytes())
}

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["init", path] => {
            let root = SecretKey::generate();
            create_new(path, &hex::encode(root.to_bytes()))?;
            println!("{}", public_hex(&root.public()));
        }
        ["device"] => {
            let identity = DeviceIdentity::load_or_create(None, None)?;
            println!("{}", public_hex(&identity.iroh_secret.public()));
        }
        ["issue", path, device, days, out] => {
            let expires = now_epoch_ms() + days.parse::<u64>()?.saturating_mul(DAY_MS);
            let cert = issue_cert(&read_root(path)?, &PublicKey::from_str(device)?, expires);
            create_new(out, &cert)?;
            println!("certificate written to {out}");
        }
        ["revoke", path, devices @ ..] => {
            let keys = devices
                .iter()
                .map(|d| PublicKey::from_str(d))
                .collect::<Result<Vec<_>, _>>()?;
            println!("{}", issue_revocations(&read_root(path)?, now_epoch_ms(), &keys));
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}
