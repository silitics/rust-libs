# Changelog

## 0.2.0

### Breaking Changes

- `AtomicFile::commit` returns `CommitError`, which tells whether the destination was
  replaced before the error. It converts into `io::Error`, so `?` keeps working in
  functions returning `io::Result`.

## 0.1.0

Initial release with `AtomicFile`, `AtomicFileOptions`, `write_atomic`, and `sync_dir`.
