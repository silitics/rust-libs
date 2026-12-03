# si-observability

Set up logging, tracing, and OTLP export for applications built on tracing.

Applications instrument their code with `tracing` and initialize this crate once at
startup. Events go to stderr, filtered by the `APP_LOG` environment variable:

```rust
fn main() {
    let _guard = si_observability::Initializer::new("APP").init();
    tracing::info!("application started");
}
```

The `otlp` feature exports traces and logs via OTLP, enabled by `APP_LOG_OTLP` and
configured through the standard OpenTelemetry environment variables. The `clap4` feature
adds logging arguments for `clap`, and the `span-traces` feature records span traces for
`reportify`. The [documentation](https://docs.rs/si-observability) describes all
settings.

## License

Licensed under either of Apache License, Version 2.0 or MIT license at your option.
