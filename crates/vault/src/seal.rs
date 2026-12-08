//! The sealed form of a cached credential: AES-256-GCM under a key the
//! platform's store derives, with the expiry and the caller's bound fields as
//! associated data, so editing the expiry breaks decryption rather than
//! extending the window, and a cache filled for one vault item never opens as
//! another's.

use aes_gcm::Aes256Gcm;
use aes_gcm::aead::{Aead, KeyInit, Payload};

/// A key-encryption key.
pub type Kek = [u8; 32];

/// The nonce AES-GCM takes, 96 bits.
pub type Nonce = [u8; 12];

/// `plain` sealed under `kek`, expiring at `expiry`, with `bound` bound into
/// the associated data in order, as the JSON envelope the cache file holds.
///
/// # Errors
///
/// When the system can't supply a random nonce.
pub fn seal(
    kek: &Kek,
    expiry: u64,
    bound: &[&str],
    plain: &[u8],
) -> Result<String, getrandom::Error> {
    let mut nonce = Nonce::default();
    getrandom::fill(&mut nonce)?;
    Ok(seal_with_nonce(kek, &nonce, expiry, bound, plain))
}

/// [`seal`] with the nonce given, for a reproducible envelope.
///
/// # Panics
///
/// Never: AES-GCM fails to encrypt only past 64 GiB of plaintext.
#[must_use]
pub fn seal_with_nonce(
    kek: &Kek,
    nonce: &Nonce,
    expiry: u64,
    bound: &[&str],
    plain: &[u8],
) -> String {
    let aad = associated_data(expiry, bound);
    let ciphertext = cipher(kek)
        .encrypt(
            &(*nonce).into(),
            Payload {
                msg: plain,
                aad: &aad,
            },
        )
        .expect("a credential is far below AES-GCM's length limit");
    serde_json::json!({
        "v": 1,
        "exp": expiry,
        "nonce": hex(nonce),
        "ct": hex(&ciphertext),
    })
    .to_string()
}

/// What `sealed` holds, when `kek` opens it with `bound` bound as it was
/// sealed. A wrong key, an edited expiry, other bound fields and a damaged
/// envelope are indistinguishable here, and all mean the cache is unusable.
#[must_use]
pub fn open(kek: &Kek, bound: &[&str], sealed: &str) -> Option<Vec<u8>> {
    let envelope: Envelope = serde_json::from_str(sealed).ok()?;
    let nonce: Nonce = unhex(&envelope.nonce)?.try_into().ok()?;
    cipher(kek)
        .decrypt(
            &nonce.into(),
            Payload {
                msg: &unhex(&envelope.ct)?,
                aad: &associated_data(envelope.exp, bound),
            },
        )
        .ok()
}

/// The expiry `sealed` claims, unauthenticated, or 0 when it can't be read,
/// so a lapsed or absent cache is rejected before paying for the store's
/// key. [`open`] authenticates it.
#[must_use]
pub fn expiry(sealed: &str) -> u64 {
    serde_json::from_str::<Envelope>(sealed).map_or(0, |envelope| envelope.exp)
}

#[derive(serde::Deserialize)]
struct Envelope {
    exp: u64,
    nonce: String,
    ct: String,
}

fn cipher(kek: &Kek) -> Aes256Gcm {
    Aes256Gcm::new(&(*kek).into())
}

/* NUL-separated, which no field can contain, so text moved across a field
 * boundary changes the result. */
fn associated_data(expiry: u64, bound: &[&str]) -> Vec<u8> {
    std::iter::once(expiry.to_string())
        .chain(bound.iter().map(|field| (*field).to_owned()))
        .collect::<Vec<_>>()
        .join("\0")
        .into_bytes()
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/* An odd length leaves a one-character slice at the end, which `get` turns
 * into None. */
fn unhex(text: &str) -> Option<Vec<u8>> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Kek, expiry, open, seal, seal_with_nonce};

    const KEK: Kek = [7; 32];
    const OTHER_KEK: Kek = [8; 32];
    const NONCE: [u8; 12] = [1; 12];

    fn sealed() -> String {
        seal_with_nonce(&KEK, &NONCE, 1_900_000_000, &["query", "epoch"], b"secret")
    }

    #[test]
    fn opens_what_it_sealed() {
        assert_eq!(
            open(&KEK, &["query", "epoch"], &sealed()).as_deref(),
            Some(&b"secret"[..])
        );
    }

    #[test]
    fn does_not_hold_the_plaintext() {
        assert!(!sealed().contains("secret"));
    }

    #[test]
    fn refuses_another_key() {
        assert_eq!(open(&OTHER_KEK, &["query", "epoch"], &sealed()), None);
    }

    #[test]
    fn refuses_other_bound_fields() {
        assert_eq!(open(&KEK, &["query", "other epoch"], &sealed()), None);
    }

    #[test]
    fn refuses_bound_fields_that_join_to_the_same_text() {
        /* Fields are separated by NUL, which none can contain, so moving
         * text across a boundary changes the associated data. */
        let sealed = seal_with_nonce(&KEK, &NONCE, 1, &["ab", "c"], b"secret");
        assert_eq!(open(&KEK, &["a", "bc"], &sealed), None);
    }

    #[test]
    fn refuses_an_edited_expiry() {
        let edited = sealed().replace("1900000000", "1999999999");
        assert_ne!(edited, sealed());
        assert_eq!(open(&KEK, &["query", "epoch"], &edited), None);
    }

    #[test]
    fn reads_the_expiry_without_the_key() {
        assert_eq!(expiry(&sealed()), 1_900_000_000);
    }

    #[test]
    fn reads_no_expiry_from_a_damaged_envelope() {
        assert_eq!(expiry("not json"), 0);
        assert_eq!(open(&KEK, &["query", "epoch"], "not json"), None);
    }

    #[test]
    fn reads_hex_back_to_bytes() {
        assert_eq!(super::unhex("00ff7a"), Some(vec![0, 255, 0x7a]));
    }

    #[test]
    fn refuses_hex_of_odd_length() {
        assert_eq!(super::unhex("abc"), None);
    }

    #[test]
    fn draws_a_fresh_nonce_for_each_seal() {
        let first = seal(&KEK, 1, &[], b"secret").unwrap();
        let second = seal(&KEK, 1, &[], b"secret").unwrap();
        assert_ne!(first, second);
        assert_eq!(open(&KEK, &[], &first).as_deref(), Some(&b"secret"[..]));
    }
}
