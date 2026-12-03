# byte-calc

Calculate with numbers of bits, bytes, and blocks, and format and parse byte sizes.

`NumBits`, `NumBytes`, and `NumBlocks` wrap a `u64`, so that sizes in different units
cannot be mixed up. Arithmetic panics on overflow instead of wrapping, and `checked_*`
methods return errors instead:

```rust
use byte_calc::{NumBlocks, NumBytes};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const BLOCK_SIZE: NumBytes = NumBytes::kibibytes(4);

    let size: NumBytes = "2.5MiB".parse()?;
    assert_eq!(size.to_blocks_ceil(BLOCK_SIZE), NumBlocks::new(640));
    assert_eq!(size.to_string(), "2.5MiB");
    assert_eq!(NumBlocks::new(5000).align_ceil(NumBlocks::new(2048)), NumBlocks::new(6144));
    Ok(())
}
```

The crate is `no_std`. The `serde` feature serializes sizes as integers, and the `bytes`
feature measures `Bytes` and `BytesMut` buffers. The
[documentation](https://docs.rs/byte-calc) describes the formatting and parsing rules.

## License

Licensed under either of Apache License, Version 2.0 or MIT license at your option.
