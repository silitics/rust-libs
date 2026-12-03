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
//! [`EnvFilter`] directives. [`Initializer::stderr_default_level`] sets the level for
//! when `APP_LOG` is not set, and [`Initializer::stderr_level`] overrides it.
//!
//! Logging to stderr produces colorful output using ANSI codes in accordance with the
//! [`clicolors` specification][clicolors].
//!
//! Applications that draw to the terminal themselves, e.g., progress bars, can pass a
//! writer that coordinates with their drawing to
//! [`Initializer::stderr_writer`].
//!
//! [clicolors]: https://bixense.com/clicolors/
//!
//! The environment variable `APP_LOG_FORMAT` selects a [`LogFormat`], unless
//! [`Initializer::stderr_format`] sets one:
//!
//! - `compact`: Compact format for everyday use (the default).
//! - `full`: Verbose format with additional information like timestamps and span
//!   attributes.
//!
//! An unknown log format does not make initialization fail. It is logged as a warning
//! once the subscriber is set.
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
//! An exporter that cannot be created, e.g., because of an invalid endpoint, is skipped
//! and logged as an error once the subscriber is set. As log filters may hide that error,
//! [`Initializer::strict_otlp`] makes initialization fail instead.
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
//! - `spantrace`: Record the active spans for `tracing-error` span traces, such as those
//!   that `reportify` captures.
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
    /// Level used for logging to stderr unless `APP_LOG` is set.
    stderr_default_level: LevelFilter,
    /// Level used for logging to stderr regardless of `APP_LOG`.
    stderr_level: Option<LevelFilter>,
    /// Format used for logging to stderr regardless of `APP_LOG_FORMAT`.
    stderr_format: Option<LogFormat>,
    /// Writer used for logging to stderr.
    stderr_writer: StderrWriter,
    /// Whether initialization fails if a requested OTLP exporter cannot be created.
    #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
    strict_otlp: bool,
}

impl Initializer {
    /// Create a new [`Initializer`] with the given environment variable prefix.
    pub fn new(env_var_prefix: impl Into<String>) -> Self {
        Self {
            env_var_prefix: env_var_prefix.into(),
            stderr_default_level: LevelFilter::INFO,
            stderr_level: None,
            stderr_format: None,
            #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
            strict_otlp: false,
            stderr_writer: StderrWriter::new(io::stderr),
        }
    }

    /// Log to stderr through the given writer instead of writing to stderr directly.
    ///
    /// Colors still depend on whether stderr is a terminal.
    pub fn stderr_writer<W>(mut self, writer: W) -> Self
    where
        W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
    {
        self.stderr_writer = StderrWriter::new(writer);
        self
    }

    /// Set the level of events logged to stderr unless `APP_LOG` is set.
    ///
    /// Defaults to [`LevelFilter::INFO`].
    pub fn stderr_default_level(mut self, level: LevelFilter) -> Self {
        self.stderr_default_level = level;
        self
    }

    /// Set the level of events logged to stderr, ignoring `APP_LOG`.
    pub fn stderr_level(mut self, level: LevelFilter) -> Self {
        self.stderr_level = Some(level);
        self
    }

    /// Set the format of events logged to stderr, ignoring `APP_LOG_FORMAT`.
    pub fn stderr_format(mut self, format: LogFormat) -> Self {
        self.stderr_format = Some(format);
        self
    }

    /// Make initialization fail if OTLP export is requested but an exporter cannot be
    /// created, instead of skipping the exporter and logging an error.
    ///
    /// Initialization then fails fast: the error names the first exporter that cannot be
    /// created, and no subscriber is set, so a later initialization can still succeed.
    #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
    pub fn strict_otlp(mut self) -> Self {
        self.strict_otlp = true;
        self
    }

    /// Initialize observability functionality.
    ///
    /// # Panics
    ///
    /// Panics if [`Initializer::try_init`] fails, i.e., if a global `tracing` subscriber
    /// has already been set or, with [`Initializer::strict_otlp`], if a requested OTLP
    /// exporter cannot be created. Use [`Initializer::try_init`] to handle these cases.
    pub fn init(self) -> FinalizeGuard {
        self.try_init()
            .expect("unable to initialize observability functionality")
    }

    /// Initialize observability functionality.
    ///
    /// Also forwards records of the `log` crate to `tracing`, unless the application has
    /// already set a `log` logger, which does not make initialization fail.
    ///
    /// # Errors
    ///
    /// Fails if a global `tracing` subscriber has already been set, or, with
    /// [`Initializer::strict_otlp`], if a requested OTLP exporter cannot be created.
    pub fn try_init(self) -> Result<FinalizeGuard, InitError> {
        // Problems that do not make initialization fail, logged once the subscriber is
        // set.
        let mut warnings = Vec::new();
        let stderr_filter = match self.stderr_level {
            Some(level) => EnvFilter::default().add_directive(level.into()),
            None => EnvFilter::builder()
                .with_default_directive(self.stderr_default_level.into())
                .with_env_var(format!("{}_LOG", self.env_var_prefix))
                .from_env_lossy(),
        };
        let stderr_format = self.stderr_format.unwrap_or_else(|| {
            let format_env_var = format!("{}_LOG_FORMAT", self.env_var_prefix);
            match std::env::var(&format_env_var).as_deref() {
                Ok("full") => LogFormat::Full,
                Ok("compact") | Err(std::env::VarError::NotPresent) => LogFormat::Compact,
                Ok(_) | Err(std::env::VarError::NotUnicode(_)) => {
                    warnings.push(format!(
                        "unsupported log format in `{format_env_var}`, using `compact`"
                    ));
                    LogFormat::Compact
                }
            }
        });
        let stderr_formatter = match stderr_format {
            LogFormat::Compact => StderrLogFormatter::Compact(
                tracing_subscriber::fmt::format()
                    .without_time()
                    .with_ansi(console::colors_enabled_stderr())
                    .with_target(false)
                    .compact(),
            ),
            LogFormat::Full => StderrLogFormatter::Full(
                tracing_subscriber::fmt::format().with_ansi(console::colors_enabled_stderr()),
            ),
        };
        let stderr_layer = tracing_subscriber::fmt::layer()
            .with_writer(self.stderr_writer.clone())
            .event_format(stderr_formatter)
            .with_filter(stderr_filter);

        let registry = tracing_subscriber::registry().with(stderr_layer);

        #[cfg(feature = "spantrace")]
        let registry = registry.with(tracing_error::ErrorLayer::default());

        #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
        let (registry, otlp_guard, otlp_errors) = {
            let (otlp_layer, otlp_guard, mut otlp_errors) = otlp::setup_otlp_layer(&self);
            if self.strict_otlp && !otlp_errors.is_empty() {
                return Err(InitError(InitErrorRepr::Exporter(otlp_errors.remove(0))));
            }
            (registry.with(otlp_layer), otlp_guard, otlp_errors)
        };

        tracing::subscriber::set_global_default(registry)
            .map_err(|error| InitError(InitErrorRepr::SubscriberSet(error)))?;
        // Forward records of the `log` crate, unless the application already set another
        // logger, which does not make initialization fail, as the subscriber is set.
        let max_level = tracing_log::AsLog::as_log(&LevelFilter::current());
        if let Err(error) = tracing_log::LogTracer::builder()
            .with_max_level(max_level)
            .init()
        {
            tracing::debug!(%error, "unable to forward `log` records to `tracing`");
        }
        for warning in warnings {
            tracing::warn!("{warning}");
        }
        #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
        for error in otlp_errors {
            tracing::error!("{error}: {}", error.source_error());
        }

        Ok(FinalizeGuard {
            #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
            _otlp_guard: otlp_guard,
        })
    }
}

/// Error initializing observability functionality.
#[derive(Debug)]
pub struct InitError(InitErrorRepr);

/// Reasons for which initialization fails.
#[derive(Debug)]
enum InitErrorRepr {
    /// A global subscriber has already been set.
    SubscriberSet(tracing::subscriber::SetGlobalDefaultError),
    /// A requested OTLP exporter cannot be created.
    #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
    Exporter(otlp::ExporterError),
}

impl fmt::Display for InitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            InitErrorRepr::SubscriberSet(_) => f.write_str("unable to set the global subscriber"),
            #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
            InitErrorRepr::Exporter(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for InitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.0 {
            InitErrorRepr::SubscriberSet(error) => Some(error),
            #[cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]
            InitErrorRepr::Exporter(error) => Some(error.source_error()),
        }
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

/// Format of events logged to stderr.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LogFormat {
    /// Compact format for everyday use.
    Compact,
    /// Verbose format with additional information like timestamps and span attributes.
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
