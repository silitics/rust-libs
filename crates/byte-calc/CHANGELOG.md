# Changelog

## 0.4.0

### Breaking Changes

- Operators keep units. Numbers of the same unit add, subtract, and take remainders.
  They scale by plain integers with `*` and `/`, and dividing two of them gives their
  ratio as a `u64`. Multiplying two of them, adding or subtracting plain integers, and
  comparing with plain integers are gone. Use `NumBytes::new(n)` to make a number a
  size first.
- The number inside is private. Use `new` and `get` instead of the `raw` field, and
  `new` instead of `From<u64>`.
- `checked_*` methods take numbers of the same unit or plain integer factors, and
  return `Option`, like those of the integer types. `ArithmeticError` is gone.
- `NumBits` no longer converts from `NumBytes` with `From`, which could panic. Use
  `to_bits` or `checked_to_bits`.
- The error types are `ParseNumBytesError` and `ParseByteUnitError` at the crate root,
  and the `errors` module is gone. `ParseNumBytesError` is `#[non_exhaustive]`.
- Bits and bytes no longer add or subtract with each other, which converted bytes to
  bits and could panic on a representable result. Convert with `to_bits` first.
- The `bytes` feature is gone. `Bytes` and `BytesMut` dereference to `[u8]`, which
  implements `ByteLen`.

### Features

- `get`, `is_zero`, `checked_to_bits`, `Default`, `Sum`, `%` between numbers of the same
  unit, and `u64 * number`.
- With the `serde` feature, `NumBlocks` serializes as an integer, as documented.

## 0.3.0

### Breaking Changes

- Byte sizes display exactly where the largest decimal or the largest binary unit
  allows it with at most two fractional digits, or the given precision, preferring
  fewer digits and then the larger unit, and otherwise in binary units, truncated. For example, 1.5 GB displays as `1.5GB` and 4,000 bytes
  as `4kB`. Previously, the largest unit of either kind was chosen, so these displayed
  as `1.3969838619GiB` and `3.9062KiB`, with up to 19 fractional digits. Use
  `NumBytes::display_decimal` or `NumBytes::display_binary` for one kind of unit only.
- `NumBytes::align_blocks_floor` and `NumBytes::align_blocks_ceil` are replaced by
  `align_floor` and `align_ceil`, which all three types have.
- `NumBits` and `NumBytes` no longer compare with each other, as `8 bits == 1 byte`
  and `1 byte == 1` made equality with integers inconsistent. Convert with `to_bits` or
  `to_bytes_floor` first.
- The crate uses Rust edition 2024 and requires Rust 1.87.

### Features

- `NumBits`, `NumBytes`, and `NumBlocks` have `align_floor`, `align_ceil`, and
  `checked_align_ceil` to round to a multiple, and a `ZERO` constant.
- Display honors width and alignment, e.g., `{:>8}`.
- `NumBytes::display_decimal` and `NumBytes::display_binary` display one kind of unit
  only.

### Fixes

- Parsing converts fractions to bytes exactly from all their digits, so that
  `0.0009765625KiB` is one byte. It accepts `0` and fractions with leading zeros,
  such as `0.5MiB`, and `0.05MiB` no longer parses as 0.5 MiB.
- Parsing a fraction with more digits than fit into a `u64` no longer loops forever.
