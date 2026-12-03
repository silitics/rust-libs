#![cfg_attr(docsrs, feature(doc_cfg))]
//! Compute, parse, and display cryptographic hash digests.
//!
//! A [`HashDigest`] pairs a digest with the [`HashAlgorithm`] that computed it, so that
//! digests of different algorithms cannot be mixed up. Digests display and parse as
//! `<algorithm>_<hex>`, e.g., `sha256_dffd…`:
//!
//! ```rust
//! # use si_crypto_hashes::{HashAlgorithm, HashDigest};
//! let expected: HashDigest =
//!     "sha256_dffd6021bb2bd5b0af676290809ec3a53191dd81c7f70a4b28688a362182986f"
//!         .parse()
//!         .unwrap();
//! assert_eq!(expected.algorithm(), HashAlgorithm::Sha256);
//!
//! let mut hasher = expected.algorithm().hasher();
//! hasher.update(b"Hello, World!");
//! assert_eq!(hasher.finalize(), expected);
//! ```
//!
//! [`HashDigest`] stores the digest inline and is [`Copy`].
//!
//! # Formats
//!
//! Parsing accepts `<algorithm>_<hex>` and the legacy `<algorithm>:<hex>`, where the
//! algorithm is one of the following:
//!
//! - `sha256`
//! - `sha512_256` or `sha512-256`
//! - `sha512`
//!
//! The underscore form is preferred, as double-clicking selects it as one word in most
//! applications. Parsers before the underscore form only read the legacy form.
//! [`HashDigest::display_legacy`] displays a single digest in the legacy form. The
//! `legacy` feature makes [`Display`](std::fmt::Display) and Serde use the legacy form
//! for all digests, which keeps data written by a program readable by its older versions.
//! Because Cargo unifies features, enabling it in one crate changes the output of every
//! crate in the build, so only applications should enable it.
//!
//! [`HashAlgorithm`] is non-exhaustive, so adding an algorithm is not a breaking change.
//!
//! # Hashing Streams
//!
//! [`Hasher`] implements [`std::io::Write`], and [`HashingReader`] hashes everything read
//! through it:
//!
//! ```rust
//! # use std::io::Read;
//! # use si_crypto_hashes::{HashAlgorithm, HashingReader};
//! let mut reader = HashingReader::new(&b"Hello, World!"[..], HashAlgorithm::Sha256);
//! let mut content = Vec::new();
//! reader.read_to_end(&mut content).unwrap();
//! let digest = reader.finalize();
//! assert_eq!(digest, HashAlgorithm::Sha256.hash(b"Hello, World!"));
//!
//! let mut hasher = HashAlgorithm::Sha256.hasher();
//! std::io::copy(&mut &content[..], &mut hasher).unwrap();
//! assert_eq!(hasher.finalize(), digest);
//! ```
//!
//! # Features
//!
//! - `serde`: Serialize digests as their display strings and algorithms as their
//!   [names](HashAlgorithm::name). All parsers read the names, so they do not depend on
//!   the `legacy` feature.
//! - `legacy`: Display and serialize digests in the legacy form, and display algorithms
//!   by their legacy names.

use std::str::FromStr;

use sha2::Digest;

#[cfg(feature = "serde")]
mod serde;

/// Tests the examples in the README.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;

/// Size of the largest digest of all algorithms.
const MAX_DIGEST_SIZE: usize = 64;

/// Define the data structures for the hash algorithms.
macro_rules! define_hash_algorithms {
    ($($variant:ident, $name:literal, [$($alias:literal),*], $size:literal, $hasher:ty;)*) => {
        /// Cryptographic hash algorithms.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[non_exhaustive]
        pub enum HashAlgorithm {
            $(
                #[doc = concat!("The `", $name, "` algorithm.")]
                $variant,
            )*
        }

        impl HashAlgorithm {
            /// Name of the algorithm.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(
                        Self::$variant => $name,
                    )*
                }
            }

            /// Names that parse as the algorithm, starting with [`name`](Self::name).
            #[must_use]
            pub const fn names(self) -> &'static [&'static str] {
                match self {
                    $(
                        Self::$variant => &[$name $(, $alias)*],
                    )*
                }
            }

            /// Create a fresh hasher.
            pub fn hasher(self) -> Hasher {
                match self {
                    $(
                        Self::$variant => Hasher {
                            algorithm: self,
                            inner: HasherInner::$variant(<$hasher>::new())
                        },
                    )*
                }
            }

            /// Size of the algorithm's digests in bytes.
            #[must_use]
            pub const fn hash_size(self) -> usize {
                match self {
                    $(
                        Self::$variant => $size,
                    )*
                }
            }
        }

        impl FromStr for HashAlgorithm {
            type Err = ParseHashAlgorithmError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $(
                        $name $(| $alias)* => Ok(Self::$variant),
                    )*
                    _ => Err(ParseHashAlgorithmError),
                }
            }
        }

        /// Internal hasher representation.
        #[derive(Debug, Clone)]
        enum HasherInner {
            $(
                $variant($hasher),
            )*
        }

        impl HasherInner {
            /// Update the hash with the given bytes.
            fn update(&mut self, bytes: &[u8]) {
                match self {
                    $(
                        HasherInner::$variant(hasher) => hasher.update(bytes),
                    )*
                }
            }

            /// Finalize the hash.
            fn finalize(self, algorithm: HashAlgorithm) -> HashDigest {
                match self {
                    $(
                        HasherInner::$variant(hasher) => {
                            HashDigest::copy_from(algorithm, hasher.finalize().as_slice())
                        }
                    )*
                }
            }
        }
    };
}

define_hash_algorithms! {
    Sha256, "sha256", [], 32, sha2::Sha256;
    Sha512_256, "sha512_256", ["sha512-256"], 32, sha2::Sha512_256;
    Sha512, "sha512", [], 64, sha2::Sha512;
}

impl HashAlgorithm {
    /// Hash the given bytes.
    #[must_use]
    pub fn hash(self, bytes: &[u8]) -> HashDigest {
        let mut hasher = self.hasher();
        hasher.update(bytes);
        hasher.finalize()
    }

    /// Name of the algorithm in the legacy form.
    #[must_use]
    pub const fn legacy_name(self) -> &'static str {
        match self {
            Self::Sha512_256 => "sha512-256",
            _ => self.name(),
        }
    }
}

/// Displays the algorithm's name, or its legacy name in the alternate form (`{:#}`) and
/// with the `legacy` feature.
impl std::fmt::Display for HashAlgorithm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if f.alternate() || cfg!(feature = "legacy") {
            f.write_str(self.legacy_name())
        } else {
            f.write_str(self.name())
        }
    }
}

/// Error parsing a [`HashAlgorithm`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ParseHashAlgorithmError;

impl std::fmt::Display for ParseHashAlgorithmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid hash algorithm")
    }
}

impl std::error::Error for ParseHashAlgorithmError {}

/// Hasher for computing digests.
#[derive(Debug, Clone)]
#[must_use]
pub struct Hasher {
    algorithm: HashAlgorithm,
    inner: HasherInner,
}

impl Hasher {
    /// Algorithm of the hasher.
    #[must_use]
    pub const fn algorithm(&self) -> HashAlgorithm {
        self.algorithm
    }

    /// Update the hasher with the given bytes.
    pub fn update(&mut self, bytes: &[u8]) {
        self.inner.update(bytes);
    }

    /// Finalize the hasher and return the digest.
    #[must_use]
    pub fn finalize(self) -> HashDigest {
        self.inner.finalize(self.algorithm)
    }
}

impl std::io::Write for Hasher {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.update(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Reader that hashes everything read through it.
#[derive(Debug)]
pub struct HashingReader<R> {
    reader: R,
    hasher: Hasher,
}

impl<R> HashingReader<R> {
    /// Hash everything read from `reader` with the given algorithm.
    pub fn new(reader: R, algorithm: HashAlgorithm) -> Self {
        Self {
            reader,
            hasher: algorithm.hasher(),
        }
    }

    /// Underlying reader.
    pub const fn get_ref(&self) -> &R {
        &self.reader
    }

    /// Underlying reader.
    ///
    /// Bytes read directly from the underlying reader are not hashed.
    pub const fn get_mut(&mut self) -> &mut R {
        &mut self.reader
    }

    /// Digest of the bytes read so far.
    #[must_use]
    pub fn finalize(self) -> HashDigest {
        self.hasher.finalize()
    }

    /// Underlying reader and digest of the bytes read so far.
    pub fn into_parts(self) -> (R, HashDigest) {
        (self.reader, self.hasher.finalize())
    }
}

impl<R: std::io::Read> std::io::Read for HashingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.reader.read(buf)?;
        self.hasher.update(&buf[..read]);
        Ok(read)
    }
}

/// Hash digest, tagged with the algorithm that computed it.
///
/// Digests compare and order by algorithm first and bytes second.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HashDigest {
    /// Algorithm used to compute the digest.
    algorithm: HashAlgorithm,
    /// Digest, padded with zeros to the largest digest size.
    bytes: [u8; MAX_DIGEST_SIZE],
}

impl HashDigest {
    /// Create a digest from its algorithm and bytes.
    ///
    /// # Errors
    ///
    /// Returns an error if the number of bytes does not match the algorithm's
    /// [`hash_size`](HashAlgorithm::hash_size).
    pub fn new(algorithm: HashAlgorithm, bytes: &[u8]) -> Result<Self, DigestLengthError> {
        if bytes.len() != algorithm.hash_size() {
            return Err(DigestLengthError {
                expected: algorithm.hash_size(),
                actual: bytes.len(),
            });
        }
        Ok(Self::copy_from(algorithm, bytes))
    }

    /// Create a digest from bytes of the algorithm's size.
    fn copy_from(algorithm: HashAlgorithm, bytes: &[u8]) -> Self {
        let mut digest = Self {
            algorithm,
            bytes: [0; MAX_DIGEST_SIZE],
        };
        digest.bytes[..bytes.len()].copy_from_slice(bytes);
        digest
    }

    /// Algorithm used to compute the digest.
    #[must_use]
    pub const fn algorithm(&self) -> HashAlgorithm {
        self.algorithm
    }

    /// Bytes of the digest.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.algorithm.hash_size()]
    }

    /// Bytes of the digest as lowercase hex.
    #[must_use]
    pub fn to_hex(&self) -> String {
        hex::encode(self.as_bytes())
    }

    /// Display the digest in the legacy form, such as `sha512-256:<hex>`.
    ///
    /// Use this where older parsers must read the digest.
    #[must_use]
    pub fn display_legacy(&self) -> impl std::fmt::Display + '_ {
        LegacyDisplay(self)
    }
}

/// Displays the digest as `<algorithm>_<hex>`, or in the legacy form with the `legacy`
/// feature. Unlike for [`HashAlgorithm`], the alternate form `{:#}` displays the same.
/// Use [`HashDigest::display_legacy`] for the legacy form.
impl std::fmt::Display for HashDigest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if cfg!(feature = "legacy") {
            write!(f, "{}:", self.algorithm.legacy_name())?;
        } else {
            write!(f, "{}_", self.algorithm.name())?;
        }
        write_hex(f, self.as_bytes())
    }
}

impl std::fmt::Debug for HashDigest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("HashDigest")
            .field(&format_args!("{self}"))
            .finish()
    }
}

/// Displays a digest in the legacy form.
struct LegacyDisplay<'digest>(&'digest HashDigest);

impl std::fmt::Display for LegacyDisplay<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:", self.0.algorithm.legacy_name())?;
        write_hex(f, self.0.as_bytes())
    }
}

/// Write `bytes` as lowercase hex without allocating.
fn write_hex(f: &mut std::fmt::Formatter<'_>, bytes: &[u8]) -> std::fmt::Result {
    bytes.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
}

impl AsRef<[u8]> for HashDigest {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl FromStr for HashDigest {
    type Err = ParseHashDigestError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some((algorithm, digest)) = s.rsplit_once([':', '_']) else {
            return Err(ParseHashDigestError(
                "missing delimiter, expected ':' or '_'",
            ));
        };
        let algorithm = HashAlgorithm::from_str(algorithm)
            .map_err(|_| ParseHashDigestError("invalid hash algorithm"))?;
        if digest.len() != 2 * algorithm.hash_size() {
            return Err(ParseHashDigestError("invalid digest size"));
        }
        let mut bytes = [0; MAX_DIGEST_SIZE];
        hex::decode_to_slice(digest, &mut bytes[..algorithm.hash_size()])
            .map_err(|_| ParseHashDigestError("digest is not a hex string"))?;
        Ok(Self { algorithm, bytes })
    }
}

/// Error parsing a [`HashDigest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseHashDigestError(&'static str);

impl std::fmt::Display for ParseHashDigestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for ParseHashDigestError {}

/// Error creating a [`HashDigest`] from bytes of the wrong length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestLengthError {
    expected: usize,
    actual: usize,
}

impl DigestLengthError {
    /// Digest size of the algorithm in bytes.
    #[must_use]
    pub fn expected(&self) -> usize {
        self.expected
    }

    /// Number of bytes given.
    #[must_use]
    pub fn actual(&self) -> usize {
        self.actual
    }
}

impl std::fmt::Display for DigestLengthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "expected a digest of {} bytes, got {} bytes",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for DigestLengthError {}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::str::FromStr;

    use super::{HashAlgorithm, HashDigest, HashingReader};

    /// Verifies the digests of `abc` against the FIPS 180-4 test vectors.
    #[test]
    fn digests_match_known_answers() {
        for (algorithm, expected) in [
            (
                HashAlgorithm::Sha256,
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                HashAlgorithm::Sha512_256,
                "53048e2681941ef99b2e29b76b4c7dabe4c2d0c634fc6d46e0e2f13107e7af23",
            ),
            (
                HashAlgorithm::Sha512,
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                 2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
            ),
        ] {
            let digest = algorithm.hash(b"abc");
            assert_eq!(digest.to_hex(), expected, "{algorithm}");
            assert_eq!(digest.as_bytes().len(), algorithm.hash_size());
            assert_eq!(
                HashDigest::new(algorithm, digest.as_bytes()).expect("sizes match"),
                digest
            );
        }
    }

    /// Verifies that both forms parse and that each form names the algorithm as
    /// documented.
    #[test]
    fn digests_round_trip_through_both_forms() {
        for algorithm in [
            HashAlgorithm::Sha256,
            HashAlgorithm::Sha512_256,
            HashAlgorithm::Sha512,
        ] {
            let digest = algorithm.hash(b"abc");
            let legacy = digest.display_legacy().to_string();
            assert_eq!(
                HashDigest::from_str(&legacy).expect("legacy form parses"),
                digest
            );
            assert_eq!(
                HashDigest::from_str(&digest.to_string()).expect("current form parses"),
                digest
            );
        }
        let digest = HashAlgorithm::Sha512_256.hash(b"abc");
        assert!(
            digest
                .display_legacy()
                .to_string()
                .starts_with("sha512-256:")
        );
        if cfg!(feature = "legacy") {
            assert_eq!(digest.to_string(), digest.display_legacy().to_string());
        } else {
            assert!(digest.to_string().starts_with("sha512_256_"));
        }
    }

    /// Verifies that malformed digests are rejected.
    #[test]
    fn invalid_digests_are_rejected() {
        for invalid in ["sha256", "md5_00", "sha256_zz", "sha256_00"] {
            assert!(HashDigest::from_str(invalid).is_err(), "{invalid}");
        }
        let error = HashDigest::new(HashAlgorithm::Sha256, &[0; 31]).expect_err("sizes differ");
        assert_eq!((error.expected(), error.actual()), (32, 31));
        assert_eq!(
            error.to_string(),
            "expected a digest of 32 bytes, got 31 bytes"
        );
    }

    /// Verifies that digests of different algorithms differ even with equal bytes.
    #[test]
    fn digests_compare_algorithms() {
        let sha256 = HashDigest::new(HashAlgorithm::Sha256, &[0; 32]).expect("sizes match");
        let sha512_256 = HashDigest::new(HashAlgorithm::Sha512_256, &[0; 32]).expect("sizes match");
        assert_ne!(sha256, sha512_256);
        assert!(sha256 < sha512_256);
    }

    /// Verifies that writing to a hasher and reading through a hashing reader produce the
    /// digest of the content.
    #[test]
    fn stream_hashing_matches_one_shot_hashing() {
        let content = b"Hello, World!".repeat(1000);
        let expected = HashAlgorithm::Sha512.hash(&content);
        let mut hasher = HashAlgorithm::Sha512.hasher();
        for chunk in content.chunks(7) {
            hasher.write_all(chunk).expect("hashers never fail");
        }
        assert_eq!(hasher.finalize(), expected);
        let mut reader = HashingReader::new(&content[..], HashAlgorithm::Sha512);
        std::io::copy(&mut reader, &mut std::io::sink()).expect("slices never fail");
        let (rest, digest) = reader.into_parts();
        assert_eq!(rest, b"");
        assert_eq!(digest, expected);
        let mut partial = HashingReader::new(&content[..], HashAlgorithm::Sha512);
        partial
            .read_exact(&mut [0; 13])
            .expect("content is long enough");
        assert_eq!(partial.get_ref().len(), content.len() - 13);
        assert_eq!(
            partial.finalize(),
            HashAlgorithm::Sha512.hash(b"Hello, World!")
        );
    }

    /// Verifies that digests serialize as their display strings, algorithms as their
    /// names, and that both deserialize from all forms.
    #[cfg(feature = "serde")]
    #[test]
    fn serde_uses_the_display_strings() {
        let digest = HashAlgorithm::Sha512_256.hash(b"abc");
        let json = serde_json::to_string(&digest).expect("digests serialize");
        assert_eq!(json, format!("\"{digest}\""));
        assert_eq!(
            serde_json::from_str::<HashDigest>(&json).expect("digests deserialize"),
            digest
        );
        let legacy = format!("\"{}\"", digest.display_legacy());
        assert_eq!(
            serde_json::from_str::<HashDigest>(&legacy).expect("legacy digests deserialize"),
            digest
        );
        assert_eq!(
            serde_json::to_string(&HashAlgorithm::Sha512_256).expect("algorithms serialize"),
            "\"sha512_256\""
        );
        assert_eq!(
            serde_json::from_str::<HashAlgorithm>("\"sha512-256\"").expect("aliases deserialize"),
            HashAlgorithm::Sha512_256
        );
        assert!(serde_json::from_str::<HashDigest>("\"sha256_00\"").is_err());
    }

    /// Verifies that the alternate form displays the legacy algorithm name.
    #[test]
    fn algorithms_display_their_names() {
        assert_eq!(
            HashAlgorithm::Sha512_256.to_string(),
            if cfg!(feature = "legacy") {
                "sha512-256"
            } else {
                "sha512_256"
            }
        );
        assert_eq!(format!("{:#}", HashAlgorithm::Sha512_256), "sha512-256");
        assert_eq!(format!("{:#}", HashAlgorithm::Sha256), "sha256");
        let digest = HashAlgorithm::Sha512_256.hash(b"abc");
        assert_eq!(format!("{digest:#}"), digest.to_string());
        assert_eq!(format!("{digest:?}"), format!("HashDigest({digest})"));
    }
}
