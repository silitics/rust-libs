//! CLI arguments for [`clap`] (version 4).
//!
//! Flatten [`LoggingArgs`] into an application's arguments and pass them to the
//! [`Initializer`]:
//!
//! ```rust
//! use clap::Parser;
//! use si_observability::clap4::LoggingArgs;
//!
//! #[derive(Debug, Parser)]
//! pub struct AppArgs {
//!     #[clap(flatten)]
//!     logging: LoggingArgs,
//! }
//!
//! let args = AppArgs::parse();
//!
//! si_observability::Initializer::new("APP")
//!     .logging_args(&args.logging)
//!     .init();
//! ```
//!
//! `--log-level` and `--log-format` take precedence over the `APP_LOG` and
//! `APP_LOG_FORMAT` environment variables. Adding arguments with the prefix `--log-` is a
//! non-breaking change.

use tracing::level_filters::LevelFilter;

use crate::{Initializer, LogFormat};

/// Logging CLI arguments.
#[derive(Debug, Clone, clap::Parser)]
pub struct LoggingArgs {
    /// Log format.
    #[clap(long)]
    log_format: Option<LogFormatArg>,
    /// Log level.
    #[clap(long)]
    log_level: Option<LogLevelArg>,
}

impl Initializer {
    /// Configure logging to stderr from command line arguments.
    pub fn logging_args(mut self, args: &LoggingArgs) -> Self {
        if let Some(log_format) = &args.log_format {
            self = self.stderr_format(match log_format {
                LogFormatArg::Compact => LogFormat::Compact,
                LogFormatArg::Full => LogFormat::Full,
            });
        }
        if let Some(log_level) = &args.log_level {
            self = self.stderr_level(match log_level {
                LogLevelArg::Off => LevelFilter::OFF,
                LogLevelArg::Error => LevelFilter::ERROR,
                LogLevelArg::Warn => LevelFilter::WARN,
                LogLevelArg::Info => LevelFilter::INFO,
                LogLevelArg::Debug => LevelFilter::DEBUG,
                LogLevelArg::Trace => LevelFilter::TRACE,
            });
        }
        self
    }
}

/// Log format argument.
#[derive(Debug, Clone, clap::ValueEnum)]
enum LogFormatArg {
    /// Compact log format.
    Compact,
    /// Full log format.
    Full,
}

/// Log level argument.
#[derive(Debug, Clone, clap::ValueEnum)]
enum LogLevelArg {
    /// Turn logging off.
    Off,
    /// “Error” log level.
    Error,
    /// “Warn” log level.
    Warn,
    /// “Info” log level.
    Info,
    /// “Debug” log level.
    Debug,
    /// “Trace” log level.
    Trace,
}
