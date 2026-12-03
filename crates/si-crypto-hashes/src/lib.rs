#![cfg_attr(docsrs, feature(doc_cfg))]
//! Compute, parse, and display cryptographic hash digests.
//!
//! A [`HashDigest`] pairs a digest with the [`HashAlgorithm`] that computed it, so that
//! digests of different algorithms cannot be mixed up. Digests display and parse as
//! `<algorithm>_<hex>`, e.g., `sha256_dffd…`:
//!
//! ```rust
//! # use std::str::FromStr;
//! # use std::sync::Arc;
//! # use si_crypto_hashes::{HashAlgorithm, HashDigest};
//! #
//! let expected = "sha256_dffd6021bb2bd5b0af676290809ec3a53191dd81c7f70a4b28688a362182986f";
//!
//! // Parse the string representation of the expected hash.
//! let digest = HashDigest::<Arc<[u8]>>::from_str(expected).unwrap();
//! assert_eq!(digest.algorithm(), HashAlgorithm::Sha256);
//!
//! // Both the current and the legacy format can be parsed.
//! let legacy = digest.display_legacy().to_string();
//! assert!(legacy.starts_with("sha256:"));
//! assert_eq!(HashDigest::<Arc<[u8]>>::from_str(&legacy).unwrap(), digest);
//!
//! // Compute a digest.
//! let mut hasher = digest.algorithm().hasher();
//! hasher.update(b"Hello, World!");
//! assert_eq!(hasher.finalize(), digest);
//! ```
//!
//! Parsing accepts `<algorithm>_<hex>` and the legacy `<algorithm>:<hex>`, where the
//! algorithm is one of the following:
//!
//! - `sha256`
//! - `sha512_256` or `sha512-256`
//! - `sha512`
//!
//! The underscore form is preferred, as double-clicking selects it as one word in most
//! applications. [`HashAlgorithm`] is non-exhaustive, so adding an algorithm is not a
//! breaking change.
//!
//! # Features
//!
//! This crate supports the following features:
//!
//! - `serde`: Enable serialization and deserialization support using Serde.
//! - `legacy` (deprecated): Make [`Display`](std::fmt::Display) and Serde use the legacy
//!   format. Because Cargo unifies features, enabling it in one crate changes the output
//!   of every crate in the build. Use [`HashDigest::display_legacy`] where the legacy
//!   format is required instead. The feature will be removed in a future release.
//!
//! # Hashing Streams
//!
//! [`Hasher`] implements [`std::io::Write`], and [`HashingReader`] hashes everything read
//! through it:
//!
//! ```rust
//! # use std::io::Read;
//! # use si_crypto_hashes::{HashAlgorithm, HashDigest, HashingReader};
//! let mut reader = HashingReader::new(&b"Hello, World!"[..], HashAlgorithm::Sha256);
//! let mut content = Vec::new();
//! reader.read_to_end(&mut content).unwrap();
//! let digest: HashDigest = reader.finalize();
//! assert_eq!(digest, HashAlgorithm::Sha256.hash(b"Hello, World!"));
//!
//! let mut hasher = HashAlgorithm::Sha256.hasher();
//! std::io::copy(&mut &content[..], &mut hasher).unwrap();
//! assert_eq!(hasher.finalize::<std::sync::Arc<[u8]>>(), digest);
//! ```

use std::str::FromStr;
use std::sync::Arc;

use sha2::Digest;

#[cfg(feature = "serde")]
mod serde;

/// Tests the examples in the README.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;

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

            /// Names of the algorithm.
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

            /// Size of the hash.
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
            type Err = InvalidAlgorithmError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $(
                        $name $(| $alias)* => Ok(Self::$variant),
                    )*
                    _ => Err(InvalidAlgorithmError),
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
            #[must_use]
            fn finalize<D>(self) -> D
            where
                D: for<'slice> From<&'slice [u8]>
            {
                match self {
                    $(
                        HasherInner::$variant(hasher) => hasher.finalize().as_slice().into(),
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
    pub fn hash<D>(self, bytes: &[u8]) -> HashDigest<D>
    where
        D: for<'slice> From<&'slice [u8]>,
    {
        let mut hasher = self.hasher();
        hasher.update(bytes);
        hasher.finalize()
    }
}

impl HashAlgorithm {
    /// Name of the algorithm in the legacy format.
    #[must_use]
    pub const fn legacy_name(self) -> &'static str {
        match self {
            Self::Sha512_256 => "sha512-256",
            _ => self.name(),
        }
    }
}

/// Displays the algorithm's name, or its legacy name in the alternate form (`{:#}`).
impl std::fmt::Display for HashAlgorithm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if f.alternate() || cfg!(feature = "legacy") {
            f.write_str(self.legacy_name())
        } else {
            f.write_str(self.name())
        }
    }
}

/// Invalid hash algorithm error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidAlgorithmError;

impl std::fmt::Display for InvalidAlgorithmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid hash algorithm")
    }
}

impl std::error::Error for InvalidAlgorithmError {}

/// Hasher for computing hashes.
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
    pub fn finalize<D>(self) -> HashDigest<D>
    where
        D: for<'slice> From<&'slice [u8]>,
    {
        HashDigest {
            algorithm: self.algorithm,
            raw: self.inner.finalize(),
        }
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

    /// Digest of the bytes read so far.
    #[must_use]
    pub fn finalize<D>(self) -> HashDigest<D>
    where
        D: for<'slice> From<&'slice [u8]>,
    {
        self.hasher.finalize()
    }

    /// Underlying reader and digest of the bytes read so far.
    pub fn into_parts<D>(self) -> (R, HashDigest<D>)
    where
        D: for<'slice> From<&'slice [u8]>,
    {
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
/// The raw digest is stored as `D`, which is `Arc<[u8]>` by default. Computing a digest
/// needs `D: From<&[u8]>` and parsing one needs `D: From<Vec<u8>>`. `Arc<[u8]>`,
/// `Box<[u8]>`, and `Vec<u8>` support both.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HashDigest<D = Arc<[u8]>> {
    /// Algorithm used to compute the digest.
    algorithm: HashAlgorithm,
    /// Raw digest.
    raw: D,
}

impl<D> HashDigest<D>
where
    D: AsRef<[u8]>,
{
    /// Create [`HashDigest`] from the provided algorithm and raw digest.
    ///
    /// # Errors
    ///
    /// Returns an error if the length of the raw digest does not match the expected size
    /// for the algorithm.
    pub fn new(algorithm: HashAlgorithm, raw: D) -> Result<Self, InvalidDigestError> {
        if raw.as_ref().len() != algorithm.hash_size() {
            return Err(InvalidDigestError("invalid digest size"));
        }
        Ok(Self { algorithm, raw })
    }

    /// Create [`HashDigest`] from the provided algorithm and raw digest without checking
    /// the digest's length.
    #[deprecated(
        since = "0.1.3",
        note = "a digest of the wrong length is invalid; use `HashDigest::new`"
    )]
    pub const fn new_unchecked(algorithm: HashAlgorithm, raw: D) -> Self {
        Self { algorithm, raw }
    }

    /// Algorithm used to compute the digest.
    pub const fn algorithm(&self) -> HashAlgorithm {
        self.algorithm
    }

    /// Raw digest.
    pub fn raw(&self) -> &[u8] {
        self.raw.as_ref()
    }

    /// Convert the raw digest to a hex string.
    pub fn raw_hex_string(&self) -> String {
        hex::encode(&self.raw)
    }

    /// Display the digest in the legacy format, such as `sha512-256:<hex>`.
    ///
    /// Use this where older parsers must read the digest.
    pub fn display_legacy(&self) -> impl std::fmt::Display + '_ {
        LegacyDisplay(self)
    }

    /// Convert the digest back to its raw representation.
    pub fn into_inner(self) -> D {
        self.raw
    }
}

/// Displays the digest as `<algorithm>_<hex>`, or in the legacy format with the
/// deprecated `legacy` feature. Unlike for [`HashAlgorithm`], the alternate form `{:#}`
/// displays the same. Use [`HashDigest::display_legacy`] for the legacy format.
impl<D> std::fmt::Display for HashDigest<D>
where
    D: AsRef<[u8]>,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if cfg!(feature = "legacy") {
            write!(f, "{}:", self.algorithm.legacy_name())?;
        } else {
            write!(f, "{}_", self.algorithm.name())?;
        }
        write_hex(f, self.raw.as_ref())
    }
}

/// Displays a digest in the legacy format.
struct LegacyDisplay<'digest, D>(&'digest HashDigest<D>);

impl<D: AsRef<[u8]>> std::fmt::Display for LegacyDisplay<'_, D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:", self.0.algorithm.legacy_name())?;
        write_hex(f, self.0.raw.as_ref())
    }
}

/// Write `bytes` as lowercase hex without allocating.
fn write_hex(f: &mut std::fmt::Formatter<'_>, bytes: &[u8]) -> std::fmt::Result {
    bytes.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
}

impl<D> AsRef<[u8]> for HashDigest<D>
where
    D: AsRef<[u8]>,
{
    fn as_ref(&self) -> &[u8] {
        self.raw.as_ref()
    }
}

impl<D: From<Vec<u8>>> FromStr for HashDigest<D> {
    type Err = InvalidDigestError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some((algorithm, digest)) = s.rsplit_once([':', '_']) else {
            return Err(InvalidDigestError("missing delimiter, expected ':' or '_'"));
        };
        let algorithm = HashAlgorithm::from_str(algorithm)?;
        if digest.len() != 2 * algorithm.hash_size() {
            return Err(InvalidDigestError("invalid digest size"));
        }
        let Ok(raw) = hex::decode(digest) else {
            return Err(InvalidDigestError("digest is not a hex string"));
        };
        if raw.len() != algorithm.hash_size() {
            return Err(InvalidDigestError("invalid digest size"));
        }
        Ok(Self {
            algorithm,
            raw: raw.into(),
        })
    }
}

/// Invalid hash digest error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidDigestError(pub(crate) &'static str);

impl std::fmt::Display for InvalidDigestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for InvalidDigestError {}

impl From<InvalidAlgorithmError> for InvalidDigestError {
    fn from(_: InvalidAlgorithmError) -> Self {
        InvalidDigestError("invalid hash algorithm")
    }
}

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
            let digest: HashDigest = algorithm.hash(b"abc");
            assert_eq!(digest.raw_hex_string(), expected, "{algorithm}");
        }
    }

    /// Verifies that both formats parse and that each format names the algorithm as
    /// documented.
    #[test]
    fn digests_round_trip_through_both_formats() {
        for algorithm in [
            HashAlgorithm::Sha256,
            HashAlgorithm::Sha512_256,
            HashAlgorithm::Sha512,
        ] {
            let digest: HashDigest = algorithm.hash(b"abc");
            let legacy = digest.display_legacy().to_string();
            assert_eq!(
                HashDigest::from_str(&legacy).expect("legacy format parses"),
                digest
            );
            assert_eq!(
                HashDigest::from_str(&digest.to_string()).expect("current format parses"),
                digest
            );
        }
        let digest: HashDigest = HashAlgorithm::Sha512_256.hash(b"abc");
        assert!(
            digest
                .display_legacy()
                .to_string()
                .starts_with("sha512-256:")
        );
        if !cfg!(feature = "legacy") {
            assert!(digest.to_string().starts_with("sha512_256_"));
        }
    }

    /// Verifies that malformed digests are rejected.
    #[test]
    fn invalid_digests_are_rejected() {
        for invalid in ["sha256", "md5_00", "sha256_zz", "sha256_00"] {
            assert!(
                HashDigest::<Vec<u8>>::from_str(invalid).is_err(),
                "{invalid}"
            );
        }
        assert!(HashDigest::new(HashAlgorithm::Sha256, vec![0; 31]).is_err());
    }

    /// Verifies that writing to a hasher and reading through a hashing reader produce the
    /// digest of the content.
    #[test]
    fn stream_hashing_matches_one_shot_hashing() {
        let content = b"Hello, World!".repeat(1000);
        let expected: HashDigest = HashAlgorithm::Sha512.hash(&content);
        let mut hasher = HashAlgorithm::Sha512.hasher();
        for chunk in content.chunks(7) {
            hasher.write_all(chunk).expect("hashers never fail");
        }
        assert_eq!(hasher.finalize::<std::sync::Arc<[u8]>>(), expected);
        let mut reader = HashingReader::new(&content[..], HashAlgorithm::Sha512);
        std::io::copy(&mut reader, &mut std::io::sink()).expect("slices never fail");
        let (rest, digest) = reader.into_parts::<std::sync::Arc<[u8]>>();
        assert_eq!(rest, b"");
        assert_eq!(digest, expected);
        let mut partial = HashingReader::new(&content[..], HashAlgorithm::Sha512);
        partial
            .read_exact(&mut [0; 13])
            .expect("content is long enough");
        assert_eq!(
            partial.finalize::<std::sync::Arc<[u8]>>(),
            HashAlgorithm::Sha512.hash(b"Hello, World!")
        );
    }

    /// Verifies that digests and algorithms serialize as their display strings and
    /// deserialize from both formats.
    #[cfg(feature = "serde")]
    #[test]
    fn serde_uses_the_string_formats() {
        let digest: HashDigest = HashAlgorithm::Sha512_256.hash(b"abc");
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
        let digest: HashDigest = HashAlgorithm::Sha512_256.hash(b"abc");
        assert_eq!(format!("{digest:#}"), digest.to_string());
    }
}
