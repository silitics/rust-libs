#![cfg_attr(docsrs, feature(doc_cfg))]
//! Set up logging, tracing, and OTLP export for applications built on [`tracing`].
//!
//! **Note: This crate is intended for internal use within applications developed by
//! [Silitics]. It is open-source and you are free to use it for whatever purpose you see
//! fit, however, we will not accept any contributions other than bug fixes.**
//!
//! [Silitics]: https://silitics.com
//!
//! Applications instrument their code with [`tracing`]. This crate sets up the global
//! subscriber that turns this instrumentation into log output for users at the console
//! and, optionally, into traces and logs for observability platforms. Environment
//! variables configure it at runtime, and feature flags select the integrations that an
//! application compiles in.
//!
//! The [`Initializer`] is the primary interface for setting everything up. Here is a
//! minimal example:
//!
//! ```
//! si_observability::Initializer::new("APP").init();
//! ```
//!
//! In this example, the string `APP` is an application-defined prefix for configuration
//! environment variables. In the following, we will use `APP` as a placeholder for the
//! application-defined prefix defined via the [`Initializer`].
//!
//! Additional configurations can be [applied][Initializer::apply] to the [`Initializer`]
//! via the sealed [`Configuration`] trait.
//!
//! Upon initialization, the [`Initializer`] returns a [`FinalizeGuard`], which the
//! application keeps until it exits. Dropping the guard flushes the traces and logs that
//! wait for export via OTLP.
//!
//!
//! ## Logging to Stderr
//!
//! Logging to stderr is enabled by default for informational events. Applications should
//! use informational events to communicate status information to the user. Applications
//! should **not** use [`println!`] or [`eprintln!`] for that purpose.
//!
//! Logging to stderr can be configured via the `APP_LOG` environment variable using
//! [`EnvFilter`] directives.
//!
//! Logging to stderr produces colorful output using ANSI codes in accordance with the
//! [`clicolors` specification][clicolors].
//!
//! Applications that draw to the terminal themselves, e.g., progress bars, can pass a
//! writer that coordinates with their drawing to
//! [`Initializer::with_stderr_writer`].
//!
//! [clicolors]: https://bixense.com/clicolors/
//!
//! The environment variable `APP_LOG_FORMAT` can be set to one of the following log
//! formats:
//!
//! - `compact`: Compact format for everyday use (the default).
//! - `full`: Verbose format with additional information like timestamps and span
//!   attributes.
//!
//! In addition, an application may make logging to stderr configurable via standardized
//! command line arguments. Command line arguments have the advantage that they are
//! discoverable by users by calling the application with `--help`. To standardize the
//! respective arguments, this crate provides pre-made integrations with [`clap`][clap]
//! in the `clap4` module, behind the `clap4` feature.
//!
//! [clap]: https://crates.io/crates/clap
//!
//!
//! ## OpenTelemetry
//!
//! When the `otlp` feature is enabled, this crate exports traces and logs via [OTLP] to
//! monitoring and observability tools. While primarily intended for monitoring cloud
//! applications, this can also be useful for local debugging.
//!
//! [OTLP]: https://opentelemetry.io/docs/specs/otel/protocol/
//!
//! At runtime, OTLP export is enabled and configured via the `APP_LOG_OTLP` environment
//! variable using [`EnvFilter`] directives. `APP_LOG_OTLP_TRACES` and `APP_LOG_OTLP_LOGS`
//! take precedence for traces and logs, respectively. Additional environment variables,
//! e.g., for the configuration of OTLP endpoints and headers, follow the [OpenTelemetry
//! standard]. At the moment, export is limited to the `http/protobuf` protocol. HTTPS
//! endpoints are verified against the operating system's trust store.
//!
//! You can use the variable `OTEL_RESOURCE_ATTRIBUTES` to set OpenTelemetry resource
//! attributes. For instance:
//!
//! ```plain
//! OTEL_RESOURCE_ATTRIBUTES="service.name=my-app,service.instance.id=my-app-instance-1"
//! ```
//!
//! [OpenTelemetry standard]: https://opentelemetry.io/docs/languages/sdk-configuration/otlp-exporter/
//!
//! For local development and debugging, you can run a [Jaeger] instance as follows:
//!
//! ```sh
//! docker run --rm -p 16686:16686 -p 4318:4318 jaegertracing/jaeger:latest
//! ```
//!
//! It then suffices to set `APP_LOG_OTLP=info` to send traces to Jaeger. To view the
//! traces, go to <http://localhost:16686>.
//!
//! [Jaeger]: https://www.jaegertracing.io/
//!
//!
//! ## Feature Flags
//!
//! This crate has the following feature flags:
//!
//! - `clap4`: Support for [`clap`][clap] (version 4) CLI arguments.
//! - `otlp`: Export traces and logs via [OTLP]. `otlp-traces` and `otlp-logs` enable
//!   either alone.
//! - `span-traces`: Record the active spans for `tracing-error` span traces, such as
//!   those that `reportify` captures.
//! - `full`: All of the above.

use core::fmt;
use std::io;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;

use tracing::level_filters::LevelFilter;
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::fmt::writer::BoxMakeWriter;
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields, MakeWriter, format};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::{EnvFilter, Layer};

mod sealed;

/// Tests the examples in the README.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;

#[cfg(feature = "clap4")]
pub mod clap4;

#[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
mod otlp;

/// Observability initializer.
#[derive(Debug, Clone)]
#[must_use]
pub struct Initializer {
    /// Application environment variable prefix.
    env_var_prefix: String,
    /// Default level used for logging to stderr.
    stderr_default_level: LevelFilter,
    /// Format used for logging to stderr.
    stderr_logging_format: Option<StderrLogFormat>,
    /// Writer used for logging to stderr.
    stderr_writer: StderrWriter,
}

impl Initializer {
    /// Create a new [`Initializer`] with the given environment variable prefix.
    pub fn new(env_var_prefix: impl Into<String>) -> Self {
        Self {
            env_var_prefix: env_var_prefix.into(),
            stderr_default_level: LevelFilter::INFO,
            stderr_logging_format: None,
            stderr_writer: StderrWriter::new(io::stderr),
        }
    }

    /// Log to stderr through the given writer instead of writing to stderr directly.
    ///
    /// Colors still depend on whether stderr is a terminal.
    pub fn with_stderr_writer<W>(mut self, writer: W) -> Self
    where
        W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
    {
        self.stderr_writer = StderrWriter::new(writer);
        self
    }

    /// Set the level of events logged to stderr unless `APP_LOG` says otherwise.
    ///
    /// Defaults to [`LevelFilter::INFO`].
    pub fn with_stderr_default_level(mut self, level: LevelFilter) -> Self {
        self.stderr_default_level = level;
        self
    }

    /// Apply a configuration to the [`Initializer`].
    pub fn apply(mut self, configuration: impl Configuration) -> Self {
        configuration.apply_to(&mut self);
        self
    }

    /// Initialize observability functionality.
    ///
    /// # Panics
    ///
    /// Panics if a global `tracing` subscriber has already been set. Use
    /// [`Initializer::try_init`] to handle that case.
    pub fn init(self) -> FinalizeGuard {
        self.try_init()
            .expect("unable to set the global tracing subscriber")
    }

    /// Initialize observability functionality.
    ///
    /// Also forwards records of the `log` crate to `tracing`, unless the application has
    /// already set a `log` logger, which does not make initialization fail.
    ///
    /// # Errors
    ///
    /// Fails if a global `tracing` subscriber has already been set.
    pub fn try_init(self) -> Result<FinalizeGuard, InitError> {
        let stderr_filter = EnvFilter::builder()
            .with_default_directive(self.stderr_default_level.into())
            .with_env_var(format!("{}_LOG", self.env_var_prefix))
            .from_env_lossy();
        let stderr_format = self.stderr_logging_format.clone().unwrap_or_else(|| {
            let format_env_var = format!("{}_LOG_FORMAT", self.env_var_prefix);
            match std::env::var(&format_env_var).as_deref() {
                Ok("full") => StderrLogFormat::Full,
                Ok("compact") => StderrLogFormat::Compact,
                Ok(_) | Err(std::env::VarError::NotUnicode(_)) => {
                    eprintln!("WARNING: Unsupported log format in '{format_env_var}' environment variable.");
                    StderrLogFormat::Compact
                }
                _ => StderrLogFormat::Compact,
            }
        });
        let stderr_formatter = match stderr_format {
            StderrLogFormat::Compact => StderrLogFormatter::Compact(
                tracing_subscriber::fmt::format()
                    .without_time()
                    .with_ansi(console::colors_enabled_stderr())
                    .with_target(false)
                    .compact(),
            ),
            StderrLogFormat::Full => StderrLogFormatter::Full(
                tracing_subscriber::fmt::format().with_ansi(console::colors_enabled_stderr()),
            ),
        };
        let stderr_layer = tracing_subscriber::fmt::layer()
            .with_writer(self.stderr_writer.clone())
            .event_format(stderr_formatter)
            .with_filter(stderr_filter);

        let registry = tracing_subscriber::registry().with(stderr_layer);

        #[cfg(feature = "span-traces")]
        let registry = registry.with(tracing_error::ErrorLayer::default());

        #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
        let (registry, otlp_guard) = {
            let (otlp_layer, otlp_guard) = otlp::setup_otlp_layer(&self);
            (registry.with(otlp_layer), otlp_guard)
        };

        tracing::subscriber::set_global_default(registry).map_err(InitError)?;
        // Forward records of the `log` crate, unless the application already set another
        // logger, which does not make initialization fail, as the subscriber is set.
        let max_level = tracing_log::AsLog::as_log(&LevelFilter::current());
        if let Err(error) = tracing_log::LogTracer::builder()
            .with_max_level(max_level)
            .init()
        {
            tracing::debug!(%error, "unable to forward `log` records to `tracing`");
        }

        Ok(FinalizeGuard {
            #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
            _otlp_guard: otlp_guard,
        })
    }
}

/// Error initializing observability functionality.
#[derive(Debug)]
pub struct InitError(tracing::subscriber::SetGlobalDefaultError);

impl fmt::Display for InitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for InitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

/// Writer for log messages to stderr, shared by clones of an [`Initializer`].
///
/// A panic while writing can at worst garble log output, so the writer is unwind safe,
/// which keeps [`Initializer`] unwind safe as well.
#[derive(Clone)]
struct StderrWriter(Arc<AssertUnwindSafe<BoxMakeWriter>>);

impl StderrWriter {
    fn new<W>(writer: W) -> Self
    where
        W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
    {
        Self(Arc::new(AssertUnwindSafe(BoxMakeWriter::new(writer))))
    }
}

impl fmt::Debug for StderrWriter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("StderrWriter").finish_non_exhaustive()
    }
}

impl<'writer> MakeWriter<'writer> for StderrWriter {
    type Writer = Box<dyn io::Write + 'writer>;

    fn make_writer(&'writer self) -> Self::Writer {
        self.0.make_writer()
    }

    fn make_writer_for(&'writer self, meta: &Metadata<'_>) -> Self::Writer {
        self.0.make_writer_for(meta)
    }
}

/// Configuration that can be applied to an [`Initializer`].
pub trait Configuration: sealed::ConfigurationSealed {
    /// Apply the configuration to the given [`Initializer`].
    fn apply_to(&self, initializer: &mut Initializer);
}

impl<C: Configuration> Configuration for &C {
    fn apply_to(&self, initializer: &mut Initializer) {
        (**self).apply_to(initializer);
    }
}

/// Format for log messages written to stderr.
#[derive(Debug, Clone)]
enum StderrLogFormat {
    /// Compact format.
    Compact,
    /// Full format.
    Full,
}

/// Formatter for log messages written to stderr.
enum StderrLogFormatter {
    /// Compact format.
    Compact(tracing_subscriber::fmt::format::Format<tracing_subscriber::fmt::format::Compact, ()>),
    /// Full format.
    Full(tracing_subscriber::fmt::format::Format),
}

impl<S, N> FormatEvent<S, N> for StderrLogFormatter
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        writer: format::Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        // Simply delegate to the internal formatter provided by `tracing_subscriber`.
        match self {
            StderrLogFormatter::Compact(formatter) => formatter.format_event(ctx, writer, event),
            StderrLogFormatter::Full(formatter) => formatter.format_event(ctx, writer, event),
        }
    }
}

/// Finalization guard, returned by [`Initializer::init`].
///
/// Dropping the guard flushes the traces and logs that wait for export via OTLP. The
/// subscriber stays installed, as it is global, so the exporters keep running until the
/// process exits.
#[derive(Debug)]
#[must_use]
pub struct FinalizeGuard {
    #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
    _otlp_guard: otlp::FinalizeGuard,
}

impl FinalizeGuard {
    /// Flush the traces and logs that wait for export via OTLP, like dropping the guard.
    pub fn finalize(self) {
        drop(self);
    }
}
