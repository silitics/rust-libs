//! Annotations attached to a report's context: the causal narrative and suggestions.

use crate::location::SourceLocation;

/// An entry in a report's narrative.
///
/// Carries only text. Fields always belong to the report's [`Context`](crate::Context) as
/// a whole, never to a specific annotation. See [`Report::field`](crate::Report::field).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Annotation {
    /// Part of the causal narrative: what was being attempted, or what happened.
    Message {
        /// Annotation text.
        text: String,
        /// Where the annotation was added.
        location: SourceLocation,
    },
    /// Forward-looking, actionable advice. Not part of the causal narrative.
    Suggestion {
        /// Annotation text.
        text: String,
        /// Where the annotation was added.
        location: SourceLocation,
    },
}

impl Annotation {
    /// Text of this annotation.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Message { text, .. } | Self::Suggestion { text, .. } => text,
        }
    }

    /// Location where this annotation was added.
    #[must_use]
    pub fn location(&self) -> &SourceLocation {
        match self {
            Self::Message { location, .. } | Self::Suggestion { location, .. } => location,
        }
    }
}

/// The most recent [`Annotation::Message`] text, if any.
///
/// Used as the preferred headline for both rendering and export, in favor of the error's
/// own message, which is usually absent for `Whatever` types. Shared here so the two
/// can't drift apart.
pub(crate) fn headline(annotations: &[Annotation]) -> Option<&str> {
    annotations
        .iter()
        .rev()
        .find_map(|annotation| match annotation {
            Annotation::Message { text, .. } => Some(text.as_str()),
            Annotation::Suggestion { .. } => None,
        })
}

/// Conversion into the text of a message or suggestion.
///
/// Implemented for strings and [`format_args!`], so `report.message("...")` works
/// directly, and for `FnOnce() -> impl IntoText`, so `report.message(|| format!("..."))`
/// works too, without paying for the `format!` unless the text is actually needed:
/// [`Report::message`](crate::Report::message)/
/// [`ResultExt::message`](crate::ResultExt::message) and their suggestion counterparts
/// only call [`IntoText::into_text`] once they already know there is a report to attach
/// it to.
///
/// ```
/// use reportify::{ResultExt, new_whatever_type};
///
/// new_whatever_type! { AppError }
///
/// let path = "/does/not/exist";
/// let report = std::fs::read_to_string(path)
///     .whatever::<AppError>("unable to read configuration")
///     .message(|| format!("looked in {path}")) // Only formatted if reading actually failed.
///     .unwrap_err();
/// assert!(format!("{report}").contains("looked in /does/not/exist"));
/// ```
pub trait IntoText {
    /// Convert `self` into text.
    fn into_text(self) -> String;
}

impl IntoText for &str {
    fn into_text(self) -> String {
        self.to_owned()
    }
}

impl IntoText for String {
    fn into_text(self) -> String {
        self
    }
}

impl IntoText for &String {
    fn into_text(self) -> String {
        self.clone()
    }
}

impl IntoText for std::borrow::Cow<'_, str> {
    fn into_text(self) -> String {
        self.into_owned()
    }
}

impl IntoText for std::fmt::Arguments<'_> {
    fn into_text(self) -> String {
        self.to_string()
    }
}

impl<F, T> IntoText for F
where
    F: FnOnce() -> T,
    T: IntoText,
{
    fn into_text(self) -> String {
        self().into_text()
    }
}
