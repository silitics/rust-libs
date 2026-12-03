# Changelog

## 0.2.0

### Breaking Changes

- The `Configuration` trait and `Initializer::apply` are gone. Pass `clap` arguments
  with `Initializer::logging_args`.
- `--log-level` overrides the `APP_LOG` environment variable. Previously, it only set
  the level for when `APP_LOG` was not set.
- Builder methods drop the `with_` prefix: `Initializer::stderr_writer` and
  `Initializer::stderr_default_level`.
- The `span-traces` feature is `spantrace`, like the feature of `reportify`.
- An unsupported `APP_LOG_FORMAT` is logged as a warning, and OTLP exporters that
  cannot be created or flushed are logged as errors and warnings, through `tracing`
  instead of being printed to stderr directly.

### Features

- `Initializer::stderr_level` sets the stderr level regardless of `APP_LOG`.
- `Initializer::strict_otlp` makes initialization fail if a requested OTLP exporter
  cannot be created.
- `Initializer::stderr_format` and `LogFormat` set the stderr format regardless of
  `APP_LOG_FORMAT`.

## 0.1.5

### Features

- `Initializer::with_stderr_writer` logs to stderr through a custom writer, e.g., one
  that coordinates with progress bars, and `Initializer::with_stderr_default_level`
  sets the default level.
- `Initializer::try_init` returns an error instead of panicking if a global subscriber
  is already set.
- The `span-traces` feature records the active spans for `tracing-error` span traces,
  such as those that `reportify` captures.

### Fixes

- The `otlp-traces` and `otlp-logs` features export traces or logs on their own.
  Previously, only `otlp`, which enables both, exported anything.
- `Initializer::try_init` succeeds and returns its guard if the application already set
  a `log` logger. Previously, it set the subscriber, failed, and dropped the guard.

### Changes

- `Initializer::new` accepts any `Into<String>`.
- OTLP export uses OpenTelemetry 0.33 and reqwest 0.13, which verifies HTTPS
  certificates against the operating system's trust store.
- The crate requires Rust 1.88.
