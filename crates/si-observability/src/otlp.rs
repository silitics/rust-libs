//! Export traces and logs via OTLP.

#[cfg(feature = "otlp-traces")]
use opentelemetry::trace::TracerProvider;
use opentelemetry_otlp::ExporterBuildError;
use opentelemetry_sdk::Resource;
#[cfg(feature = "otlp-logs")]
use opentelemetry_sdk::logs::SdkLoggerProvider;
#[cfg(feature = "otlp-traces")]
use opentelemetry_sdk::trace::SdkTracerProvider;
use tracing::Subscriber;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::{EnvFilter, Layer};

use crate::Initializer;

/// Set up the [`Layer`] for exporting traces and logs via OTLP.
///
/// Exporters that cannot be created are skipped and returned as errors.
pub(crate) fn setup_otlp_layer<S>(
    initializer: &Initializer,
) -> (impl Layer<S>, FinalizeGuard, Vec<ExporterError>)
where
    S: Subscriber + for<'span> LookupSpan<'span>,
{
    let mut errors = Vec::new();
    let otlp_env_var = format!("{}_LOG_OTLP", initializer.env_var_prefix);
    let otlp_env_var_set = std::env::var_os(&otlp_env_var).is_some();

    #[cfg(feature = "otlp-traces")]
    let otlp_env_var_traces = format!("{}_LOG_OTLP_TRACES", initializer.env_var_prefix);
    #[cfg(feature = "otlp-traces")]
    let otlp_env_var_traces_set = std::env::var_os(&otlp_env_var_traces).is_some();

    #[cfg(feature = "otlp-logs")]
    let otlp_env_var_logs = format!("{}_LOG_OTLP_LOGS", initializer.env_var_prefix);
    #[cfg(feature = "otlp-logs")]
    let otlp_env_var_logs_set = std::env::var_os(&otlp_env_var_logs).is_some();

    #[cfg(feature = "otlp-traces")]
    let (tracer_layer, tracer_provider) = if otlp_env_var_set || otlp_env_var_traces_set {
        let filter_env_var = if otlp_env_var_traces_set {
            &otlp_env_var_traces
        } else {
            &otlp_env_var
        };
        match tracer_layer(filter_env_var) {
            Ok((layer, provider)) => (Some(layer), Some(provider)),
            Err(error) => {
                errors.push(ExporterError {
                    signal: "trace",
                    error,
                });
                (None, None)
            }
        }
    } else {
        (None, None)
    };

    #[cfg(feature = "otlp-logs")]
    let (logger_layer, logger_provider) = if otlp_env_var_set || otlp_env_var_logs_set {
        let filter_env_var = if otlp_env_var_logs_set {
            &otlp_env_var_logs
        } else {
            &otlp_env_var
        };
        match logger_layer(filter_env_var) {
            Ok((layer, provider)) => (Some(layer), Some(provider)),
            Err(error) => {
                errors.push(ExporterError {
                    signal: "log",
                    error,
                });
                (None, None)
            }
        }
    } else {
        (None, None)
    };

    #[cfg(all(feature = "otlp-traces", feature = "otlp-logs"))]
    let layer = Layer::and_then(tracer_layer, logger_layer);
    #[cfg(all(feature = "otlp-traces", not(feature = "otlp-logs")))]
    let layer = tracer_layer;
    #[cfg(all(not(feature = "otlp-traces"), feature = "otlp-logs"))]
    let layer = logger_layer;

    (
        layer,
        FinalizeGuard {
            #[cfg(feature = "otlp-traces")]
            tracer_provider,
            #[cfg(feature = "otlp-logs")]
            logger_provider,
        },
        errors,
    )
}

/// Create the layer exporting traces, filtered by `filter_env_var`.
#[cfg(feature = "otlp-traces")]
fn tracer_layer<S>(
    filter_env_var: &str,
) -> Result<(impl Layer<S> + use<S>, SdkTracerProvider), ExporterBuildError>
where
    S: Subscriber + for<'span> LookupSpan<'span>,
{
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_http()
        .build()?;
    let provider = SdkTracerProvider::builder()
        .with_resource(Resource::builder().build())
        .with_batch_exporter(exporter)
        .build();
    let tracer = provider.tracer("rust-tracing");
    let filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .with_env_var(filter_env_var)
        .from_env_lossy();
    let layer = tracing_opentelemetry::layer()
        .with_tracer(tracer)
        .with_filter(filter);
    Ok((layer, provider))
}

/// Create the layer exporting logs, filtered by `filter_env_var`.
#[cfg(feature = "otlp-logs")]
fn logger_layer<S>(
    filter_env_var: &str,
) -> Result<(impl Layer<S> + use<S>, SdkLoggerProvider), ExporterBuildError>
where
    S: Subscriber + for<'span> LookupSpan<'span>,
{
    let exporter = opentelemetry_otlp::LogExporter::builder()
        .with_http()
        .build()?;
    let provider = SdkLoggerProvider::builder()
        .with_resource(Resource::builder().build())
        .with_batch_exporter(exporter)
        .build();
    // Avoid telemetry loop caused by log messages emitted by the exporter.
    // https://github.com/open-telemetry/opentelemetry-rust/issues/2877
    let mut filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .with_env_var(filter_env_var)
        .from_env_lossy();
    for directive in [
        "hyper=off",
        "opentelemetry=off",
        "tonic=off",
        "h2=off",
        "reqwest=off",
    ] {
        filter = filter.add_directive(directive.parse().expect("static log filter is valid"));
    }
    let layer = opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge::new(&provider)
        .with_filter(filter);
    Ok((layer, provider))
}

/// OTLP exporter that cannot be created.
#[derive(Debug)]
pub(crate) struct ExporterError {
    /// Signal that the exporter exports, such as `trace`.
    signal: &'static str,
    /// Error creating the exporter.
    error: ExporterBuildError,
}

impl ExporterError {
    /// Error creating the exporter.
    pub(crate) fn source_error(&self) -> &(dyn std::error::Error + 'static) {
        &self.error
    }
}

impl std::fmt::Display for ExporterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unable to create OTLP {} exporter", self.signal)
    }
}

/// OTLP finalization guard.
///
/// This guard flushes outstanding traces and logs.
#[derive(Debug, Default)]
pub(crate) struct FinalizeGuard {
    #[cfg(feature = "otlp-traces")]
    tracer_provider: Option<SdkTracerProvider>,
    #[cfg(feature = "otlp-logs")]
    logger_provider: Option<SdkLoggerProvider>,
}

impl Drop for FinalizeGuard {
    fn drop(&mut self) {
        #[cfg(feature = "otlp-traces")]
        if let Some(provider) = &self.tracer_provider
            && let Err(error) = provider.force_flush()
        {
            tracing::warn!(%error, "unable to flush traces via OTLP");
        }
        #[cfg(feature = "otlp-logs")]
        if let Some(provider) = &self.logger_provider
            && let Err(error) = provider.force_flush()
        {
            tracing::warn!(%error, "unable to flush logs via OTLP");
        }
    }
}
