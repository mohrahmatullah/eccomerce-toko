//! PIN serah-terima: pembangkit CSPRNG 6 digit, hash argon2id (verifikasi penjual) dan AES-GCM
//! (agar pembeli dapat melihatnya lagi). PIN tidak pernah ditulis ke log.

use crate::crypto::Keyring;
use crate::password::{hash_password, verify_password};
use uuid::Uuid;

pub struct IssuedPin {
    /// Hanya untuk respons pembeli; jangan disimpan atau dicatat.
    pub pin: String,
    pub hash: String,
    pub encrypted: Vec<u8>,
}

fn aad(order_id: Uuid) -> Vec<u8> {
    let mut v = b"order-handover:".to_vec();
    v.extend_from_slice(order_id.as_bytes());
    v
}

pub fn generate() -> String {
    domain::pin::format_pin(rand::random_range(0..1_000_000u32))
}

pub fn issue(pepper: &[u8], keyring: &Keyring, order_id: Uuid) -> Result<IssuedPin, String> {
    let pin = generate();
    Ok(IssuedPin {
        hash: hash_password(pepper, &pin)?,
        encrypted: keyring
            .encrypt(pin.as_bytes(), &aad(order_id))
            .map_err(|e| e.to_string())?,
        pin,
    })
}

pub fn verify(pepper: &[u8], hash: &str, pin: &str) -> bool {
    verify_password(pepper, hash, pin)
}

pub fn reveal(keyring: &Keyring, encrypted: &[u8], order_id: Uuid) -> Result<String, String> {
    let raw = keyring
        .decrypt(encrypted, &aad(order_id))
        .map_err(|e| e.to_string())?;
    String::from_utf8(raw).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring() -> Keyring {
        Keyring::new([(1, [7u8; 32])], 1).expect("keyring")
    }

    #[test]
    fn generated_pin_is_six_digits() {
        for _ in 0..200 {
            assert!(domain::pin::is_valid_format(&generate()));
        }
    }

    #[test]
    fn issue_hash_verify_and_reveal_roundtrip() {
        let id = Uuid::new_v4();
        let k = ring();
        let p = issue(b"pepper", &k, id).unwrap();
        assert!(verify(b"pepper", &p.hash, &p.pin));
        assert!(!verify(b"pepper", &p.hash, "000000") || p.pin == "000000");
        assert!(!verify(b"other", &p.hash, &p.pin));
        assert_eq!(reveal(&k, &p.encrypted, id).unwrap(), p.pin);
        assert!(
            reveal(&k, &p.encrypted, Uuid::new_v4()).is_err(),
            "AAD terikat pesanan"
        );
        assert!(!p.hash.contains(&p.pin));
    }
}
