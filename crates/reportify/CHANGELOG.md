# Changelog

## 0.3.0

### Breaking Changes

- Errors carried by reports must be `Sync` as well as `Send`, so that reports can
  become standard errors that cross threads. `Panicked` keeps its payload behind a
  mutex: use `Panicked::payload_is` and `Panicked::into_payload` instead of
  `Panicked::payload`.
- `Display` shows only a report's headline. `{:#}` shows the whole report without
  colors. Previously, `Display` showed the whole report with colors when stderr was a
  terminal. `Debug` is unchanged. Use `{report:#}` where you relied on `{report}`
  showing the whole report.
- Bare errors no longer convert into `ErasedReport` implicitly. Use
  `ErasedReport::new`.
- `ExportedReport::headline` holds the headline that `error_message` held before.
  `error_message` is now the error's own message. The exported structs are
  `#[non_exhaustive]`.

### Features

- `ErasedReport` implements `std::error::Error`, with the report's cause or the error's
  source as its source, and reports convert into `Box<dyn std::error::Error + Send +
  Sync>`.
- Reports render and export the sources of wrapped standard errors, from the new
  `Error::source_error`. Erased reports found as errors or sources, including inside
  `std::io::Error`, render in full.

### Fixes

- A message annotation no longer hides the error's own message.
- `catch_unwind` no longer attaches the message, location, or backtrace of an earlier
  panic to a panic that ran no hook, such as one from `std::panic::resume_unwind`,
  unless its payload has the same type and message. The location and backtrace of a
  caught panic are best effort.
- Rendering and export follow at most 64 sources of a standard error, so a cyclic source
  chain no longer loops.
- `Debug` output of fields redacts sensitive and secret values.
- `catch_unwind` resolves backtrace symbols only for panics it catches and captures
  backtraces only if they are enabled, instead of resolving a backtrace for every panic
  in the process.
- `ResultExt::assert_ok` panics with a `String` payload, so other panic hooks and
  consumers of panic payloads can read the message.
- The panic hook no longer panics when stderr is closed or during thread-local
  destruction.
