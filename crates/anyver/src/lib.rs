//! Version parsing and requirement matching across versioning schemes.
//!
//! Software in the wild is versioned in many ways. Libraries use [Semantic
//! Versioning], operating system images often use [Calendar Versioning], firmware
//! counts builds, and CI pipelines stamp timestamps. A system that combines
//! components from many sources, such as an embedded Linux device running a system
//! image, apps, and firmware, has to compare all of these versions without knowing
//! in advance which scheme each component follows.
//!
//! `anyver` covers these schemes with one grammar and one order. It parses a version
//! without assuming a scheme, compares versions numerically, and matches them against
//! requirements such as `>=2.20,<3` or `2026.6.*`:
//!
//! ```
//! use anyver::{Version, VersionReq};
//!
//! # fn main() -> Result<(), anyver::ParseError> {
//! let compose: Version = "2.27.0".parse()?;
//! let requirement: VersionReq = ">=2.20,<3".parse()?;
//! assert!(requirement.matches(&compose));
//!
//! // Calendar versions and serial numbers use the same grammar.
//! let image: Version = "2026.06.25".parse()?;
//! assert!(VersionReq::parse("2026.6.*")?.matches(&image));
//! assert!(Version::parse("20260625071935")? > Version::parse("20260624235959")?);
//! # Ok(())
//! # }
//! ```
//!
//! [Semantic Versioning]: https://semver.org
//! [Calendar Versioning]: https://calver.org
//!
//! # Versions
//!
//! A [`Version`] consists of one or more numeric _release components_, an optional
//! _prerelease_, and optional _build metadata_:
//!
//! ```text
//! version    = release [ "-" prerelease ] [ "+" build ]
//! release    = number { "." number }
//! prerelease = identifier { "." identifier }
//! build      = identifier { "." identifier }
//! number     = digit { digit }
//! identifier = ( letter | digit | "-" ) { letter | digit | "-" }
//! ```
//!
//! Release components and numeric prerelease identifiers must fit into a [`u64`].
//! Build metadata identifiers are kept as text, so they have no numeric limit.
//! Letters are ASCII letters. Leading zeros are allowed, and whitespace around a
//! version is ignored. The grammar covers common schemes as they are usually
//! written:
//!
//! | Scheme                  | Examples                                   |
//! | ----------------------- | ------------------------------------------ |
//! | Semantic Versioning     | `1.4.2`, `2.0.0-rc.1`, `1.4.2+build.7`     |
//! | Calendar Versioning     | `2026.6`, `2026.06.25`, `24.04`            |
//! | Serial numbers          | `42`, `1337`                               |
//! | Timestamps              | `20260625071935`                           |
//! | Dates with a revision   | `2026.6.25.2`                              |
//!
//! Versions in other formats must be converted first. For example, a leading `v`,
//! as in `v1.2`, is not part of the grammar. Debian versions use `~` for prereleases
//! and `-` for package revisions. To convert `1:2.27~rc1-3`, for example, replace `~`
//! with `-`, keep the package revision as build metadata, and drop the epoch `1:`,
//! which gives `2.27-rc1+3`. This loses parts of Debian's ordering: precedence ignores
//! build metadata, so package revisions such as `2.27-3` and `2.27-4` compare as equal,
//! and dropping the epoch is only safe if all compared versions share it.
//!
//! ## Precedence
//!
//! Versions are ordered by _precedence_, which follows Semantic Versioning and
//! generalizes it to any number of release components:
//!
//! 1. Release components compare numerically from left to right. Missing components count
//!    as zero, so `5`, `5.0`, and `5.0.0` have the same precedence, and `5.10` follows
//!    `5.9`.
//! 2. With equal release components, a prerelease precedes the release, so `1.0-rc.1`
//!    precedes `1.0`.
//! 3. Two prereleases compare identifier by identifier. Numeric identifiers compare
//!    numerically and precede alphanumeric identifiers, which compare lexicographically
//!    by ASCII code. If one prerelease is a prefix of the other, the shorter one
//!    precedes, so `1.0-alpha` precedes `1.0-alpha.1`.
//! 4. Leading zeros of release components and numeric prerelease identifiers do not
//!    affect precedence, so `05.1-rc.01` and `5.1-rc.1` have the same precedence. Build
//!    metadata does not affect precedence either.
//!
//! ```
//! use anyver::Version;
//!
//! # fn main() -> Result<(), anyver::ParseError> {
//! let ordered = [
//!     "1.0-alpha", "1.0-alpha.1", "1.0-alpha.beta", "1.0-beta", "1.0-beta.2",
//!     "1.0-beta.11", "1.0-rc.1", "1.0", "1.0.1", "1.1", "1.10",
//! ];
//! for pair in ordered.windows(2) {
//!     assert!(Version::parse(pair[0])? < Version::parse(pair[1])?);
//! }
//! # Ok(())
//! # }
//! ```
//!
//! ## Identity
//!
//! A [`Version`] keeps the exact spelling it was parsed from, without surrounding
//! whitespace, and [`Display`] returns it unchanged. Equality and hashing compare
//! this spelling, so `5`, `5.0`, and `5+build.7` are different values, even though
//! they have the same precedence. [`Version::cmp_precedence`] compares by precedence
//! alone. [`Ord`] orders by precedence and breaks ties by spelling, which keeps it
//! consistent with equality. Sorting therefore puts versions in precedence order and
//! keeps every distinct spelling:
//!
//! ```
//! use std::collections::BTreeSet;
//!
//! use anyver::Version;
//!
//! # fn main() -> Result<(), anyver::ParseError> {
//! let versions: BTreeSet<Version> = ["1.0", "0.9", "1", "1.0-rc.1"]
//!     .into_iter()
//!     .map(Version::parse)
//!     .collect::<Result<_, _>>()?;
//! let sorted: Vec<String> = versions.iter().map(ToString::to_string).collect();
//! assert_eq!(sorted, ["0.9", "1.0-rc.1", "1", "1.0"]);
//!
//! let (one, one_zero) = (Version::parse("1")?, Version::parse("1.0")?);
//! assert_ne!(one, one_zero);
//! assert!(one.cmp_precedence(&one_zero).is_eq());
//! # Ok(())
//! # }
//! ```
//!
//! [`Display`]: std::fmt::Display
//!
//! # Requirements
//!
//! A [`VersionReq`] is a comma-separated list of [`Comparator`]s that must all
//! match, such as `>=2.20,<3`. Each comparator pairs an [`Operator`] with a version,
//! as in `>=2.20`. The operators are `==`, `!=`, `>`, `>=`, `<`, and `<=`, and `=` is
//! an alias for `==`. A version without an operator, such as `2.20`, means `==2.20`.
//! The requirement `*` matches every version. Cargo and npm shorthands such as `^`
//! and `~` are not supported, because they presume a scheme. Matching ignores how
//! the matched version is spelled, so `==1` matches `1.0` and `1.0+build.7`.
//!
//! ## Lines
//!
//! Requirements are usually written before the versions they refer to exist. Suppose
//! an app works with version 3 of a runtime and declares `>=3,<4` while version 3 is
//! still in development. Testing the app with the release candidate `3.0-rc.1`
//! should not require changing the declaration. Conversely, `4.0-rc.1` already
//! contains the changes of version 4 and should not satisfy `<4`. Plain precedence
//! gets both cases wrong, because `3.0-rc.1` precedes `3` and `4.0-rc.1` precedes `4`.
//!
//! A comparator's version without a prerelease therefore names a _line_: all versions
//! whose release components, padded with zeros, start with the comparator's release
//! components, including their prereleases. The line `3` contains `3.0-rc.1`, `3`,
//! and `3.5.1`. The line `3.0` contains `3.0-rc.1` and `3.0.5`, but not `3.1`. The
//! ordering operators refer to the start or the end of a line, wildcards to the line
//! as a whole, and `==` and `!=` to precedence:
//!
//! | Comparator | Meaning                          | Example Match       | Example Mismatch    |
//! | ---------- | -------------------------------- | ------------------- | ------------------- |
//! | `>=3`      | From the start of the line `3`   | `3.0-rc.1`, `3.9`   | `2.9`               |
//! | `<4`       | Before the start of the line `4` | `3.9`               | `4.0-rc.1`          |
//! | `>3`       | After the end of the line `3`    | `4.0-rc.1`          | `3.1`               |
//! | `<=3`      | Up to the end of the line `3`    | `3.9`               | `4.0-rc.1`          |
//! | `3.*`      | Within the line `3`              | `3.0-rc.1`, `3.5.1` | `4.0-rc.1`          |
//! | `!=3.*`    | Outside the line `3`             | `4.0`               | `3.2`               |
//! | `==3`      | The same precedence as `3`       | `3.0`, `3+build.7`  | `3.0-rc.1`, `3.0.1` |
//! | `!=3`      | Any other precedence             | `3.0.1`             | `3.0`               |
//!
//! For `>` and `<=`, appending zero release components narrows the line: `>3` does
//! not match `3.1`, but `>3.0` does. For `>=` and `<`, appending zero release
//! components changes nothing, because it does not move where the line starts, so
//! `>=3` and `>=3.0` match the same versions.
//!
//! `==` and `!=` ignore lines and compare precedence, so `==3`, or just `3`, pins
//! version 3 however it is spelled. Wildcards, such as `3.*`, are only allowed with
//! `=`, `==`, and `!=`, and their version must not have a prerelease or build
//! metadata.
//!
//! A comparator whose version has a prerelease compares by precedence. For
//! example, `>=3-rc.2` matches `3-rc.2`, `3`, and every later version, but not
//! `3-rc.1`. `<4-rc.2` matches `4-rc.1`, but not `4-rc.2` or `4`, so it admits early
//! prereleases of the next line:
//!
//! ```
//! use anyver::{Version, VersionReq};
//!
//! # fn main() -> Result<(), anyver::ParseError> {
//! let v = Version::parse;
//!
//! let line = VersionReq::parse(">=3,<4")?;
//! assert!(line.matches(&v("3.0-rc.1")?));
//! assert!(line.matches(&v("3.9.2")?));
//! assert!(!line.matches(&v("4.0-rc.1")?));
//!
//! // `>` and `<=` respect the precision of their version.
//! assert!(!VersionReq::parse(">3")?.matches(&v("3.1")?));
//! assert!(VersionReq::parse(">3.0")?.matches(&v("3.1")?));
//!
//! // Wildcards match a whole line and combine with other comparators.
//! let june = VersionReq::parse("2026.6.*")?;
//! assert!(june.matches(&v("2026.06.30")?));
//! assert!(!june.matches(&v("2026.7.1")?));
//! assert!(VersionReq::parse("3.*,>=3.2")?.matches(&v("3.2-rc.1")?));
//!
//! // Prerelease bounds compare by precedence.
//! let from_rc_2 = VersionReq::parse(">=3-rc.2")?;
//! assert!(from_rc_2.matches(&v("3-rc.2")?) && from_rc_2.matches(&v("3")?));
//! assert!(!from_rc_2.matches(&v("3-rc.1")?));
//! let before_4_rc_2 = VersionReq::parse("<4-rc.2")?;
//! assert!(before_4_rc_2.matches(&v("4-rc.1")?));
//! assert!(!before_4_rc_2.matches(&v("4")?));
//! # Ok(())
//! # }
//! ```
//!
//! # Errors
//!
//! Parsing fails with a [`ParseError`] that names the input and the problem:
//!
//! ```
//! use anyver::{Version, VersionReq};
//!
//! let error = Version::parse("1.x").unwrap_err();
//! assert_eq!(error.input(), "1.x");
//! assert_eq!(error.message(), "release components must be numeric");
//!
//! assert!(VersionReq::parse(">=3.*").is_err());
//! assert!(VersionReq::parse("^1.2").is_err());
//! ```
//!
//! # Serde
//!
//! With the `serde` feature, [`Version`], [`VersionReq`], [`Comparator`], and
//! [`Operator`] serialize as strings. Deserialization applies the same grammar as
//! parsing, so invalid versions are rejected when the surrounding document is read:
//!
//! ```
//! # #[cfg(feature = "serde")]
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use anyver::{Version, VersionReq};
//! use serde::Deserialize;
//!
//! #[derive(Deserialize)]
//! struct Dependency {
//!     id: String,
//!     version: VersionReq,
//! }
//!
//! let dependency: Dependency =
//!     serde_json::from_str(r#"{ "id": "docker.compose", "version": ">=2.20,<3" }"#)?;
//! assert_eq!(dependency.id, "docker.compose");
//! assert!(dependency.version.matches(&Version::parse("2.27.0")?));
//!
//! assert!(serde_json::from_str::<Version>(r#""1..2""#).is_err());
//! # Ok(())
//! # }
//! # #[cfg(not(feature = "serde"))]
//! # fn main() {}
//! ```

#![cfg_attr(docsrs, feature(doc_cfg))]

mod error;
mod requirement;
mod version;

pub use error::ParseError;
pub use requirement::{Comparator, Operator, VersionReq};
pub use version::Version;

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer};

/// Deserialize a value from a string through its [`FromStr`] implementation.
#[cfg(feature = "serde")]
pub(crate) fn deserialize_from_str<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: std::str::FromStr<Err = ParseError>,
{
    let input = String::deserialize(deserializer)?;
    input.parse().map_err(serde::de::Error::custom)
}

/// Tests the examples in the README.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;
