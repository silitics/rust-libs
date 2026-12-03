# Changelog

## 0.1.3

### Features

- `Hasher` implements `std::io::Write`, and `HashingReader` hashes everything read
  through it.
- `HashDigest::display_legacy` and `HashAlgorithm::legacy_name` produce the legacy
  format, such as `sha512-256:<hex>`, where older parsers need it.

### Deprecations

- The `legacy` feature changes `Display` and Serde output for every crate in a build,
  because Cargo unifies features. Use `HashDigest::display_legacy` instead.
- `HashDigest::new_unchecked` accepts digests of the wrong length. Use
  `HashDigest::new`.

### Changes

- The crate uses sha2 0.11 and requires Rust 1.88.
- Displaying a digest no longer allocates, and the alternate form `{:#}` displays a
  digest like the default form instead of mixing the legacy name with `_`.
- Parsing rejects a digest of the wrong length before decoding it.
- `InvalidAlgorithmError` and `InvalidDigestError` implement `Clone`, `PartialEq`, and
  `Eq`.
