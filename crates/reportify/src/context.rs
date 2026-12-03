//! Everything about a report other than its typed error.

#[cfg(feature = "spantrace")]
use tracing_error::SpanTrace;
#[cfg(feature = "spantrace")]
use tracing_error::SpanTraceStatus;

use std::thread::ThreadId;

use crate::annotation::Annotation;
use crate::backtrace::Backtrace;
use crate::erased::ErasedReport;
use crate::location::SourceLocation;
use crate::value::Field;

/// Everything about a [`Report`](crate::Report) other than its typed error: the
/// narrative, structured fields, where and when it was created, its cause, and its
/// factors.
#[derive(Debug)]
pub struct Context {
    /// Code set on the report, taking precedence over the error's own code.
    pub(crate) code: Option<&'static str>,
    pub(crate) annotations: Vec<Annotation>,
    pub(crate) fields: Vec<Field>,
    pub(crate) location: SourceLocation,
    pub(crate) backtrace: Backtrace,
    /// Thread that captured the backtrace of this report or of the nearest report in its
    /// chain of causes that has one.
    pub(crate) chain_backtrace_thread: Option<ThreadId>,
    #[cfg(feature = "spantrace")]
    pub(crate) spantrace: SpanTrace,
    pub(crate) cause: Option<ErasedReport>,
    pub(crate) factors: Vec<ErasedReport>,
}

impl Drop for Context {
    /// Drop the cause and factors iteratively, as dropping a deeply nested report
    /// recursively could overflow the stack.
    fn drop(&mut self) {
        let mut nested: Vec<ErasedReport> = self.cause.take().into_iter().collect();
        nested.append(&mut self.factors);
        crate::erased::drop_iteratively(nested);
    }
}

impl Context {
    #[track_caller]
    pub(crate) fn capture() -> Self {
        Self::capture_with(Backtrace::capture())
    }

    /// Capture the context of a report escalated from `cause`.
    ///
    /// A report is usually escalated a few frames above where its chain of causes
    /// captured a backtrace, which then already covers the escalation. So a backtrace is
    /// only captured if no report in the chain has one or if the nearest one was captured
    /// on another thread, e.g., for an error returned from a spawned thread.
    #[track_caller]
    pub(crate) fn capture_escalated(cause: &Context) -> Self {
        let covered = cause
            .chain_backtrace_thread
            .is_some_and(|thread| thread == std::thread::current().id());
        let mut context = Self::capture_with(if covered {
            Backtrace::disabled()
        } else {
            Backtrace::capture()
        });
        if context.chain_backtrace_thread.is_none() {
            context.chain_backtrace_thread = cause.chain_backtrace_thread;
        }
        context
    }

    /// An empty context without location, backtrace, or span trace.
    pub(crate) fn empty() -> Self {
        Self {
            code: None,
            annotations: Vec::new(),
            fields: Vec::new(),
            location: SourceLocation {
                file: std::borrow::Cow::Borrowed(""),
                line: 0,
                column: 0,
            },
            backtrace: Backtrace::disabled(),
            chain_backtrace_thread: None,
            #[cfg(feature = "spantrace")]
            spantrace: SpanTrace::new(tracing::Span::none()),
            cause: None,
            factors: Vec::new(),
        }
    }

    #[track_caller]
    fn capture_with(backtrace: Backtrace) -> Self {
        Self {
            code: None,
            annotations: Vec::new(),
            fields: Vec::new(),
            location: SourceLocation::caller(),
            chain_backtrace_thread: crate::context::current_thread_if(&backtrace),
            backtrace,
            #[cfg(feature = "spantrace")]
            spantrace: SpanTrace::capture(),
            cause: None,
            factors: Vec::new(),
        }
    }

    /// Code set on the report with [`Report::code`](crate::Report::code), if any. It
    /// takes precedence over the error's own [`Error::code`](crate::Error::code).
    #[must_use]
    pub fn code(&self) -> Option<&'static str> {
        self.code
    }

    /// The report's narrative: messages and suggestions, in the order they were added.
    #[must_use]
    pub fn annotations(&self) -> &[Annotation] {
        &self.annotations
    }

    /// Structured fields attached to the report.
    #[must_use]
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// Where the report was created.
    #[must_use]
    pub fn location(&self) -> &SourceLocation {
        &self.location
    }

    /// Captured backtrace, if backtraces are enabled (`RUST_LIB_BACKTRACE=1`, or else
    /// `RUST_BACKTRACE=1`).
    ///
    /// An escalated report usually has none, as the backtrace of its chain of causes
    /// already covers the escalation. See [`Report::escalate`](crate::Report::escalate).
    /// Walk the [`cause`](Context::cause)s to find the nearest one.
    #[must_use]
    pub fn backtrace(&self) -> &Backtrace {
        &self.backtrace
    }

    /// Whether a backtrace was actually captured.
    #[must_use]
    pub fn has_backtrace(&self) -> bool {
        self.backtrace.is_captured()
    }

    /// Captured span trace.
    #[cfg(feature = "spantrace")]
    #[must_use]
    pub fn spantrace(&self) -> &SpanTrace {
        &self.spantrace
    }

    /// Whether a span trace was actually captured.
    #[cfg(feature = "spantrace")]
    #[must_use]
    pub fn has_spantrace(&self) -> bool {
        self.spantrace.status() == SpanTraceStatus::CAPTURED
    }

    /// The one report this report was escalated from, if any.
    ///
    /// Only ever set by [`Report::escalate`](crate::Report::escalate). There is no way to
    /// attach a cause to an already-existing report, only to derive a new report from an
    /// old one, so this is never ambiguous about whether the cause was actually
    /// necessary: it always was, since escalating is what produced this report in the
    /// first place.
    #[must_use]
    pub fn cause(&self) -> Option<&ErasedReport> {
        self.cause.as_ref()
    }

    /// Independent factors attached to this report, e.g., several validation failures
    /// found at once.
    ///
    /// Unlike [`Context::cause`], a factor makes no claim that it alone was necessary or
    /// sufficient for the report to exist. It is simply attached alongside it.
    #[must_use]
    pub fn factors(&self) -> &[ErasedReport] {
        &self.factors
    }
}

/// The current thread if `backtrace` was captured, which it was on this thread.
pub(crate) fn current_thread_if(backtrace: &Backtrace) -> Option<ThreadId> {
    backtrace.is_captured().then(|| std::thread::current().id())
}
