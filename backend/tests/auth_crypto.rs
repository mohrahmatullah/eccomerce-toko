//! Change auth-rbac-isolation, tugas 1.2: enkripsi kolom AES-256-GCM dengan versi kunci dan rotasi (E10; SEC-37).

use services::crypto::{CryptoError, Keyring};

const K1: [u8; 32] = [1; 32];
const K2: [u8; 32] = [2; 32];

fn b64(k: &[u8; 32]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(k)
}

/// auth-rbac-isolation-E10: v1 -> rotasi ke v2 -> nilai lama tetap terbaca, enkripsi baru memakai v2.
#[test]
fn e10_rotation_keeps_old_values_readable_and_new_writes_use_v2() {
    let v1 = Keyring::new([(1, K1)], 1).unwrap();
    let old = v1.encrypt(b"3174011234567890", b"ktp:store-1").unwrap();
    assert_eq!(Keyring::key_version_of(&old), Some(1));

    let v2 = Keyring::new([(1, K1), (2, K2)], 2).unwrap();
    assert_eq!(
        v2.decrypt(&old, b"ktp:store-1").unwrap(),
        b"3174011234567890"
    );
    let fresh = v2.encrypt(b"3174011234567890", b"ktp:store-1").unwrap();
    assert_eq!(Keyring::key_version_of(&fresh), Some(2));
    assert_eq!(
        v2.decrypt(&fresh, b"ktp:store-1").unwrap(),
        b"3174011234567890"
    );

    // re-enkripsi (rotasi data): hasilnya v2 dan nilainya utuh
    let rotated = v2.rotate(&old, b"ktp:store-1").unwrap();
    assert_eq!(Keyring::key_version_of(&rotated), Some(2));
    assert_eq!(
        v2.decrypt(&rotated, b"ktp:store-1").unwrap(),
        b"3174011234567890"
    );
    // tanpa kunci v1 lagi, data v1 tidak terbaca (kunci dicabut)
    let only_v2 = Keyring::new([(2, K2)], 2).unwrap();
    assert_eq!(
        only_v2.decrypt(&old, b"ktp:store-1"),
        Err(CryptoError::UnknownKeyVersion(1))
    );
}

#[test]
fn tampered_ciphertext_is_rejected() {
    let ring = Keyring::new([(1, K1)], 1).unwrap();
    let ct = ring.encrypt(b"rahasia", b"ctx").unwrap();
    for i in 0..ct.len() {
        let mut bad = ct.clone();
        bad[i] ^= 0x01;
        assert!(
            ring.decrypt(&bad, b"ctx").is_err(),
            "byte ke-{i} dirusak harus ditolak"
        );
    }
    assert_eq!(ring.decrypt(&ct[..5], b"ctx"), Err(CryptoError::Malformed));
    assert_eq!(ring.decrypt(&[], b"ctx"), Err(CryptoError::Malformed));
}

/// AAD mengikat ciphertext ke konteksnya: kolom/baris lain tidak bisa menukar nilai.
#[test]
fn ciphertext_is_bound_to_its_context() {
    let ring = Keyring::new([(1, K1)], 1).unwrap();
    let ct = ring.encrypt(b"123456", b"pin:order-1").unwrap();
    assert_eq!(ring.decrypt(&ct, b"pin:order-2"), Err(CryptoError::Decrypt));
}

#[test]
fn nonce_is_random_per_encryption_and_plaintext_is_not_visible() {
    let ring = Keyring::new([(1, K1)], 1).unwrap();
    let a = ring.encrypt(b"NIK-3174011234567890", b"c").unwrap();
    let b = ring.encrypt(b"NIK-3174011234567890", b"c").unwrap();
    assert_ne!(a, b);
    assert!(!a.windows(8).any(|w| w == b"NIK-3174"));
}

#[test]
fn keyring_validation() {
    assert!(Keyring::new([(1, K1)], 2).is_err(), "kunci aktif harus ada");
    assert!(Keyring::new::<[(u32, [u8; 32]); 0]>([], 1).is_err());
}

#[test]
fn keyring_parses_from_env_style_values() {
    let spec = format!("1:{},2:{}", b64(&K1), b64(&K2));
    let ring = Keyring::from_spec(&spec, "2").unwrap();
    let ct = ring.encrypt(b"x", b"c").unwrap();
    assert_eq!(Keyring::key_version_of(&ct), Some(2));
    // galat konfigurasi menyebut variabel dan tidak membocorkan kunci
    for (spec, cur) in [
        ("", "1"),
        ("1:bukan-base64!!", "1"),
        ("1:AAAA", "1"),
        ("x:AAAA", "1"),
        (spec.as_str(), "abc"),
        (spec.as_str(), "9"),
    ] {
        let err = Keyring::from_spec(spec, cur)
            .err()
            .expect("harus gagal")
            .to_string();
        assert!(
            err.contains("KEK_KEYS") || err.contains("KEK_CURRENT"),
            "{err}"
        );
        assert!(!err.contains(&b64(&K1)));
    }
}
