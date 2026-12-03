//! Versions and their precedence.

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::str::FromStr;
use std::{fmt, iter};

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ParseError;
#[cfg(feature = "serde")]
use crate::deserialize_from_str;

/// A version, such as `1.4.2`, `2026.06.25`, or `2.0.0-rc.1+build.7`.
///
/// The [crate documentation](crate#versions) defines the grammar, the precedence
/// rules, and how equality differs from precedence.
///
/// # Examples
///
/// ```
/// use anyver::Version;
///
/// # fn main() -> Result<(), anyver::ParseError> {
/// let version = Version::parse("2.0.0-rc.1+build.7")?;
/// assert_eq!(version.release(), [2, 0, 0]);
/// assert_eq!(version.prerelease(), Some("rc.1"));
/// assert_eq!(version.build_metadata(), Some("build.7"));
/// assert_eq!(version.to_string(), "2.0.0-rc.1+build.7");
///
/// assert!(version < Version::parse("2.0.0")?);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct Version {
    /// The version as spelled, without surrounding whitespace.
    spelling: String,
    /// The release components, including trailing zeros.
    release: Vec<u64>,
    /// The prerelease identifiers, empty for a release.
    prerelease: Vec<PrereleaseIdentifier>,
}

impl Version {
    /// Parse a version, ignoring surrounding whitespace.
    ///
    /// This is the same as [`str::parse`].
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError`] if `input` does not follow the
    /// [version grammar](crate#versions).
    ///
    /// # Examples
    ///
    /// ```
    /// use anyver::Version;
    ///
    /// # fn main() -> Result<(), anyver::ParseError> {
    /// assert_eq!(Version::parse(" 5.2 ")?.to_string(), "5.2");
    /// assert!(Version::parse("v5.2").is_err());
    /// assert!(Version::parse("5.2-").is_err());
    /// # Ok(())
    /// # }
    /// ```
    pub fn parse(input: &str) -> Result<Self, ParseError> {
        input.parse()
    }

    /// Release components as numbers, including trailing zeros.
    ///
    /// ```
    /// use anyver::Version;
    ///
    /// # fn main() -> Result<(), anyver::ParseError> {
    /// assert_eq!(Version::parse("05.2.0")?.release(), [5, 2, 0]);
    /// assert_eq!(Version::parse("20260625071935")?.release(), [20_260_625_071_935]);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn release(&self) -> &[u64] {
        &self.release
    }

    /// The prerelease as spelled, such as `rc.1` for `2.0.0-rc.1+build.7`.
    ///
    /// ```
    /// use anyver::Version;
    ///
    /// # fn main() -> Result<(), anyver::ParseError> {
    /// assert_eq!(Version::parse("2.0.0-rc.1+build.7")?.prerelease(), Some("rc.1"));
    /// assert_eq!(Version::parse("2.0.0-beta-2")?.prerelease(), Some("beta-2"));
    /// assert_eq!(Version::parse("2.0.0")?.prerelease(), None);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn prerelease(&self) -> Option<&str> {
        split_version(&self.spelling).1
    }

    /// Whether this version has a prerelease, such as `rc.1` in `2.0.0-rc.1`.
    ///
    /// ```
    /// use anyver::Version;
    ///
    /// # fn main() -> Result<(), anyver::ParseError> {
    /// assert!(Version::parse("2.0.0-rc.1")?.is_prerelease());
    /// assert!(!Version::parse("2.0.0+build.7")?.is_prerelease());
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn is_prerelease(&self) -> bool {
        !self.prerelease.is_empty()
    }

    /// The build metadata as spelled, such as `build.7` for `1.0+build.7`.
    ///
    /// Build metadata does not affect precedence or requirement matching.
    ///
    /// ```
    /// use anyver::Version;
    ///
    /// # fn main() -> Result<(), anyver::ParseError> {
    /// assert_eq!(Version::parse("1.0+build.7")?.build_metadata(), Some("build.7"));
    /// assert_eq!(Version::parse("1.0")?.build_metadata(), None);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn build_metadata(&self) -> Option<&str> {
        split_version(&self.spelling).2
    }

    /// Compare two versions by [precedence](crate#precedence), ignoring their
    /// spelling and build metadata.
    ///
    /// Versions with the same precedence, such as `5`, `5.0`, and `5+build.7`, compare
    /// as [`Ordering::Equal`]. [`Ord`] orders such versions by spelling.
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// use anyver::Version;
    ///
    /// # fn main() -> Result<(), anyver::ParseError> {
    /// let five = Version::parse("5")?;
    /// assert_eq!(five.cmp_precedence(&Version::parse("5.0+build.7")?), Ordering::Equal);
    /// assert_eq!(five.cmp_precedence(&Version::parse("5.1-rc.1")?), Ordering::Less);
    /// assert_eq!(five.cmp(&Version::parse("5.0")?), Ordering::Less);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn cmp_precedence(&self, other: &Self) -> Ordering {
        compare_release(&self.release, &other.release).then_with(|| {
            match (self.is_prerelease(), other.is_prerelease()) {
                (false, false) => Ordering::Equal,
                (false, true) => Ordering::Greater,
                (true, false) => Ordering::Less,
                (true, true) => self.prerelease.cmp(&other.prerelease),
            }
        })
    }
}

impl FromStr for Version {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let input = input.trim();
        if input.is_empty() {
            return Err(ParseError::new(input, "version must not be empty"));
        }
        let (release, prerelease, build_metadata) = split_version(input);
        if release.is_empty() {
            return Err(ParseError::new(input, "release must not be empty"));
        }
        let release = release
            .split('.')
            .map(|component| parse_release_component(input, component))
            .collect::<Result<_, _>>()?;
        let prerelease = match prerelease {
            Some(prerelease) => {
                validate_identifiers(input, prerelease, Part::Prerelease)?;
                prerelease
                    .split('.')
                    .map(|identifier| PrereleaseIdentifier::parse(input, identifier))
                    .collect::<Result<_, _>>()?
            }
            None => Vec::new(),
        };
        if let Some(build_metadata) = build_metadata {
            validate_identifiers(input, build_metadata, Part::BuildMetadata)?;
        }
        Ok(Self {
            spelling: input.to_owned(),
            release,
            prerelease,
        })
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.spelling == other.spelling
    }
}

impl Eq for Version {}

impl Hash for Version {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.spelling.hash(state);
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.cmp_precedence(other)
            .then_with(|| self.spelling.cmp(&other.spelling))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.spelling)
    }
}

#[cfg(feature = "serde")]
impl Serialize for Version {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.spelling)
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserialize_from_str(deserializer)
    }
}

/// One prerelease identifier.
///
/// The variant order makes numeric identifiers precede alphanumeric ones.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum PrereleaseIdentifier {
    Numeric(u64),
    Alphanumeric(String),
}

impl PrereleaseIdentifier {
    /// Parse an identifier that has already been checked for valid characters.
    fn parse(input: &str, identifier: &str) -> Result<Self, ParseError> {
        if !identifier.bytes().all(|b| b.is_ascii_digit()) {
            return Ok(Self::Alphanumeric(identifier.to_owned()));
        }
        identifier.parse().map(Self::Numeric).map_err(|_| {
            ParseError::new(input, "numeric prerelease identifiers must fit into a u64")
        })
    }
}

/// Split a version into its release, prerelease, and build metadata.
///
/// The release cannot contain `-` or `+`, and the prerelease cannot contain `+`, so the
/// first `+` starts the build metadata and the first `-` before it starts the prerelease.
fn split_version(version: &str) -> (&str, Option<&str>, Option<&str>) {
    let (version, build_metadata) = match version.split_once('+') {
        Some((version, build_metadata)) => (version, Some(build_metadata)),
        None => (version, None),
    };
    match version.split_once('-') {
        Some((release, prerelease)) => (release, Some(prerelease), build_metadata),
        None => (version, None, build_metadata),
    }
}

/// Parse one release component.
fn parse_release_component(input: &str, component: &str) -> Result<u64, ParseError> {
    if component.is_empty() {
        return Err(ParseError::new(
            input,
            "release components must not be empty",
        ));
    }
    if !component.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ParseError::new(input, "release components must be numeric"));
    }
    component
        .parse()
        .map_err(|_| ParseError::new(input, "release components must fit into a u64"))
}

/// A part of a version that consists of dot-separated identifiers.
#[derive(Clone, Copy)]
enum Part {
    Prerelease,
    BuildMetadata,
}

/// Check that a prerelease or build metadata consists of valid identifiers.
fn validate_identifiers(input: &str, identifiers: &str, part: Part) -> Result<(), ParseError> {
    for identifier in identifiers.split('.') {
        if identifier.is_empty() {
            return Err(ParseError::new(
                input,
                match part {
                    Part::Prerelease => "prerelease identifiers must not be empty",
                    Part::BuildMetadata => "build metadata identifiers must not be empty",
                },
            ));
        }
        if !identifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(ParseError::new(
                input,
                match part {
                    Part::Prerelease => {
                        "prerelease identifiers must consist of ASCII letters, digits, and hyphens"
                    }
                    Part::BuildMetadata => {
                        "build metadata identifiers must consist of ASCII letters, digits, and \
                         hyphens"
                    }
                },
            ));
        }
    }
    Ok(())
}

/// Release components followed by infinitely many zeros.
pub(crate) fn padded(release: &[u64]) -> impl Iterator<Item = u64> + '_ {
    release.iter().copied().chain(iter::repeat(0))
}

/// Compare release components, padding the shorter one with zeros.
pub(crate) fn compare_release(left: &[u64], right: &[u64]) -> Ordering {
    let len = left.len().max(right.len());
    padded(left).take(len).cmp(padded(right).take(len))
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;
    use std::collections::{BTreeSet, HashSet};

    use crate::{ParseError, Version};

    /// Versions of the schemes the grammar covers parse and keep their spelling.
    #[test]
    fn parses_versions_of_common_schemes() {
        for input in [
            "1.4.2",
            "2.0.0-rc.1",
            "1.4.2+build.7",
            "2026.6",
            "2026.06.25",
            "24.04",
            "42",
            "20260625071935",
            "2026.6.25.2",
            "1.0--",
            "1.0-alpha-1+build-2.x",
            "18446744073709551615",
            "1-18446744073709551615",
            "1+18446744073709551616",
        ] {
            assert_eq!(version(input).to_string(), input);
        }
        assert_eq!(version(" 5.2 ").to_string(), "5.2");
    }

    /// Parsing rejects inputs outside the grammar with a message naming the problem.
    #[test]
    fn rejects_invalid_versions() {
        for (input, message) in [
            ("", "version must not be empty"),
            ("-rc.1", "release must not be empty"),
            ("1..2", "release components must not be empty"),
            ("1.", "release components must not be empty"),
            ("1.x", "release components must be numeric"),
            ("v1.2", "release components must be numeric"),
            (
                "18446744073709551616",
                "release components must fit into a u64",
            ),
            ("1-", "prerelease identifiers must not be empty"),
            ("1.0-alpha..1", "prerelease identifiers must not be empty"),
            (
                "1.0-alpha_1",
                "prerelease identifiers must consist of ASCII letters, digits, and hyphens",
            ),
            (
                "1-18446744073709551616",
                "numeric prerelease identifiers must fit into a u64",
            ),
            ("1.0+", "build metadata identifiers must not be empty"),
            (
                "1.0+build..1",
                "build metadata identifiers must not be empty",
            ),
            (
                "1.0+build+1",
                "build metadata identifiers must consist of ASCII letters, digits, and hyphens",
            ),
            ("1:2.27~rc1-3", "release components must be numeric"),
        ] {
            let error = Version::parse(input).err();
            assert_eq!(
                error.as_ref().map(ParseError::message),
                Some(message),
                "{input:?}"
            );
        }
    }

    /// The accessors return the parts of a version as spelled.
    #[test]
    fn returns_version_parts() {
        let parsed = version("05.2.0-rc-1.01+build-2.x");
        assert_eq!(parsed.release(), [5, 2, 0]);
        assert_eq!(parsed.prerelease(), Some("rc-1.01"));
        assert!(parsed.is_prerelease());
        assert_eq!(parsed.build_metadata(), Some("build-2.x"));

        let release = version("5+b");
        assert_eq!(release.prerelease(), None);
        assert!(!release.is_prerelease());
        assert_eq!(release.build_metadata(), Some("b"));
        assert_eq!(version("5").build_metadata(), None);
    }

    /// Precedence follows the four rules of the crate documentation.
    #[test]
    fn orders_versions_by_precedence() {
        let ordered = [
            "0.9",
            "1.0-0",
            "1.0-1",
            "1.0-2",
            "1.0-10",
            "1.0-RC",
            "1.0-alpha",
            "1.0-alpha.1",
            "1.0-alpha.beta",
            "1.0-alpha10",
            "1.0-alpha9",
            "1.0-beta",
            "1.0-beta.2",
            "1.0-beta.11",
            "1.0-rc",
            "1.0-rc.1",
            "1.0",
            "1.0.1",
            "1.1",
            "1.9",
            "1.10",
            "2",
        ];
        for pair in ordered.windows(2) {
            let ordering = version(pair[0]).cmp_precedence(&version(pair[1]));
            assert_eq!(ordering, Ordering::Less, "{} < {}", pair[0], pair[1]);
        }
    }

    /// Trailing zeros, leading zeros, and build metadata do not affect precedence.
    #[test]
    fn ignores_zeros_and_build_metadata_in_precedence() {
        for (left, right) in [
            ("5", "5.0"),
            ("5", "5.0.0"),
            ("05.002", "5.2"),
            ("1.0-01", "1.0-1"),
            ("1.0-alpha.01", "1.0-alpha.1"),
            ("1.0+build.7", "1.0"),
            ("1.0+build.7", "1.0+build.8"),
        ] {
            let ordering = version(left).cmp_precedence(&version(right));
            assert_eq!(ordering, Ordering::Equal, "{left} = {right}");
        }
        // Leading zeros of alphanumeric identifiers are significant.
        assert!(version("1-01a").cmp_precedence(&version("1-1a")).is_lt());
    }

    /// Equality and hashing compare spelling, and `Ord` breaks precedence ties by it.
    #[test]
    fn compares_identity_by_spelling() {
        assert_eq!(version("5.0"), version(" 5.0 "));
        for (left, right) in [("5", "5.0"), ("05", "5"), ("1+b.7", "1+b.8")] {
            assert_ne!(version(left), version(right), "{left} != {right}");
        }

        let spellings = ["1.0+build.7", "1.0", "1", "1.0-rc.1", "0.9", "1.0+build.7"];
        let hashed: HashSet<Version> = spellings.into_iter().map(version).collect();
        assert_eq!(hashed.len(), 5);
        let sorted: BTreeSet<Version> = spellings.into_iter().map(version).collect();
        let sorted: Vec<String> = sorted.iter().map(ToString::to_string).collect();
        assert_eq!(sorted, ["0.9", "1.0-rc.1", "1", "1.0", "1.0+build.7"]);
    }

    /// Parse errors display their input and message.
    #[test]
    fn displays_parse_errors() {
        let error = Version::parse("1.x").err().map(|e| e.to_string());
        assert_eq!(
            error.as_deref(),
            Some(r#"error parsing "1.x": release components must be numeric"#)
        );
    }

    fn version(input: &str) -> Version {
        Version::parse(input).expect("input must be a valid version")
    }
}
