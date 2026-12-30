use super::*;

const FAR: u64 = u64::MAX;

fn key(seed: u8) -> SecretKey {
    SecretKey::from_bytes(&[seed; 32])
}

fn admin(root: &SecretKey, cert: &str, proven: &SecretKey) -> bool {
    is_admin(&root.public(), cert, Some(&proven.public().to_string()))
}

#[test]
fn shipped_root_key_is_valid() {
    assert_eq!(hex::encode(root_key().as_bytes()), ADMIN_ROOT_HEX);
}

#[test]
fn only_the_certified_key_is_admin() {
    let (root, phone, stranger) = (key(1), key(2), key(3));
    let cert = issue_cert(&root, &phone.public(), FAR);
    assert!(admin(&root, &cert, &phone));
    // A copied certificate does not help another device.
    assert!(!admin(&root, &cert, &stranger));
    assert!(!is_admin(&root.public(), &cert, None));
    assert!(!is_admin(&root.public(), &cert, Some("")));
}

#[test]
fn forged_expired_and_damaged_certificates_fail() {
    let (root, phone) = (key(1), key(2));
    let own_root = issue_cert(&key(9), &phone.public(), FAR);
    assert!(!admin(&root, &own_root, &phone));
    let expired = issue_cert(&root, &phone.public(), 1000);
    assert!(!admin(&root, &expired, &phone));
    // Extending the date breaks the signature.
    assert!(!admin(&root, &expired.replace(".1000.", ".9999999999999999."), &phone));
    let good = issue_cert(&root, &phone.public(), FAR);
    for bad in [
        String::new(),
        "v1".into(),
        "v1...".into(),
        good.replace("v1.", "v2."),
        format!("{good}.x"),
        good[..good.len() - 2].into(),
        "x".repeat(100_000),
    ] {
        assert!(!admin(&root, &bad, &phone));
    }
    // A signed revocation list must not pass as a certificate.
    let list = issue_revocations(&root, FAR, &[phone.public()]);
    assert!(!admin(&root, &list, &phone));
}

#[test]
fn revoked_device_loses_access_and_old_lists_do_not_restore_it() {
    let (root, lost, pc) = (key(21), key(22), key(23));
    let lost_cert = issue_cert(&root, &lost.public(), FAR);
    let pc_cert = issue_cert(&root, &pc.public(), FAR);
    assert!(admin(&root, &lost_cert, &lost));

    let forged = issue_revocations(&key(9), FAR, &[pc.public()]);
    apply_revocations(&root.public(), &forged);
    assert!(admin(&root, &pc_cert, &pc));

    apply_revocations(&root.public(), &issue_revocations(&root, 200, &[lost.public()]));
    assert!(!admin(&root, &lost_cert, &lost));
    assert!(admin(&root, &pc_cert, &pc));

    apply_revocations(&root.public(), &issue_revocations(&root, 100, &[]));
    assert!(!admin(&root, &lost_cert, &lost));
}

#[test]
fn enrolling_needs_the_right_root_key_file() {
    let dir = std::env::temp_dir().join(format!("selfremote-enroll-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("root.key");
    let (root, pc) = (key(31), key(32));
    let run = || enroll(&root.public(), &file, &pc.public(), &dir);

    assert_eq!(run(), Err(EnrollError::BadFile));
    std::fs::write(&file, "not a key").unwrap();
    assert_eq!(run(), Err(EnrollError::BadFile));
    std::fs::write(&file, hex::encode(key(33).to_bytes())).unwrap();
    assert_eq!(run(), Err(EnrollError::WrongKey));
    assert!(!dir.join(CERT_FILE).exists());

    std::fs::write(&file, format!("{}\r\n", hex::encode(root.to_bytes()))).unwrap();
    let cert = run().unwrap();
    assert!(admin(&root, &cert, &pc));
    assert_eq!(std::fs::read_to_string(dir.join(CERT_FILE)).unwrap(), cert);
    // A second run renews the certificate.
    assert!(run().is_ok());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn enrolling_accepts_only_a_current_certificate_of_this_device() {
    let dir = std::env::temp_dir().join(format!("selfremote-enroll-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("phone.cert");
    let (root, phone, other) = (key(41), key(42), key(43));
    let run = |cert: String| {
        std::fs::write(&file, cert).unwrap();
        enroll(&root.public(), &file, &phone.public(), &dir)
    };

    for bad in [
        issue_cert(&root, &other.public(), FAR),
        issue_cert(&key(44), &phone.public(), FAR),
        issue_cert(&root, &phone.public(), 1),
        "v1.broken".to_string(),
    ] {
        assert_eq!(run(bad), Err(EnrollError::WrongKey));
    }
    assert!(!dir.join(CERT_FILE).exists());

    let good = issue_cert(&root, &phone.public(), FAR);
    assert_eq!(run(format!("{good}\r\n")), Ok(good.clone()));
    assert!(admin(&root, &good, &phone));
    assert_eq!(std::fs::read_to_string(dir.join(CERT_FILE)).unwrap(), good);
    std::fs::remove_dir_all(&dir).unwrap();
}
