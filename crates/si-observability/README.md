# si-observability

Set up logging, tracing, and OTLP export for applications built on `tracing`.

Applications instrument their code with `tracing` and initialize this crate once at
startup:

```rust
let _guard = si_observability::Initializer::new("APP").init();
tracing::info!("application started");
```

Events go to stderr, filtered by the `APP_LOG` environment variable. With the `otlp`
feature, `APP_LOG_OTLP` enables export of traces and logs via OTLP, configured through
the standard OpenTelemetry environment variables. The `clap4` feature adds logging
arguments for `clap`, and the `span-traces` feature records span traces for `reportify`.
The [documentation](https://docs.rs/si-observability) describes all settings.

This crate is intended for internal use within applications developed by Silitics. We
will not accept any contributions other than bug fixes.

## License

Licensed under either of Apache License, Version 2.0 or MIT license at your option.
