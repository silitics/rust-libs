//! Version requirements and their comparators.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[cfg(feature = "serde")]
use crate::deserialize_from_str;
use crate::version::{compare_release, padded};
use crate::{ParseError, Version};

/// A version requirement, such as `>=2.20,<3`, `3.*`, or `*`.
///
/// A requirement matches a version if all of its [`Comparator`]s match it. The
/// [crate documentation](crate#requirements) defines the syntax and how each
/// comparator matches.
///
/// [`Display`](std::fmt::Display) writes a requirement in a normalized form: without
/// whitespace, with `==` for `=` and for comparators without an operator, and as `*`
/// for [`VersionReq::any`]. It keeps the order of the comparators and the spelling of
/// their versions.
///
/// # Examples
///
/// ```
/// use anyver::{Version, VersionReq};
///
/// # fn main() -> Result<(), anyver::ParseError> {
/// let requirement = VersionReq::parse(" >= 2.20 , < 3 ")?;
/// assert!(requirement.matches(&Version::parse("2.27.0")?));
/// assert!(!requirement.matches(&Version::parse("3.0-rc.1")?));
/// assert_eq!(requirement.to_string(), ">=2.20,<3");
///
/// assert_eq!(VersionReq::parse("5.2")?.to_string(), "==5.2");
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct VersionReq {
    comparators: Vec<Comparator>,
}

impl VersionReq {
    /// A requirement matching every version, written as `*`.
    ///
    /// ```
    /// use anyver::{Version, VersionReq};
    ///
    /// # fn main() -> Result<(), anyver::ParseError> {
    /// assert_eq!(VersionReq::parse("*")?, VersionReq::any());
    /// assert!(VersionReq::any().matches(&Version::parse("0.1-alpha")?));
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn any() -> Self {
        Self::default()
    }

    /// Parse a version requirement, ignoring whitespace around comparators.
    ///
    /// This is the same as [`str::parse`].
    ///
    /// # Errors
    ///
    /// Returns a [`ParseError`] if `input` is neither `*` nor a comma-separated list
    /// of [comparators](crate#requirements).
    ///
    /// # Examples
    ///
    /// ```
    /// use anyver::VersionReq;
    ///
    /// assert!(VersionReq::parse(">=3,<4").is_ok());
    /// assert!(VersionReq::parse(">=3,").is_err());
    /// assert!(VersionReq::parse("^3").is_err());
    /// assert!(VersionReq::parse("*,<4").is_err());
    /// ```
    pub fn parse(input: &str) -> Result<Self, ParseError> {
        input.parse()
    }

    /// The comparators of this requirement, in the order they were written.
    ///
    /// ```
    /// use anyver::{Comparator, Operator, VersionReq};
    ///
    /// # fn main() -> Result<(), anyver::ParseError> {
    /// let requirement = VersionReq::parse(">=3,<4")?;
    /// let operators: Vec<Operator> = requirement.comparators().iter().map(Comparator::op).collect();
    /// assert_eq!(operators, [Operator::GreaterEq, Operator::Less]);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn comparators(&self) -> &[Comparator] {
        &self.comparators
    }

    /// Whether this is the requirement `*`, which has no comparators.
    ///
    /// A requirement such as `>=0` also matches every version, but is not `*`.
    #[must_use]
    pub fn is_any(&self) -> bool {
        self.comparators.is_empty()
    }

    /// Whether all comparators of this requirement match `version`.
    #[must_use]
    pub fn matches(&self, version: &Version) -> bool {
        self.comparators
            .iter()
            .all(|comparator| comparator.matches(version))
    }
}

/// Collects comparators into a requirement that matches if all of them match.
///
/// Collecting no comparators gives [`VersionReq::any`].
///
/// ```
/// use anyver::{Comparator, Operator, Version, VersionReq};
///
/// # fn main() -> Result<(), anyver::ParseError> {
/// let requirement: VersionReq = [
///     Comparator::new(Operator::GreaterEq, Version::parse("2.20")?),
///     Comparator::new(Operator::Less, Version::parse("3")?),
/// ]
/// .into_iter()
/// .collect();
/// assert_eq!(requirement.to_string(), ">=2.20,<3");
/// # Ok(())
/// # }
/// ```
impl FromIterator<Comparator> for VersionReq {
    fn from_iter<I: IntoIterator<Item = Comparator>>(iter: I) -> Self {
        Self {
            comparators: iter.into_iter().collect(),
        }
    }
}

/// A requirement with a single comparator.
impl From<Comparator> for VersionReq {
    fn from(comparator: Comparator) -> Self {
        Self {
            comparators: vec![comparator],
        }
    }
}

impl FromStr for VersionReq {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let input = input.trim();
        if input == "*" {
            return Ok(Self::any());
        }
        if input.is_empty() {
            return Err(ParseError::new(input, "requirement must not be empty"));
        }
        input
            .split(',')
            .map(|comparator| {
                let comparator = comparator.trim();
                if comparator.is_empty() {
                    return Err(ParseError::new(input, "comparators must not be empty"));
                }
                comparator.parse()
            })
            .collect()
    }
}

impl fmt::Display for VersionReq {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.comparators.is_empty() {
            return f.write_str("*");
        }
        for (idx, comparator) in self.comparators.iter().enumerate() {
            if idx > 0 {
                f.write_str(",")?;
            }
            write!(f, "{comparator}")?;
        }
        Ok(())
    }
}

#[cfg(feature = "serde")]
impl Serialize for VersionReq {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for VersionReq {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserialize_from_str(deserializer)
    }
}

/// One comparison of a [`VersionReq`], such as `>=3`, `<4-rc.2`, or `!=3.*`.
///
/// The [crate documentation](crate#lines) defines how comparators match versions.
/// Comparators come from parsing or from [`Comparator::new`] and
/// [`Comparator::wildcard`], which accept the same comparators as the parser.
///
/// # Examples
///
/// ```
/// use anyver::{Comparator, Operator, Version};
///
/// # fn main() -> Result<(), anyver::ParseError> {
/// let at_least_3 = Comparator::new(Operator::GreaterEq, Version::parse("3")?);
/// assert!(at_least_3.matches(&Version::parse("3.0-rc.1")?));
/// assert_eq!(at_least_3.to_string(), ">=3");
///
/// let not_line_3: Comparator = "!=3.*".parse()?;
/// assert_eq!(not_line_3.op(), Operator::NotEqual);
/// assert!(not_line_3.is_wildcard());
/// assert!(!not_line_3.matches(&Version::parse("3.2")?));
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Comparator {
    op: Operator,
    version: Version,
    wildcard: bool,
}

impl Comparator {
    /// A comparator comparing with `version`, such as `>=3` or `<4-rc.2`.
    #[must_use]
    pub fn new(op: Operator, version: Version) -> Self {
        Self {
            op,
            version,
            wildcard: false,
        }
    }

    /// A wildcard comparator for the line of `version`, such as `3.*` or `!=3.*`.
    ///
    /// Returns `None` unless `op` is [`Operator::Equal`] or [`Operator::NotEqual`]
    /// and `version` has neither a prerelease nor build metadata.
    ///
    /// ```
    /// use anyver::{Comparator, Operator, Version};
    ///
    /// # fn main() -> Result<(), anyver::ParseError> {
    /// let line = Comparator::wildcard(Operator::Equal, Version::parse("2026.6")?);
    /// assert_eq!(line.map(|c| c.to_string()).as_deref(), Some("==2026.6.*"));
    /// assert!(Comparator::wildcard(Operator::Greater, Version::parse("3")?).is_none());
    /// assert!(Comparator::wildcard(Operator::Equal, Version::parse("3-rc.1")?).is_none());
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn wildcard(op: Operator, version: Version) -> Option<Self> {
        let valid = matches!(op, Operator::Equal | Operator::NotEqual)
            && !version.is_prerelease()
            && version.build_metadata().is_none();
        valid.then_some(Self {
            op,
            version,
            wildcard: true,
        })
    }

    /// The operator, such as [`Operator::GreaterEq`] for `>=3`.
    #[must_use]
    pub fn op(&self) -> Operator {
        self.op
    }

    /// The version to compare with, such as `3` for `>=3` or `3.*`.
    #[must_use]
    pub fn version(&self) -> &Version {
        &self.version
    }

    /// Whether this comparator refers to the whole line of its version, as in `3.*`.
    #[must_use]
    pub fn is_wildcard(&self) -> bool {
        self.wildcard
    }

    /// Whether this comparator matches `version`, following the
    /// [line rules](crate#lines).
    #[must_use]
    pub fn matches(&self, version: &Version) -> bool {
        if self.wildcard {
            let in_line = self.compare_line(version).is_eq();
            return in_line == (self.op == Operator::Equal);
        }
        let precedence = || version.cmp_precedence(&self.version);
        match (self.op, self.version.is_prerelease()) {
            (Operator::Equal, _) => precedence().is_eq(),
            (Operator::NotEqual, _) => precedence().is_ne(),
            (Operator::Greater, true) => precedence().is_gt(),
            (Operator::GreaterEq, true) => precedence().is_ge(),
            (Operator::Less, true) => precedence().is_lt(),
            (Operator::LessEq, true) => precedence().is_le(),
            (Operator::Greater, false) => self.compare_line(version).is_gt(),
            (Operator::GreaterEq, false) => self.compare_start(version).is_ge(),
            (Operator::Less, false) => self.compare_start(version).is_lt(),
            (Operator::LessEq, false) => self.compare_line(version).is_le(),
        }
    }

    /// Compare `version` with the start of this comparator's line.
    ///
    /// Prereleases count as their release, because the line starts with them.
    fn compare_start(&self, version: &Version) -> Ordering {
        compare_release(version.release(), self.version.release())
    }

    /// Compare `version` with this comparator's line as a whole.
    ///
    /// Only as many release components count as the comparator's version spells.
    fn compare_line(&self, version: &Version) -> Ordering {
        padded(version.release())
            .take(self.version.release().len())
            .cmp(self.version.release().iter().copied())
    }
}

impl FromStr for Comparator {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        const OPERATORS: [(&str, Operator); 7] = [
            (">=", Operator::GreaterEq),
            ("<=", Operator::LessEq),
            ("==", Operator::Equal),
            ("!=", Operator::NotEqual),
            (">", Operator::Greater),
            ("<", Operator::Less),
            ("=", Operator::Equal),
        ];
        let input = input.trim();
        let (op, version) = OPERATORS
            .iter()
            .find_map(|(symbol, op)| input.strip_prefix(symbol).map(|rest| (*op, rest.trim())))
            .unwrap_or((Operator::Equal, input));
        if version.is_empty() {
            return Err(ParseError::new(input, "comparator is missing a version"));
        }
        let Some(version) = version.strip_suffix(".*") else {
            return Ok(Self::new(op, version.parse()?));
        };
        if !matches!(op, Operator::Equal | Operator::NotEqual) {
            return Err(ParseError::new(
                input,
                "wildcards are only allowed with `==` and `!=`",
            ));
        }
        Self::wildcard(op, version.parse()?).ok_or_else(|| {
            ParseError::new(
                input,
                "wildcard versions must not have a prerelease or build metadata",
            )
        })
    }
}

impl fmt::Display for Comparator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.op, self.version)?;
        if self.wildcard {
            f.write_str(".*")?;
        }
        Ok(())
    }
}

#[cfg(feature = "serde")]
impl Serialize for Comparator {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for Comparator {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserialize_from_str(deserializer)
    }
}

/// The operator of a [`Comparator`].
///
/// Each variant describes how it matches for a comparator version without a
/// prerelease. Without a wildcard and with a prerelease version, all operators
/// compare by precedence. The [crate documentation](crate#lines) explains lines.
///
/// New operators may be added in minor releases, so matches on this type need a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Operator {
    /// `==` or `=`: the same precedence, or, with a wildcard, within the line.
    Equal,
    /// `!=`: a different precedence, or, with a wildcard, outside the line.
    NotEqual,
    /// `>`: after the end of the line, so `>3` does not match `3.1`.
    Greater,
    /// `>=`: from the start of the line, so `>=3` matches `3.0-rc.1`.
    GreaterEq,
    /// `<`: before the start of the line, so `<4` does not match `4.0-rc.1`.
    Less,
    /// `<=`: up to the end of the line, so `<=3` matches `3.9`.
    LessEq,
}

impl FromStr for Operator {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let input = input.trim();
        match input {
            "==" | "=" => Ok(Self::Equal),
            "!=" => Ok(Self::NotEqual),
            ">" => Ok(Self::Greater),
            ">=" => Ok(Self::GreaterEq),
            "<" => Ok(Self::Less),
            "<=" => Ok(Self::LessEq),
            _ => Err(ParseError::new(input, "unknown operator")),
        }
    }
}

impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Equal => "==",
            Self::NotEqual => "!=",
            Self::Greater => ">",
            Self::GreaterEq => ">=",
            Self::Less => "<",
            Self::LessEq => "<=",
        })
    }
}

#[cfg(feature = "serde")]
impl Serialize for Operator {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for Operator {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserialize_from_str(deserializer)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use crate::{Comparator, Operator, Version, VersionReq};

    /// Requirements parse with whitespace and display in normalized form.
    #[test]
    fn normalizes_requirements() {
        for (input, display) in [
            (">=2.20,<3", ">=2.20,<3"),
            (" >= 2.20 , < 3 ", ">=2.20,<3"),
            ("= 5", "==5"),
            ("5", "==5"),
            ("3.*", "==3.*"),
            ("!=2026.6.*", "!=2026.6.*"),
            ("*", "*"),
            (" * ", "*"),
        ] {
            assert_eq!(req(input).to_string(), display, "{input:?}");
        }
        assert!(req("*").is_any());
        assert!(!req(">=0").is_any());
    }

    /// Requirement parsing reports the part that failed.
    #[test]
    fn rejects_invalid_requirements() {
        for (input, failing, message) in [
            ("", "", "requirement must not be empty"),
            (">=1,", ">=1,", "comparators must not be empty"),
            (">=1,,<2", ">=1,,<2", "comparators must not be empty"),
            (">=", ">=", "comparator is missing a version"),
            ("*,<2", "*", "release components must be numeric"),
            ("^1.2", "^1.2", "release components must be numeric"),
            ("~1", "~1", "release components must be numeric"),
            (">=3,==x", "x", "release components must be numeric"),
            (
                ">=3.*",
                ">=3.*",
                "wildcards are only allowed with `==` and `!=`",
            ),
            (
                "<3.*",
                "<3.*",
                "wildcards are only allowed with `==` and `!=`",
            ),
            (
                "3-rc.1.*",
                "3-rc.1.*",
                "wildcard versions must not have a prerelease or build metadata",
            ),
            (
                "3+b.*",
                "3+b.*",
                "wildcard versions must not have a prerelease or build metadata",
            ),
            ("3.*.*", "3.*", "release components must be numeric"),
            (".*", "", "version must not be empty"),
        ] {
            let error = VersionReq::parse(input).err();
            assert_eq!(
                error.as_ref().map(|e| (e.input(), e.message())),
                Some((failing, message)),
                "{input:?}"
            );
        }
    }

    /// Every row of the comparator table in the crate documentation holds.
    #[test]
    fn matches_the_documented_comparator_table() {
        assert_matches(&[
            (">=3", "3.0-rc.1", true),
            (">=3", "3.9", true),
            (">=3", "2.9", false),
            ("<4", "3.9", true),
            ("<4", "4.0-rc.1", false),
            (">3", "4.0-rc.1", true),
            (">3", "3.1", false),
            ("<=3", "3.9", true),
            ("<=3", "4.0-rc.1", false),
            ("3.*", "3.0-rc.1", true),
            ("3.*", "3.5.1", true),
            ("3.*", "4.0-rc.1", false),
            ("!=3.*", "4.0", true),
            ("!=3.*", "3.2", false),
            ("==3", "3.0", true),
            ("==3", "3+build.7", true),
            ("==3", "3.0-rc.1", false),
            ("==3", "3.0.1", false),
            ("!=3", "3.0.1", true),
            ("!=3", "3.0", false),
        ]);
    }

    /// A range matches its whole line, including prereleases, but not the next line.
    #[test]
    fn matches_lines_including_prereleases() {
        assert_matches(&[
            (">=3,<4", "3.0-rc.1", true),
            (">=3,<4", "3.5-beta", true),
            (">=3,<4", "3.9.2", true),
            (">=3,<4", "4.0-rc.1", false),
            (">=3,<4", "4-0", false),
            (">=3,<4", "2.9", false),
            (">=2.20,<3", "2.27.0", true),
            (">=2.20,<3", "2.20.0-rc.1", true),
            (">=2.20,<3", "2.19.9", false),
        ]);
    }

    /// Appending zeros narrows the end of a line, but not its start.
    #[test]
    fn respects_the_precision_of_line_ends() {
        assert_matches(&[
            (">3", "3.1", false),
            (">3.0", "3.1", true),
            (">3.0", "3.0.5", false),
            (">3.0.0", "3.0.5", true),
            (">3.0", "3", false),
            ("<=3", "3.0.5", true),
            ("<=3.0", "3.0.5", true),
            ("<=3.0", "3.1", false),
            (">1.2.3", "1.2.3.4", false),
            ("<=1.2.3", "1.2.3.4", true),
        ]);
        for bound in ["3", "3.0", "3.0.0"] {
            assert_matches(&[
                (&format!(">={bound}"), "3-rc.1", true),
                (&format!(">={bound}"), "3.0.0-rc.1", true),
                (&format!("<{bound}"), "3.0-rc.1", false),
                (&format!("<{bound}"), "2.9", true),
            ]);
        }
    }

    /// Comparators whose version has a prerelease compare by precedence.
    #[test]
    fn compares_prerelease_bounds_by_precedence() {
        assert_matches(&[
            (">=3-rc.2", "3-rc.1", false),
            (">=3-rc.2", "3-rc.2", true),
            (">=3-rc.2", "3", true),
            (">=3-rc.2", "4", true),
            (">3-rc.1", "3-rc.2", true),
            ("<4-rc.2", "4-rc.1", true),
            ("<4-rc.2", "4-rc.2", false),
            ("<4-rc.2", "4", false),
            ("<=4-rc.1", "4-rc.2", false),
            ("==1.0-rc.1", "1-rc.01", true),
            ("!=1.0-rc.1", "1.0-rc.2", true),
        ]);
    }

    /// Wildcards match a line of any precision and combine with other comparators.
    #[test]
    fn matches_wildcards() {
        assert_matches(&[
            ("3.*", "3", true),
            ("3.*", "2.9", false),
            ("3.0.*", "3", true),
            ("3.0.*", "3.0.9-rc.1", true),
            ("3.0.*", "3.1", false),
            ("2026.6.*", "2026.06.30", true),
            ("2026.6.*", "2026.7.1", false),
            ("3.*,>=3.2", "3.2-rc.1", true),
            ("3.*,>=3.2", "3.1", false),
            (">=5,!=5.1,<6", "5.0", true),
            (">=5,!=5.1,<6", "5.1.0", false),
            (">=5,!=5.1,<6", "5.2", true),
        ]);
    }

    /// Requirements work the same for calendar versions, serials, and timestamps.
    #[test]
    fn matches_other_schemes() {
        assert_matches(&[
            (">=2024.6,<2025", "2024.6.25", true),
            (">=2024.6,<2025", "2024.12", true),
            (">=2024.6,<2025", "2023.12.31", false),
            (">=2024.6,<2025", "2025.1-rc.1", false),
            (">=2024.6.25,<2024.7", "2024.6.25.3", true),
            (">=42", "43", true),
            (">=20260625000000,<20260626000000", "20260625071935", true),
            (">=20260625000000,<20260626000000", "20260626000000", false),
        ]);
    }

    /// `*` matches every version, including prereleases.
    #[test]
    fn any_matches_everything() {
        for input in ["0", "0.1-alpha", "999.999+b"] {
            assert!(VersionReq::any().matches(&version(input)), "{input}");
        }
    }

    /// Comparators built directly behave like parsed ones.
    #[test]
    fn builds_comparators_directly() {
        let at_least_3 = Comparator::new(Operator::GreaterEq, version("3"));
        assert_eq!(at_least_3, "  >= 3".parse().expect("comparator must parse"));
        assert_eq!(at_least_3.op(), Operator::GreaterEq);
        assert_eq!(at_least_3.version(), &version("3"));
        assert!(!at_least_3.is_wildcard());

        let line = Comparator::wildcard(Operator::NotEqual, version("3"));
        assert_eq!(line, "!=3.*".parse().ok());
        assert!(Comparator::wildcard(Operator::Equal, version("3")).is_some());
        for (op, input) in [
            (Operator::Greater, "3"),
            (Operator::LessEq, "3"),
            (Operator::Equal, "3-rc.1"),
            (Operator::Equal, "3+b"),
        ] {
            assert!(
                Comparator::wildcard(op, version(input)).is_none(),
                "{op}{input}.*"
            );
        }
    }

    /// Requirements can be collected from comparators.
    #[test]
    fn builds_requirements_from_comparators() {
        let requirement: VersionReq = [
            Comparator::new(Operator::GreaterEq, version("2.20")),
            Comparator::new(Operator::Less, version("3")),
        ]
        .into_iter()
        .collect();
        assert_eq!(requirement, req(">=2.20,<3"));
        assert_eq!(VersionReq::from_iter([]), VersionReq::any());
        let single = VersionReq::from(Comparator::new(Operator::Equal, version("5")));
        assert_eq!(single, req("5"));
    }

    /// Operators parse with surrounding whitespace and display canonically.
    #[test]
    fn parses_and_displays_operators() {
        for (input, op, display) in [
            ("==", Operator::Equal, "=="),
            (" = ", Operator::Equal, "=="),
            ("!=", Operator::NotEqual, "!="),
            (">", Operator::Greater, ">"),
            (">=", Operator::GreaterEq, ">="),
            ("<", Operator::Less, "<"),
            ("<=", Operator::LessEq, "<="),
        ] {
            assert_eq!(input.parse(), Ok(op), "{input:?}");
            assert_eq!(op.to_string(), display);
        }
        let error = " => ".parse::<Operator>().err();
        assert_eq!(
            error.as_ref().map(|e| (e.input(), e.message())),
            Some(("=>", "unknown operator"))
        );
    }

    /// Requirements hash consistently with their equality, so they work as set keys.
    #[test]
    fn hashes_requirements() {
        let requirements: HashSet<VersionReq> = [">=2.20,<3", ">=2.20, <3", "3.*", "==5.2", "5.2"]
            .into_iter()
            .map(req)
            .collect();
        assert_eq!(requirements.len(), 3);
    }

    /// Serialization uses the display form, and deserialization validates it.
    #[cfg(feature = "serde")]
    #[test]
    fn serializes_as_strings() {
        let requirement = serde_json::to_string(&req(" >= 3 , 3.* ")).ok();
        assert_eq!(requirement.as_deref(), Some(r#"">=3,==3.*""#));
        let parsed: Option<Version> = serde_json::from_str(r#""1.0-rc.1""#).ok();
        assert_eq!(parsed, Some(version("1.0-rc.1")));
        let operator: Option<Operator> = serde_json::from_str(r#""<=""#).ok();
        assert_eq!(operator, Some(Operator::LessEq));
        assert!(serde_json::from_str::<Version>(r#""1..2""#).is_err());
        assert!(serde_json::from_str::<VersionReq>(r#""^1""#).is_err());
    }

    /// Assert whether each requirement matches each version.
    fn assert_matches(cases: &[(&str, &str, bool)]) {
        for &(requirement, candidate, expected) in cases {
            let actual = req(requirement).matches(&version(candidate));
            assert_eq!(actual, expected, "{requirement} against {candidate}");
        }
    }

    fn version(input: &str) -> Version {
        Version::parse(input).expect("input must be a valid version")
    }

    fn req(input: &str) -> VersionReq {
        VersionReq::parse(input).expect("input must be a valid version requirement")
    }
}
