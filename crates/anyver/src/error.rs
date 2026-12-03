//! Errors parsing versions and requirements.

use std::fmt;

/// An error parsing a [`Version`](crate::Version), [`VersionReq`](crate::VersionReq),
/// [`Comparator`](crate::Comparator), or [`Operator`](crate::Operator).
///
/// [`Display`](std::fmt::Display) combines the input and the problem, as in
/// `error parsing "1.x": release components must be numeric`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    input: String,
    message: &'static str,
}

impl ParseError {
    pub(crate) fn new(input: &str, message: &'static str) -> Self {
        Self {
            input: input.to_owned(),
            message,
        }
    }

    /// The input that failed to parse, without surrounding whitespace.
    ///
    /// For a requirement, this is the part that failed where possible: parsing
    /// `>=3,==x` reports the version `x`.
    #[must_use]
    pub fn input(&self) -> &str {
        &self.input
    }

    /// What is wrong with the input, such as `release components must be numeric`.
    #[must_use]
    pub fn message(&self) -> &str {
        self.message
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "error parsing {:?}: {}", self.input, self.message)
    }
}

impl std::error::Error for ParseError {}
