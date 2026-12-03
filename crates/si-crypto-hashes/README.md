# si-crypto-hashes

Compute, parse, and display cryptographic hash digests, tagged with their algorithm.

A `HashDigest` pairs a digest with the `HashAlgorithm` that computed it, so that digests
of different algorithms cannot be mixed up. Digests display and parse as
`<algorithm>_<hex>`:

```rust
use si_crypto_hashes::{HashAlgorithm, HashDigest};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let expected: HashDigest =
        "sha256_dffd6021bb2bd5b0af676290809ec3a53191dd81c7f70a4b28688a362182986f".parse()?;
    let digest: HashDigest = HashAlgorithm::Sha256.hash(b"Hello, World!");
    assert_eq!(digest, expected);
    Ok(())
}
```

The crate supports SHA-256, SHA-512/256, and SHA-512, and `Hasher` and `HashingReader`
hash streams. The `serde` feature, enabled by default, serializes digests as strings.
The [documentation](https://docs.rs/si-crypto-hashes) describes the string formats.

## License

Licensed under either of Apache License, Version 2.0 or MIT license at your option.
