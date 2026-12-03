# reportify

Typed error reports with structured diagnostic context, causes and contributing factors,
configurable rendering, and panic capture.

Errors are part of an API's contract. A `Report<E>` keeps the typed error `E` as the
boundary that programs branch on, and carries everything else as diagnostic context:
messages, structured fields, a backtrace, a cause, and contributing factors.

```rust
use reportify::{Report, ResultExt, bail, new_whatever_type};

new_whatever_type! {
    /// Application-level error.
    pub AppError
}

fn load_config(path: &std::path::Path) -> Result<String, Report<AppError>> {
    if path.as_os_str().is_empty() {
        bail!("configuration path must not be empty");
    }
    std::fs::read_to_string(path)
        .whatever("unable to read configuration")
        .field("path", path)
}
```

Reports escalate into reports of other error types, keeping the original as their cause.
They render as a tree for people, export as structured data for machines, log through
`tracing`, and convert into standard errors. `catch_unwind` turns panics into reports.
The `backtrace`, `color`, and `spantrace` features are enabled by default, and the
`serde` feature serializes exported reports. The
[documentation](https://docs.rs/reportify) describes all of this in detail.

## License

Licensed under either of Apache License, Version 2.0 or MIT license at your option.
