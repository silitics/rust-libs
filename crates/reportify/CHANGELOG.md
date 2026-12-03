# Changelog

## 0.4.0

### Breaking Changes

- `IntoMessage` and `IntoSuggestion` are one trait, `IntoText`. The `Message` and
  `Suggestion` types are gone.
- Builder methods drop the `with_` prefix: `Report::factor`, `Report::factors`,
  `PrettyPanicOptions::report_to`, and `PrettyPanicOptions::field`. The setters of
  `ExportOptions` are named after their fields: `include_sensitive`, `include_secrets`,
  `include_backtrace`, and `include_spantrace`.
- `install_pretty_panic_hook` takes `PrettyPanicOptions`, and
  `install_pretty_panic_hook_with` is gone. Pass `PrettyPanicOptions::default()` for
  the previous behavior.
- `Field`, `Annotation`, and `SourceLocation` no longer implement `Serialize` or
  `Deserialize`. Serializing a `Field` included secret values. Export reports to
  serialize them.
- `Annotation` is `#[non_exhaustive]`.
- `Context::has_backtrace` and `Context::has_spantrace` are gone. Use
  `context.backtrace().is_captured()` and the span trace's `status()`.
- `Error::as_std_error` is hidden from the documentation, as only the implementation
  for standard errors uses it.

### Features

- `ResultExt::sensitive_field` and `ResultExt::secret_field` attach redacted fields
  to results, like the methods of `Report`.
- `Report::error_code` returns the report's effective code, like
  `ErasedReport::error_code`.
- `ErasedReport::export`, `ErasedReport::print`, and `ErasedReport::eprint` match the
  methods of `Report`.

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
- `ResultExt::assert_ok` is now `ResultExt::expect_ok`, as it behaves like `expect`.
- `ResultExt::ignore` is gone, as its name hid that it logs an error. Use
  `result.log_error();`.
- The `Result` alias is gone. Use `Result<T, Report<E>>`.
- `SourceLocation::file` is a `Cow<'static, str>`, so capturing a location no longer
  allocates.
- Exported reports have the new fields `headline`, `sources`, `sources_truncated`, and
  `nested_omitted`.
- `ExportedReport::headline` holds the headline that `error_message` held before.
  `error_message` is now the error's own message. The exported structs are
  `#[non_exhaustive]`.

### Features

- `Report::code` and `ResultExt::code` set a stable code on a report, taking precedence
  over the error's own code, so reports of standard errors can have one too.
  `Context::code` returns it.
- `ErasedReport::downcast` recovers the typed report, and `ErasedReport::render` and
  `ErasedReport::export_with` render and export erased reports directly.
- `Value` converts from `usize`, `isize`, `u128`, `i128`, `char`, and `Cow<str>`.
  Messages and suggestions convert from `&String`, `Cow<str>`, and `format_args!`.
  `whatever!` and `bail!` accept any expression that converts into a message.
- Log events of `ResultExt::log_error` and its siblings carry the caller's file and line
  as `code.file.path` and `code.line.number`.
- `ErasedReport` implements `std::error::Error`, with the report's cause or the error's
  source as its source, and reports convert into `Box<dyn std::error::Error + Send +
  Sync>`.
- Reports render and export the sources of wrapped standard errors, from the new
  `Error::source_error`. Erased reports found as errors or sources, including inside
  `std::io::Error`, render in full.

### Fixes

- Reports resolve backtrace symbols only when they are rendered or exported, and an
  escalated report captures a backtrace only if its chain of causes has none or the
  nearest one is from another thread.
- Rendering escapes control characters and bidirectional overrides and isolates in all
  text it writes, so text from errors can neither control the terminal nor reorder the
  report.
- Rendering, export, and `ErasedReport::source` follow at most 256 nested reports, and
  dropping a report drops its causes, factors, and wrapped reports, including reports
  inside `std::io::Error`, iteratively, so a long chain cannot overflow the stack.
- Non-finite floats in fields serialize as `"NaN"`, `"inf"`, and `"-inf"` instead of
  `null`, and deserialize again.
- Erasing a report no longer allocates.
- Backtrace frame filtering no longer mistakes another crate's `reportify` module for
  reportify.
- A message annotation no longer hides the error's own message.
- `catch_unwind` no longer attaches the message, location, or backtrace of an earlier
  panic to a panic that ran no hook, such as one from `std::panic::resume_unwind`,
  unless its payload has the same type and message. The location and backtrace of a
  caught panic are best effort.
- Rendering and export follow at most 64 sources of standard errors along any path from
  the report, so a cyclic source chain no longer loops.
- `Debug` output of fields redacts sensitive and secret values.
- `catch_unwind` resolves backtrace symbols only for panics it catches and captures
  backtraces only if they are enabled, instead of resolving a backtrace for every panic
  in the process.
- `ResultExt::expect_ok` panics with a `String` payload, so other panic hooks and
  consumers of panic payloads can read the message.
- The panic hook no longer panics when stderr is closed or during thread-local
  destruction.
