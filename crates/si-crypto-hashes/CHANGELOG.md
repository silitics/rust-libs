# Changelog

## 0.2.0

### Breaking Changes

- `HashDigest` is no longer generic. It stores the digest inline and is `Copy`. Remove
  type arguments such as `HashDigest<Arc<[u8]>>` and `hash::<Box<[u8]>>`.
- `HashDigest::new` takes `&[u8]` and returns `DigestLengthError`, which names the
  expected and actual lengths. `new_unchecked` and `into_inner` are gone.
- `HashDigest::raw` is `as_bytes`, and `raw_hex_string` is `to_hex`.
- `InvalidAlgorithmError` is `ParseHashAlgorithmError`, and `InvalidDigestError` is
  `ParseHashDigestError`. The conversion between them is gone.
- The `serde` feature is no longer enabled by default.

### Features

- `HashingReader::get_ref` and `HashingReader::get_mut` access the underlying reader.
- `HashDigest` debugs as `HashDigest(<algorithm>_<hex>)`.

### Changes

- The `legacy` feature is no longer deprecated. It keeps data written by a program
  readable by its older versions, and only applications should enable it.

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
