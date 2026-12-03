//! The [`Error`] and [`Whatever`] traits.

use std::error::Error as StdError;
use std::fmt::{Debug, Display};

/// Abstraction for types that can be carried by a [`Report`](crate::Report).
///
/// Implemented automatically for any [`std::error::Error`] that is `Send` and `Sync`.
/// Requiring both lets reports cross threads and convert into
/// `Box<dyn std::error::Error + Send + Sync>`. Implement it directly for
/// types that are not [`std::error::Error`]s but should still be reportable (e.g., simple
/// marker types created with [`new_whatever_type!`](crate::new_whatever_type)).
///
/// It shares its name with [`std::error::Error`], so a glob import of `reportify::*`
/// shadows the standard trait. Import the items you need by name instead.
pub trait Error: 'static + Send + Sync + Debug {
    /// A freeform description of this error.
    ///
    /// Returning `None` is expected and normal: a report's message usually comes from an
    /// explicit annotation (added via [`Report::message`](crate::Report::message) or
    /// [`ResultExt::whatever`](crate::ResultExt::whatever)) rather than from the error
    /// type itself.
    fn message(&self) -> Option<&dyn Display>;

    /// Stable, machine-readable code identifying this error.
    fn code(&self) -> Option<&'static str> {
        None
    }

    /// Name of this error type, for diagnostics.
    ///
    /// Defaults to [`std::any::type_name`], whose output may change between compiler
    /// versions. Use [`Error::code`] to identify errors programmatically.
    fn type_name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }

    /// The lower-level error this error wraps, if any.
    ///
    /// Reports render and export this chain of sources below the error. Implemented
    /// through [`std::error::Error::source`] for standard errors. Named differently from
    /// it, so that calls stay unambiguous when both traits are in scope.
    fn source_error(&self) -> Option<&(dyn StdError + 'static)> {
        None
    }

    /// This error as a standard error, if it is one.
    ///
    /// Lets an [`ErasedReport`](crate::ErasedReport) expose the error itself as its
    /// source when a message annotation hides the error's own message. Implemented for
    /// standard errors, and of no use for other types.
    #[doc(hidden)]
    fn as_std_error(&self) -> Option<&(dyn StdError + 'static)> {
        None
    }
}

impl<E> Error for E
where
    E: StdError + Send + Sync + 'static,
{
    fn message(&self) -> Option<&dyn Display> {
        Some(self)
    }

    fn source_error(&self) -> Option<&(dyn StdError + 'static)> {
        self.source()
    }

    fn as_std_error(&self) -> Option<&(dyn StdError + 'static)> {
        Some(self)
    }
}

/// Error type that opts into one-off, freeform diagnostic reports.
///
/// Types implementing this trait can be constructed from arbitrary other errors, which
/// [`ResultExt::whatever`](crate::ResultExt::whatever) and
/// [`ErrorExt::whatever`](crate::ErrorExt::whatever) rely on. Use
/// [`new_whatever_type!`](crate::new_whatever_type) to define one.
///
/// A `Whatever` type never carries its own message. Callers must always describe what
/// failed at the call site, e.g., via `.whatever("unable to read configuration")`,
/// instead of relying on a generic, type-level placeholder.
pub trait Whatever: Error + Sized {
    /// Construct the boundary error for a freeform diagnostic.
    fn new() -> Self;

    /// Construct the boundary error from another error.
    ///
    /// The default implementation ignores the source error; override it to inspect the
    /// source (e.g., to pick a different variant based on its type).
    fn from_error<E>(error: &E) -> Self
    where
        E: Error,
    {
        let _ = error;
        Self::new()
    }
}
