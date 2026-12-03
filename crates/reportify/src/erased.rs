//! Type-erased reports, used to hold a heterogeneously-typed cause or factors in a
//! [`Context`](crate::Context).

use std::any::Any;
use std::error::Error as StdError;
use std::fmt::{Debug, Display};

use crate::context::Context;
use crate::error::Error;
use crate::render::{self, RenderOptions};
use crate::report::Report;

/// Object-safe view of a [`Report<E>`] that hides the concrete error type `E`.
///
/// Rendering and export only ever go through this trait, recursing into
/// [`Context::cause`]/[`Context::factors`]. Neither needs to know the concrete type of
/// any of them. Downcasting back to a concrete error, via [`ErasedReport::error_any`], is
/// an escape hatch for the rare case where a caller wants to inspect a specific one,
/// e.g., checking whether it was a caught panic, not the primary way of consuming them.
trait AnyReport: Send + Sync {
    fn error_type_name(&self) -> &'static str;
    fn error_message(&self) -> Option<&dyn Display>;
    fn error_code(&self) -> Option<&'static str>;
    fn error_any(&self) -> &dyn Any;
    fn context(&self) -> &Context;
}

impl<E: Error> AnyReport for Report<E> {
    fn error_type_name(&self) -> &'static str {
        self.error().type_name()
    }

    fn error_message(&self) -> Option<&dyn Display> {
        self.error().message()
    }

    fn error_code(&self) -> Option<&'static str> {
        self.error().code()
    }

    fn error_any(&self) -> &dyn Any {
        self.error()
    }

    fn context(&self) -> &Context {
        self.context()
    }
}

/// A [`Report`] with its typed error erased, held as another report's cause or as one of
/// its factors.
pub struct ErasedReport {
    inner: Box<dyn AnyReport>,
}

impl ErasedReport {
    /// Capture a report for `error` and erase its type.
    ///
    /// Shorthand for `Report::new(error).into()`.
    #[track_caller]
    #[must_use]
    pub fn new<E: Error>(error: E) -> Self {
        Report::new(error).into()
    }

    /// Type name of the erased error.
    #[must_use]
    pub fn error_type_name(&self) -> &'static str {
        self.inner.error_type_name()
    }

    /// The erased error's own message, if it has one.
    ///
    /// This is often `None`. `Whatever` types (see
    /// [`new_whatever_type!`](crate::new_whatever_type)) never carry their own message.
    /// For the headline actually shown by rendering or
    /// [`Report::export`](crate::Report::export), prefer [`ErasedReport::context`]'s
    /// narrative, which is what both do.
    #[must_use]
    pub fn error_message(&self) -> Option<&dyn Display> {
        self.inner.error_message()
    }

    /// Stable code of the erased error, if any.
    #[must_use]
    pub fn error_code(&self) -> Option<&'static str> {
        self.inner.error_code()
    }

    /// Downcast the erased error to a concrete type.
    ///
    /// This is an escape hatch, e.g., to check whether a cause was a caught panic with
    /// `cause.downcast_error::<Panicked>()`. Prefer walking [`ErasedReport::context`]
    /// generically wherever possible.
    #[must_use]
    pub fn downcast_error<E: 'static>(&self) -> Option<&E> {
        self.inner.error_any().downcast_ref()
    }

    /// The erased report's context.
    #[must_use]
    pub fn context(&self) -> &Context {
        self.inner.context()
    }
}

impl Display for ErasedReport {
    /// Display the report's headline, the line a rendered report starts with.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match crate::annotation::headline(self.context().annotations()) {
            Some(headline) => f.write_str(headline),
            None => match self.error_message() {
                Some(message) => message.fmt(f),
                None => f.write_str(self.error_type_name()),
            },
        }
    }
}

impl Debug for ErasedReport {
    /// Render the report with full detail, like [`Report`]'s [`Debug`] implementation.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&render::render(
            self.error_type_name(),
            self.error_message(),
            self.error_code(),
            self.context(),
            RenderOptions::default().verbose(),
        ))
    }
}

/// An erased report is a standard error, so it can go where an API expects one.
///
/// Its [`source`](StdError::source) is the report's cause. Factors are not sources;
/// they appear when the report is rendered, e.g., through [`Debug`].
impl StdError for ErasedReport {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.context()
            .cause()
            .map(|cause| cause as &(dyn StdError + 'static))
    }
}

impl<E: Error> From<Report<E>> for ErasedReport {
    fn from(report: Report<E>) -> Self {
        ErasedReport {
            inner: Box::new(report),
        }
    }
}

impl<E: Error> From<Report<E>> for Box<dyn StdError + Send + Sync> {
    fn from(report: Report<E>) -> Self {
        Box::new(ErasedReport::from(report))
    }
}

impl<E: Error> From<Report<E>> for Box<dyn StdError + Send> {
    fn from(report: Report<E>) -> Self {
        Box::new(ErasedReport::from(report))
    }
}

impl<E: Error> From<Report<E>> for Box<dyn StdError> {
    fn from(report: Report<E>) -> Self {
        Box::new(ErasedReport::from(report))
    }
}
