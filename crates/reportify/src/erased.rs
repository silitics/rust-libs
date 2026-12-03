//! Type-erased reports, used to hold a heterogeneously-typed cause or factors in a
//! [`Context`](crate::Context).

use std::any::Any;
use std::error::Error as StdError;
use std::fmt::{Debug, Display};

use crate::context::Context;
use crate::error::Error;
use crate::render::{self, RenderOptions};
use crate::report::{Inner, Report};

/// Object-safe view of a [`Report<E>`] that hides the concrete error type `E`.
///
/// Rendering and export only ever go through this trait, recursing into
/// [`Context::cause`]/[`Context::factors`]. Neither needs to know the concrete type of
/// any of them. Downcasting back to a concrete error, via [`ErasedReport::error_any`], is
/// an escape hatch for the rare case where a caller wants to inspect a specific one,
/// e.g., checking whether it was a caught panic, not the primary way of consuming them.
pub(crate) trait AnyReport: Send + Sync {
    fn error_type_name(&self) -> &'static str;
    fn error_message(&self) -> Option<&dyn Display>;
    fn error_code(&self) -> Option<&'static str>;
    fn error_source(&self) -> Option<&(dyn StdError + 'static)>;
    fn error_as_std(&self) -> Option<&(dyn StdError + 'static)>;
    fn error_any(&self) -> &dyn Any;
    fn context(&self) -> &Context;
    fn context_mut(&mut self) -> &mut Context;
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send + Sync>;

    /// The error as an erased report, if the error is one, e.g., a report that went
    /// through a standard error boundary and back.
    fn error_as_erased(&self) -> Option<&ErasedReport> {
        let error = self.error_any();
        error.downcast_ref::<ErasedReport>().or_else(|| {
            error
                .downcast_ref::<std::io::Error>()
                .and_then(io_error_as_erased)
        })
    }

    /// The line a rendered report starts with: the most recent message annotation, or
    /// else the error's own message, or else the error's type name.
    fn write_headline(&self, f: &mut dyn std::fmt::Write) -> std::fmt::Result {
        match crate::annotation::headline(self.context().annotations()) {
            Some(headline) => f.write_str(headline),
            None => match self.error_message() {
                Some(message) => write!(f, "{message}"),
                None => f.write_str(self.error_type_name()),
            },
        }
    }

    fn headline(&self) -> String {
        let mut headline = String::new();
        let _ = self.write_headline(&mut headline);
        headline
    }
}

/// Most reports nested in each other, through causes, factors, or sources, that
/// rendering and export follow, so that a long chain cannot overflow the stack.
pub(crate) const MAX_NESTING: usize = 256;

/// Most sources of a standard error that rendering and export follow.
///
/// A standard error can return itself or an earlier error as its source, so following
/// the chain needs a bound.
pub(crate) const MAX_SOURCES: usize = 64;

/// A standard error as an erased report, if it is one or an I/O error wrapping one.
///
/// I/O errors are the most common way for a report to cross a standard error boundary,
/// e.g., when an [`std::io::Read`] implementation fails, and they do not expose the error
/// they wrap as their source.
pub(crate) fn as_erased<'a>(error: &'a (dyn StdError + 'static)) -> Option<&'a ErasedReport> {
    error.downcast_ref::<ErasedReport>().or_else(|| {
        error
            .downcast_ref::<std::io::Error>()
            .and_then(io_error_as_erased)
    })
}

fn io_error_as_erased(error: &std::io::Error) -> Option<&ErasedReport> {
    error.get_ref()?.downcast_ref::<ErasedReport>()
}

impl<E: Error> AnyReport for Inner<E> {
    fn error_type_name(&self) -> &'static str {
        self.error.type_name()
    }

    fn error_message(&self) -> Option<&dyn Display> {
        self.error.message()
    }

    fn error_code(&self) -> Option<&'static str> {
        self.context.code.or_else(|| self.error.code())
    }

    fn error_source(&self) -> Option<&(dyn StdError + 'static)> {
        self.error.source_error()
    }

    fn error_as_std(&self) -> Option<&(dyn StdError + 'static)> {
        self.error.as_std_error()
    }

    fn error_any(&self) -> &dyn Any {
        &self.error
    }

    fn context(&self) -> &Context {
        &self.context
    }

    fn context_mut(&mut self) -> &mut Context {
        &mut self.context
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send + Sync> {
        self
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

    /// Recover the typed report, if its error is an `E`.
    ///
    /// # Errors
    ///
    /// Returns the erased report unchanged if its error is not an `E`.
    #[allow(
        clippy::missing_panics_doc,
        reason = "checking the error's type first makes the downcast infallible"
    )]
    pub fn downcast<E: Error>(self) -> Result<Report<E>, Self> {
        if self.inner.error_any().is::<E>() {
            let inner = self
                .inner
                .into_any()
                .downcast::<Inner<E>>()
                .expect("the error is an `E`, so the report is an `Inner<E>`");
            Ok(Report::from_inner(inner))
        } else {
            Err(self)
        }
    }

    /// Render the report as text, like [`Report::render`].
    #[must_use]
    pub fn render(&self, options: RenderOptions) -> String {
        render::render(self.node(), options)
    }

    /// Export the report for machine consumption, like [`Report::export_with`].
    #[must_use]
    pub fn export_with(
        &self,
        options: crate::export::ExportOptions,
    ) -> crate::export::ExportedReport {
        crate::export::build(self.node(), options)
    }
}

impl ErasedReport {
    /// Detach the report's cause, e.g., to drop a long chain of causes iteratively.
    pub(crate) fn take_cause(&mut self) -> Option<ErasedReport> {
        self.inner.context_mut().cause.take()
    }

    /// The erased report as seen by rendering and export.
    pub(crate) fn node(&self) -> &dyn AnyReport {
        &*self.inner
    }
}

impl Display for ErasedReport {
    /// Display the report's headline, or with `{:#}`, the whole report without colors.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        render::display(self.node(), f)
    }
}

impl Debug for ErasedReport {
    /// Render the report with full detail, like [`Report`]'s [`Debug`] implementation.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&render::render(
            self.node(),
            RenderOptions::default().verbose(),
        ))
    }
}

/// An erased report is a standard error, so it can go where an API expects one.
///
/// Its [`source`](StdError::source) is the report's cause, or else the error itself if a
/// message annotation hides the error's own message, or else the source of its error.
/// With a cause, the error's own sources are visible only when rendering the report.
/// Factors are not sources; they appear when the report is rendered, e.g.,
/// through [`Debug`].
///
/// How much of a report survives a round trip through a standard error depends on the
/// consumer. Rendering finds erased reports among the sources, and inside
/// [`std::io::Error`]s, and renders them in full. Export does the same for the error
/// itself, but exports other sources as messages. Generic source traversal does not reach
/// a report inside an [`std::io::Error`], as an I/O error's source is the source of the
/// error it wraps, not that error.
impl StdError for ErasedReport {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        if let Some(cause) = self.context().cause() {
            return Some(cause);
        }
        // A message annotation as the headline hides the error's own message, so expose
        // the error itself, which continues the chain with its own sources.
        let hidden = crate::annotation::headline(self.context().annotations()).is_some()
            && self.inner.error_message().is_some();
        match self.inner.error_as_std() {
            Some(error) if hidden => Some(error),
            _ => self.inner.error_source(),
        }
    }
}

impl<E: Error> From<Report<E>> for ErasedReport {
    fn from(report: Report<E>) -> Self {
        ErasedReport {
            inner: report.into_inner(),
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
