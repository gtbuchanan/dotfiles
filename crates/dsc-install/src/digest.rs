//! The digest a download is checked against.

use crate::error::Error;
use sha2::{Digest as _, Sha256, Sha512};

/// An expected digest, as lowercase hex, named by its algorithm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Digest {
    Sha256(String),
    Sha512(String),
}

impl Digest {
    /// Whether `bytes` hash to this digest.
    ///
    /// # Errors
    ///
    /// When they don't, naming the digest they have.
    pub fn check(&self, bytes: &[u8]) -> Result<(), Error> {
        let (algorithm, expected, actual) = match self {
            Digest::Sha256(expected) => ("sha256", expected, hex::encode(Sha256::digest(bytes))),
            Digest::Sha512(expected) => ("sha512", expected, hex::encode(Sha512::digest(bytes))),
        };
        if actual == *expected {
            Ok(())
        } else {
            Err(Error::DigestMismatch {
                algorithm,
                actual,
                expected: expected.clone(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Digest;
    use crate::error::Error;

    /* Digests of the bytes "abc", from FIPS 180-2's examples. */
    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const ABC_SHA512: &str = "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f";

    #[test]
    fn accepts_bytes_with_the_sha256() {
        assert!(matches!(
            Digest::Sha256(ABC_SHA256.to_owned()).check(b"abc"),
            Ok(())
        ));
    }

    #[test]
    fn accepts_bytes_with_the_sha512() {
        assert!(matches!(
            Digest::Sha512(ABC_SHA512.to_owned()).check(b"abc"),
            Ok(())
        ));
    }

    #[test]
    fn refuses_bytes_with_another_sha256() {
        assert!(matches!(
            Digest::Sha256(ABC_SHA256.to_owned()).check(b"abd"),
            Err(Error::DigestMismatch { algorithm: "sha256", actual, expected })
                if actual == "a52d159f262b2c6ddb724a61840befc36eb30c88877a4030b65cbe86298449c9"
                    && expected == ABC_SHA256
        ));
    }

    #[test]
    fn refuses_bytes_with_another_sha512() {
        assert!(matches!(
            Digest::Sha512(ABC_SHA512.to_owned()).check(b"abd"),
            Err(Error::DigestMismatch { algorithm: "sha512", expected, .. }) if expected == ABC_SHA512
        ));
    }
}
