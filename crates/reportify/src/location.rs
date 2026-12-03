//! Source locations captured alongside reports and annotations.

use std::borrow::Cow;
use std::fmt::Display;
use std::panic::Location;

/// Source location captured when a report or annotation is created.
///
/// Borrows its file path from [`Location::caller`], which hands out a `'static`
/// reference, so capturing a location does not allocate. A panic hook's own
/// [`Location`] is only borrowed for the duration of the hook call, so a location
/// captured from it owns its file path.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SourceLocation {
    /// File path.
    pub file: Cow<'static, str>,
    /// One-based line number.
    pub line: u32,
    /// One-based column number.
    pub column: u32,
}

impl SourceLocation {
    /// Capture the location of the caller.
    #[track_caller]
    #[must_use]
    pub fn caller() -> Self {
        let location = Location::caller();
        Self {
            file: Cow::Borrowed(location.file()),
            line: location.line(),
            column: location.column(),
        }
    }

    pub(crate) fn from_std(location: &Location<'_>) -> Self {
        Self {
            file: Cow::Owned(location.file().to_owned()),
            line: location.line(),
            column: location.column(),
        }
    }
}

impl Display for SourceLocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.column)
    }
}
