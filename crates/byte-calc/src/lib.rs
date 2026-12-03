#![no_std]

//! Helper crate to work with _bit, byte, and block sizes_.
//!
//! This crate provides three dedicated types, [`NumBits`], [`NumBytes`], and
//! [`NumBlocks`], to represent numbers of bits, bytes, and blocks, respectively. It
//! implements the usual traits for numeric operators such that calculations on them can
//! be carried out with succinct syntax. All operations will panic on errors, such as
//! over- or underflows. This is an intentional design decision to prevent subtly
//! incorrect results and behavior. In addition, this crate provides formatting and
//! parsing for byte sizes.
//!
//! This crate is `no_std`-compatible.
//!
//!
//! ## Conversions
//!
//! The provided types support convenient conversions to each other:
//!
//! ```rust
//! # use byte_calc::{NumBits, NumBytes, NumBlocks};
//! assert_eq!(NumBits::new(15).to_bytes_ceil(), NumBytes::bytes(2));
//! assert_eq!(NumBits::new(15).to_bytes_floor(), NumBytes::bytes(1));
//!
//! assert_eq!(NumBytes::bytes(2).to_bits(), NumBits::new(16));
//! assert_eq!(NumBits::from(NumBytes::bytes(2)), NumBits::new(16));
//!
//! const BLOCK_SIZE: NumBytes = NumBytes::kibibytes(4);
//! assert_eq!(NumBytes::bytes(8193).to_blocks_ceil(BLOCK_SIZE), NumBlocks::new(3));
//! assert_eq!(NumBytes::bytes(8193).to_blocks_floor(BLOCK_SIZE), NumBlocks::new(2));
//!
//! assert_eq!(NumBlocks::new(2).to_bytes(BLOCK_SIZE), NumBytes::kibibytes(8));
//! ```
//!
//!
//! ## Calculations
//!
//! Calculations can be performed with the types as well as with [`u64`] integers:
//!
//! ```rust
//! # use byte_calc::{NumBits, NumBytes, NumBlocks};
//! assert_eq!(NumBytes::bytes(10) / NumBytes::bytes(2), NumBytes::bytes(5));
//! assert_eq!(NumBytes::bytes(10) / 2, NumBytes::bytes(5));
//!
//! assert_eq!(NumBits::new(5) + NumBits::new(8), NumBits::new(13));
//! assert_eq!(NumBits::new(5) * 2, NumBits::new(10));
//!
//! assert_eq!(NumBlocks::new(10) + 2, NumBlocks::new(12));
//!
//! assert_eq!(NumBits::new(2) + NumBytes::bytes(1), NumBits::new(10));
//! ```
//!
//!
//! ## Alignment
//!
//! All three types round down or up to a multiple of an alignment, e.g., a partition
//! start to a multiple of 2048 blocks:
//!
//! ```rust
//! # use byte_calc::{NumBlocks, NumBytes};
//! assert_eq!(NumBlocks::new(5000).align_floor(NumBlocks::new(2048)), NumBlocks::new(4096));
//! assert_eq!(NumBlocks::new(5000).align_ceil(NumBlocks::new(2048)), NumBlocks::new(6144));
//! assert_eq!(NumBytes::bytes(8193).align_ceil(NumBytes::kibibytes(4)), NumBytes::kibibytes(12));
//! ```
//!
//!
//! ## Comparisons
//!
//! Each type compares with itself and with [`u64`] integers. To compare bits with bytes,
//! convert one of them first, as comparing them directly would make equality with
//! integers ambiguous:
//!
//! ```rust
//! # use byte_calc::{NumBits, NumBytes};
//! assert!(NumBytes::bytes(10) < 20);
//! assert!(NumBytes::bytes(10) != 0);
//!
//! assert_eq!(NumBits::new(5), 5);
//!
//! assert_eq!(NumBits::new(16), NumBytes::new(2).to_bits());
//! assert!(NumBits::new(15).to_bytes_ceil() == NumBytes::new(2));
//! ```
//!
//!
//! ## Formatting
//!
//! Byte sizes are displayed exactly where possible, so that round sizes look the way
//! people write them. Of the largest decimal unit and the largest binary unit that keep
//! the integer part at least one, Display uses the one that shows the size exactly with
//! at most two fractional digits, preferring fewer digits and then the larger unit.
//! Otherwise, it uses the binary unit with two fractional digits, truncated, not
//! rounded, so a displayed size never exceeds the actual size:
//!
//! ```rust
//! # use byte_calc::NumBytes;
//! assert_eq!(NumBytes::gigabytes(1).to_string(), "1GB");
//! assert_eq!(NumBytes::megabytes(1500).to_string(), "1.5GB");
//! assert_eq!(NumBytes::mebibytes(128).to_string(), "128MiB");
//! assert_eq!(NumBytes::bytes(2560).to_string(), "2.5KiB");
//! assert_eq!(NumBytes::bytes(1_234_567).to_string(), "1.17MiB");
//! assert_eq!(NumBytes::bytes(1023).to_string(), "1023B");
//! ```
//!
//! [`NumBytes::display_decimal`] and [`NumBytes::display_binary`] display one kind of
//! unit only, e.g., for sizes in a table:
//!
//! ```rust
//! # use byte_calc::NumBytes;
//! assert_eq!(NumBytes::gigabytes(1).display_binary().to_string(), "953.67MiB");
//! assert_eq!(NumBytes::bytes(1023).display_decimal().to_string(), "1.02kB");
//! ```
//!
//! The usual formatting syntax sets the number of fractional digits, the width, and the
//! alignment. A precision also applies when choosing the unit, so it can change the
//! unit. The alternate form displays the plain number of bytes:
//!
//! ```rust
//! # use byte_calc::NumBytes;
//! assert_eq!(format!("{:.3}", NumBytes::bytes(1_234_567)), "1.177MiB");
//! assert_eq!(format!("{:.0}", NumBytes::megabytes(1500)), "1GiB");
//! assert_eq!(format!("{:>8}", NumBytes::kibibytes(4)), "    4KiB");
//! assert_eq!(format!("{:#}", NumBytes::kibibytes(4)), "4096");
//! ```
//!
//!
//! ## Parsing
//!
//! Byte sizes must follow the following syntax:
//!
//! ```plain
//! ⟨byte-size⟩  ::=  ⟨int⟩ [ '.' ⟨int⟩ ] [ ' '* ⟨unit⟩ ]
//! ⟨int⟩  ::=  [0-9_]* [0-9] [0-9_]*
//! ⟨unit⟩ ::=  'B' | 'K' … 'E' | 'kB' … 'EB' | 'KiB' … 'EiB' (case-insensitive)
//! ```
//!
//! The units (`K` ... `E`) are interpreted as binary units (`KiB` ...  `EiB`). Generally,
//! unit parsing is case-insensitive. Fractions convert to whole bytes rounding down, so
//! `1.5B` is one byte.
//!
//! ```rust
//! # use core::str::FromStr;
//! # use byte_calc::NumBytes;
//! assert_eq!(NumBytes::from_str("5").unwrap(), NumBytes::bytes(5));
//! assert_eq!(NumBytes::from_str("2.5KiB").unwrap(), NumBytes::bytes(2560));
//! assert_eq!(NumBytes::from_str("2_000kB").unwrap(), NumBytes::megabytes(2));
//! ```
//!
//! Parsing also works in `const` contexts using [`NumBytes::parse_str`] or
//! [`NumBytes::parse_ascii`]:
//!
//! ```rust
//! # use core::str::FromStr;
//! # use byte_calc::NumBytes;
//! const BLOCK_SIZE: NumBytes = match NumBytes::parse_str("4KiB") {
//!     Ok(value) => value,
//!     Err(_) => panic!("invalid format"),
//! };
//! ```
//!
//! The parser has been extensively fuzz-tested, ensuring that no input leads to panics.
//!
//!
//! ## Serialization and Deserialization
//!
//! By enabling the `serde` feature, [`NumBits`], [`NumBytes`], and [`NumBlocks`] can be
//! serialized and deserialized. All three types serialize as [`u64`] integers.
//! Deserialization of [`NumBytes`] is also supported from strings.

pub mod errors;

/// Tests the examples in the README.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;

use crate::errors::{ArithmeticError, ByteUnitParseError, NumBytesParseError};

/// Auxiliary macro as a replacement for `?` in `const` contexts.
macro_rules! const_try {
    ($expr:expr) => {
        match $expr {
            Ok(value) => value,
            Err(error) => return Err(error),
        }
    };
}

/// Auxiliary macro for the definition of [`u64`] wrapper types.
macro_rules! define_types {
    ($($name:ident, $type:literal;)*) => {
        $(
            #[doc = concat!("Represents a number of _", $type, "_.")]
            #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub struct $name {
                #[doc = concat!("Raw number of ", $type, ".")]
                pub raw: u64,
            }

            impl $name {
                #[doc = concat!(
                    "Construct [`", stringify!($name),
                    "`] from the provided raw number of ", $type, "."
                )]
                pub const fn new(raw: u64) -> Self {
                    Self { raw }
                }

                #[doc = concat!("Zero ", $type, ".")]
                pub const ZERO: Self = Self::new(0);

                /// Round down to a multiple of `align`.
                ///
                /// # Panics
                ///
                /// Panics if `align` is zero.
                #[must_use]
                pub const fn align_floor(self, align: Self) -> Self {
                    assert!(align.raw != 0, "alignment is zero");
                    Self::new(self.raw - self.raw % align.raw)
                }

                /// Round up to a multiple of `align`.
                ///
                /// # Panics
                ///
                /// Panics if `align` is zero or the result does not fit into [`u64`].
                #[must_use]
                pub const fn align_ceil(self, align: Self) -> Self {
                    match self.checked_align_ceil(align) {
                        Ok(value) => value,
                        Err(ArithmeticError::DivisionByZero) => panic!("alignment is zero"),
                        Err(_) => panic!(concat!("overflow aligning ", $type)),
                    }
                }

                /// Checked rounding up to a multiple of `align`.
                ///
                /// # Errors
                ///
                /// Returns [`ArithmeticError::DivisionByZero`] if `align` is zero and
                /// [`ArithmeticError::Overflow`] if the result does not fit into [`u64`].
                pub const fn checked_align_ceil(self, align: Self) -> Result<Self, ArithmeticError> {
                    if align.raw == 0 {
                        return Err(ArithmeticError::DivisionByZero);
                    }
                    match self.raw.checked_next_multiple_of(align.raw) {
                        Some(raw) => Ok(Self::new(raw)),
                        None => Err(ArithmeticError::Overflow),
                    }
                }

                /// Saturating subtraction.
                #[must_use]
                pub fn saturating_sub<V: Into<Self>>(self, rhs: V) -> Self {
                    Self::new(self.raw.saturating_sub(rhs.into().raw))
                }

                /// Saturating addition.
                #[must_use]
                pub fn saturating_add<V: Into<Self>>(self, rhs: V) -> Self {
                    Self::new(self.raw.saturating_add(rhs.into().raw))
                }

                /// Checked addition.
                ///
                /// # Errors
                ///
                /// Returns [`ArithmeticError::Overflow`] if the addition overflows.
                pub fn checked_add<V: Into<Self>>(self, rhs: V) -> Result<Self, ArithmeticError> {
                    self.raw
                        .checked_add(rhs.into().raw)
                        .map(Self::new)
                        .ok_or(ArithmeticError::Overflow)
                }

                /// Checked subtraction.
                ///
                /// # Errors
                ///
                /// Returns [`ArithmeticError::Underflow`] if the subtraction underflows.
                pub fn checked_sub<V: Into<Self>>(self, rhs: V) -> Result<Self, ArithmeticError> {
                    self.raw
                        .checked_sub(rhs.into().raw)
                        .map(Self::new)
                        .ok_or(ArithmeticError::Underflow)
                }

                /// Checked multiplication.
                ///
                /// # Errors
                ///
                /// Returns [`ArithmeticError::Overflow`] if the multiplication overflows.
                pub fn checked_mul<V: Into<Self>>(self, rhs: V) -> Result<Self, ArithmeticError> {
                    self.raw
                        .checked_mul(rhs.into().raw)
                        .map(Self::new)
                        .ok_or(ArithmeticError::Overflow)
                }

                /// Checked division.
                ///
                /// # Errors
                ///
                /// Returns [`ArithmeticError::DivisionByZero`] if `rhs` is zero.
                pub fn checked_div<V: Into<Self>>(self, rhs: V) -> Result<Self, ArithmeticError> {
                    self.raw
                        .checked_div(rhs.into().raw)
                        .map(Self::new)
                        .ok_or(ArithmeticError::DivisionByZero)
                }
            }

            impl core::convert::From<u64> for $name {
                fn from(value: u64) -> Self {
                    Self::new(value)
                }
            }

            impl core::ops::Add for $name {
                type Output = $name;

                fn add(self, rhs: Self) -> Self::Output {
                    self + rhs.raw
                }
            }

            impl core::ops::Add<u64> for $name {
                type Output = $name;

                fn add(self, rhs: u64) -> Self::Output {
                    Self::new(self.raw.checked_add(rhs).expect(concat!("overflow adding ", $type)))
                }
            }

            impl core::ops::AddAssign for $name {
                fn add_assign(&mut self, rhs: Self) {
                    *self = *self + rhs;
                }
            }

            impl core::ops::AddAssign<u64> for $name {
                fn add_assign(&mut self, rhs: u64) {
                    *self = *self + rhs;
                }
            }

            impl core::ops::Sub for $name {
                type Output = $name;

                fn sub(self, rhs: Self) -> Self::Output {
                    self - rhs.raw
                }
            }

            impl core::ops::Sub<u64> for $name {
                type Output = $name;

                fn sub(self, rhs: u64) -> Self::Output {
                    Self::new(self.raw.checked_sub(rhs).expect(concat!("underflow subtracting ", $type)))
                }
            }

            impl core::ops::SubAssign for $name {
                fn sub_assign(&mut self, rhs: Self) {
                    *self = *self - rhs;
                }
            }

            impl core::ops::SubAssign<u64> for $name {
                fn sub_assign(&mut self, rhs: u64) {
                    *self = *self - rhs;
                }
            }

            impl core::ops::Mul for $name {
                type Output = $name;

                fn mul(self, rhs: Self) -> Self::Output {
                    self * rhs.raw
                }
            }

            impl core::ops::Mul<u64> for $name {
                type Output = $name;

                fn mul(self, rhs: u64) -> Self::Output {
                    Self::new(self.raw.checked_mul(rhs).expect(concat!("overflow multiplying ", $type)))
                }
            }

            impl core::ops::MulAssign for $name {
                fn mul_assign(&mut self, rhs: Self) {
                    *self = *self * rhs;
                }
            }

            impl core::ops::MulAssign<u64> for $name {
                fn mul_assign(&mut self, rhs: u64) {
                    *self = *self * rhs;
                }
            }

            impl core::ops::Div for $name {
                type Output = $name;

                fn div(self, rhs: Self) -> Self::Output {
                    self / rhs.raw
                }
            }

            impl core::ops::Div<u64> for $name {
                type Output = $name;

                fn div(self, rhs: u64) -> Self::Output {
                    Self::new(self.raw.checked_div(rhs).expect("division by zero"))
                }
            }

            impl core::ops::DivAssign for $name {
                fn div_assign(&mut self, rhs: Self) {
                    *self = *self / rhs;
                }
            }

            impl core::ops::DivAssign<u64> for $name {
                fn div_assign(&mut self, rhs: u64) {
                    *self = *self / rhs;
                }
            }

            impl PartialEq<u64> for $name {
                fn eq(&self, other: &u64) -> bool {
                    self.raw == *other
                }
            }

            impl PartialEq<$name> for u64 {
                fn eq(&self, other: &$name) -> bool {
                    *self == other.raw
                }
            }

            impl PartialOrd<u64> for $name {
                fn partial_cmp(&self, other: &u64) -> Option<core::cmp::Ordering> {
                    self.raw.partial_cmp(other)
                }
            }

            impl PartialOrd<$name> for u64 {
                fn partial_cmp(&self, other: &$name) -> Option<core::cmp::Ordering> {
                    self.partial_cmp(&other.raw)
                }
            }
        )*
    };
}

define_types! {
    NumBits, "bits";
    NumBytes, "bytes";
    NumBlocks, "blocks";
}

impl NumBits {
    /// Convert the number of bits to a number of bytes rounding down.
    #[must_use]
    pub const fn to_bytes_floor(self) -> NumBytes {
        NumBytes::new(self.raw / 8)
    }

    /// Convert the number of bits to a number of bytes rounding up.
    #[must_use]
    pub const fn to_bytes_ceil(self) -> NumBytes {
        NumBytes::new(self.raw.div_ceil(8))
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for NumBits {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_u64(self.raw)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for NumBits {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Ok(Self::new(u64::deserialize(deserializer)?))
    }
}

impl core::fmt::Display for NumBits {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}bits", self.raw)
    }
}

/// Auxiliary macro for implementing an operator for a combination of bits and bytes.
macro_rules! impl_bit_byte_op {
    ($($trait:ident, $func:ident, $trait_assign:ident, $func_assign:ident;)*) => {
        $(
            impl core::ops::$trait<NumBytes> for NumBits {
                type Output = NumBits;

                fn $func(self, rhs: NumBytes) -> Self::Output {
                    self.$func(rhs.to_bits())
                }
            }

            impl core::ops::$trait<NumBits> for NumBytes {
                type Output = NumBits;

                fn $func(self, rhs: NumBits) -> Self::Output {
                    self.to_bits().$func(rhs)
                }
            }

            impl core::ops::$trait_assign<NumBytes> for NumBits {
                fn $func_assign(&mut self, rhs: NumBytes) {
                    self.$func_assign(rhs.to_bits());
                }
            }
        )*
    };
}

impl_bit_byte_op! {
    Add, add, AddAssign, add_assign;
    Sub, sub, SubAssign, sub_assign;
}

impl From<NumBytes> for NumBits {
    fn from(value: NumBytes) -> Self {
        value.to_bits()
    }
}

impl NumBytes {
    /// Construct [`NumBytes`] from the provided raw number of bytes, panicking with
    /// `msg` if `n` does not fit into a [`u64`] (only possible if `usize` is wider than
    /// 64 bits). Use [`NumBytes::try_from`] instead to handle this without panicking.
    ///
    /// # Panics
    ///
    /// Panics with `msg` if `n` exceeds [`u64::MAX`].
    #[must_use]
    pub const fn expect_from_usize(n: usize, msg: &str) -> Self {
        match checked_u64_from_u128(n as u128) {
            Some(raw) => Self::new(raw),
            None => panic!("{}", msg),
        }
    }

    /// Convert the number of bytes to a number of bits.
    ///
    /// # Panics
    ///
    /// Panics if the number of bits does not fit into [`u64`].
    #[must_use]
    pub const fn to_bits(self) -> NumBits {
        NumBits::new(
            self.raw
                .checked_mul(8)
                .expect("overflow converting bytes to bits"),
        )
    }

    /// Compute a number of blocks rounding down.
    ///
    /// # Panics
    ///
    /// Panics if `block_size` is zero.
    #[must_use]
    pub const fn to_blocks_floor(self, block_size: NumBytes) -> NumBlocks {
        NumBlocks::new(
            self.raw
                .checked_div(block_size.raw)
                .expect("division by zero, block size is zero"),
        )
    }

    /// Compute a number of blocks rounding up.
    ///
    /// # Panics
    ///
    /// Panics if `block_size` is zero.
    #[must_use]
    pub const fn to_blocks_ceil(self, block_size: NumBytes) -> NumBlocks {
        assert!(block_size.raw != 0, "division by zero, block size is zero");
        NumBlocks::new(self.raw.div_ceil(block_size.raw))
    }

    /// Convert the number of bytes to [`usize`], panicking with `msg` if it does not
    /// fit. Use [`TryFrom`]/[`TryInto`] instead to handle this without panicking, e.g.,
    /// for a size read from untrusted input.
    ///
    /// # Panics
    ///
    /// Panics with `msg` if the value does not fit into [`usize`].
    #[must_use]
    pub const fn expect_usize(self, msg: &str) -> usize {
        match checked_usize_from_u128(self.raw as u128) {
            Some(value) => value,
            None => panic!("{}", msg),
        }
    }

    /// Splits the number into a whole and a fractional part based on the provided unit.
    #[must_use]
    pub const fn split_fractional(self, unit: ByteUnit) -> (u64, u64) {
        let whole = self.raw / unit.num_bytes().raw;
        let fractional = self.raw % unit.num_bytes().raw;
        (whole, fractional)
    }

    /// Unit that [`Display`](core::fmt::Display) uses without an explicit precision.
    ///
    /// Of the largest decimal unit and the largest binary unit that are not larger than
    /// the number, this is the one that displays the number exactly with at most two
    /// fractional digits, preferring fewer digits and then the larger unit. If neither
    /// does, it is the binary unit.
    #[must_use]
    pub const fn display_unit(self) -> ByteUnit {
        self.display_unit_with_precision(DEFAULT_PRECISION)
    }

    /// Display the number with decimal units, such as `MB`, only.
    #[must_use]
    pub const fn display_decimal(self) -> DisplayDecimal {
        DisplayDecimal(self)
    }

    /// Display the number with binary units, such as `MiB`, only.
    #[must_use]
    pub const fn display_binary(self) -> DisplayBinary {
        DisplayBinary(self)
    }

    /// Unit that displays the number exactly with at most `precision` fractional digits,
    /// as described for [`NumBytes::display_unit`].
    const fn display_unit_with_precision(self, precision: u32) -> ByteUnit {
        let binary = self.largest_unit(false);
        let decimal = self.largest_unit(true);
        let binary_digits = self.exact_fraction_digits(binary, precision);
        let decimal_digits = self.exact_fraction_digits(decimal, precision);
        let prefer_decimal = match (binary_digits, decimal_digits) {
            (Some(binary_digits), Some(decimal_digits)) => {
                decimal_digits < binary_digits
                    || (decimal_digits == binary_digits
                        && decimal.num_bytes().raw > binary.num_bytes().raw)
            }
            (None, Some(_)) => true,
            (_, None) => false,
        };
        if prefer_decimal { decimal } else { binary }
    }

    /// Number of fractional digits that display the number exactly in `unit`, if it is
    /// at most `precision`.
    const fn exact_fraction_digits(self, unit: ByteUnit, precision: u32) -> Option<u32> {
        let unit_bytes = unit.num_bytes().raw as u128;
        let mut remainder = self.raw as u128 % unit_bytes;
        let mut digits = 0;
        while remainder != 0 {
            if digits == precision {
                return None;
            }
            remainder = remainder * 10 % unit_bytes;
            digits += 1;
        }
        Some(digits)
    }

    /// Largest binary or decimal unit that is not larger than the number.
    const fn largest_unit(self, decimal: bool) -> ByteUnit {
        let mut unit_idx = ByteUnit::UNITS.len() - 1;
        while unit_idx > 0 {
            let unit_bytes = ByteUnit::UNITS[unit_idx].num_bytes().raw;
            // Binary units are powers of two, decimal units are not.
            if unit_bytes.is_power_of_two() != decimal && unit_bytes <= self.raw {
                break;
            }
            unit_idx -= 1;
        }
        ByteUnit::UNITS[unit_idx]
    }

    /// Write the number in the given unit, padded according to the formatter's options.
    fn fmt_with_unit(self, f: &mut core::fmt::Formatter<'_>, unit: ByteUnit) -> core::fmt::Result {
        use core::fmt::Write;
        // `u64::MAX` bytes with 19 fractional digits and a unit take 44 characters.
        let mut buffer = StackString::<48>::new();
        let (whole, fractional) = self.split_fractional(unit);
        write!(buffer, "{whole}")?;
        // The `min` bounds the precision by `base10_fractional_digits()` (at most 19)
        // before casting down to `u32`, so the cast never truncates.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "bounded above by base10_fractional_digits(), which fits into u32"
        )]
        let precision = f
            .precision()
            .unwrap_or(DEFAULT_PRECISION as usize)
            .min(unit.base10_fractional_digits() as usize) as u32;
        if !matches!(unit, ByteUnit::Byte) && precision > 0 {
            let fractional_base = 10u64.pow(precision);
            // Convert the fractional part to base 10, truncating it to the precision. The
            // computation uses 128-bit integers to prevent overflows. `fractional` is a
            // remainder of `unit.num_bytes()`, so the result is strictly less than
            // `fractional_base`, which fits into `u64`.
            #[expect(
                clippy::cast_possible_truncation,
                reason = "bounded above by fractional_base, which fits into u64"
            )]
            let mut fractional_value = (u128::from(fractional) * u128::from(fractional_base)
                / u128::from(unit.num_bytes().raw)) as u64;
            let mut digits = precision as usize;
            if f.precision().is_none() {
                // Without an explicit precision, trailing zeros carry no information.
                while digits > 0 && fractional_value.is_multiple_of(10) {
                    fractional_value /= 10;
                    digits -= 1;
                }
            }
            if digits > 0 {
                write!(buffer, ".{fractional_value:0digits$}")?;
            }
        }
        buffer.write_str(unit.as_str())?;
        pad(f, buffer.as_str())
    }

    /// Parse a byte size string.
    ///
    /// # Errors
    ///
    /// Returns [`NumBytesParseError`] if `s` does not follow the byte size grammar
    /// described at the crate root, or if the parsed value overflows [`u64`].
    pub const fn parse_str(s: &str) -> Result<NumBytes, NumBytesParseError> {
        Self::parse_ascii(s.as_bytes())
    }

    /// Parse a byte size ASCII string.
    ///
    /// # Errors
    ///
    /// Returns [`NumBytesParseError`] if `buffer` does not follow the byte size grammar
    /// described at the crate root, or if the parsed value overflows [`u64`].
    pub const fn parse_ascii(buffer: &[u8]) -> Result<NumBytes, NumBytesParseError> {
        /// Split a non-empty run of digits and underscores off the front of `buffer`.
        const fn split_digits(buffer: &[u8]) -> Result<(&[u8], &[u8]), NumBytesParseError> {
            let mut end = 0;
            let mut has_digits = false;
            while end < buffer.len() {
                match buffer[end] {
                    b'0'..=b'9' => has_digits = true,
                    b'_' => {}
                    _ => break,
                }
                end += 1;
            }
            if has_digits {
                Ok(buffer.split_at(end))
            } else {
                Err(NumBytesParseError::Format)
            }
        }

        let (whole_digits, mut buffer) = const_try!(split_digits(buffer));
        let mut fraction_digits: &[u8] = &[];
        if let Some((b'.', tail)) = buffer.split_first() {
            (fraction_digits, buffer) = const_try!(split_digits(tail));
        }
        while let Some((b' ', tail)) = buffer.split_first() {
            buffer = tail;
        }
        let unit = if buffer.is_empty() {
            ByteUnit::Byte
        } else {
            match ByteUnit::parse_ascii(buffer) {
                Ok(unit) => unit,
                Err(_) => return Err(NumBytesParseError::Format),
            }
        };
        let unit_bytes = unit.num_bytes().raw;

        let mut whole = 0u64;
        let mut index = 0;
        while index < whole_digits.len() {
            if let b'0'..=b'9' = whole_digits[index] {
                let digit = (whole_digits[index] - b'0') as u64;
                whole = match whole.checked_mul(10) {
                    Some(shifted) => match shifted.checked_add(digit) {
                        Some(value) => value,
                        None => return Err(NumBytesParseError::Overflow),
                    },
                    None => return Err(NumBytesParseError::Overflow),
                };
            }
            index += 1;
        }
        let Some(value) = whole.checked_mul(unit_bytes) else {
            return Err(NumBytesParseError::Overflow);
        };

        // The fraction's bytes are `floor(0.d1 d2 … dn × unit_bytes)`. Going from the
        // last digit to the first, `carry` is the floor of the bytes that the digits from
        // the current one onwards denote, shifted to start at the current digit:
        // `floor((d_i × unit_bytes + carry) / 10)`. This is exact for any number of
        // digits, and `carry` stays below `unit_bytes`, so `d_i × unit_bytes + carry`
        // stays below `10 × unit_bytes`, which fits into `u128`.
        let mut carry = 0u128;
        let mut index = fraction_digits.len();
        while index > 0 {
            index -= 1;
            if let b'0'..=b'9' = fraction_digits[index] {
                let digit = (fraction_digits[index] - b'0') as u128;
                carry = (digit * unit_bytes as u128 + carry) / 10;
            }
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the fraction's bytes are below the unit's bytes, which fit into u64"
        )]
        let fraction = carry as u64;
        match value.checked_add(fraction) {
            Some(value) => Ok(NumBytes::new(value)),
            None => Err(NumBytesParseError::Overflow),
        }
    }
}

impl core::fmt::Display for NumBytes {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if f.alternate() {
            return self.raw.fmt(f);
        }
        // The cast never truncates, as precisions beyond 19 digits are bounded first.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "bounded above by 19, which fits into u32"
        )]
        let precision = f
            .precision()
            .map_or(DEFAULT_PRECISION, |precision| precision.min(19) as u32);
        self.fmt_with_unit(f, self.display_unit_with_precision(precision))
    }
}

/// Displays a [`NumBytes`] with decimal units, such as `MB`, only.
///
/// Created by [`NumBytes::display_decimal`].
#[derive(Debug, Clone, Copy)]
pub struct DisplayDecimal(NumBytes);

impl core::fmt::Display for DisplayDecimal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt_with_unit(f, self.0.largest_unit(true))
    }
}

/// Displays a [`NumBytes`] with binary units, such as `MiB`, only.
///
/// Created by [`NumBytes::display_binary`].
#[derive(Debug, Clone, Copy)]
pub struct DisplayBinary(NumBytes);

impl core::fmt::Display for DisplayBinary {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt_with_unit(f, self.0.largest_unit(false))
    }
}

/// Number of fractional digits displayed when no precision is given.
const DEFAULT_PRECISION: u32 = 2;

/// Write `s` padded to the formatter's width with its fill and alignment.
///
/// [`Formatter::pad`](core::fmt::Formatter::pad) would also truncate `s` to the
/// precision, which byte sizes use for their fractional digits instead.
fn pad(f: &mut core::fmt::Formatter<'_>, s: &str) -> core::fmt::Result {
    use core::fmt::Write;
    let padding = f.width().unwrap_or(0).saturating_sub(s.chars().count());
    let (before, after) = match f.align() {
        Some(core::fmt::Alignment::Right) => (padding, 0),
        Some(core::fmt::Alignment::Center) => (padding / 2, padding - padding / 2),
        Some(core::fmt::Alignment::Left) | None => (0, padding),
    };
    let fill = f.fill();
    for _ in 0..before {
        f.write_char(fill)?;
    }
    f.write_str(s)?;
    for _ in 0..after {
        f.write_char(fill)?;
    }
    Ok(())
}

/// Fixed-capacity string for formatting without allocation.
struct StackString<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> StackString<N> {
    fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len])
            .expect("only complete UTF-8 strings are written")
    }
}

impl<const N: usize> core::fmt::Write for StackString<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        if end > N {
            return Err(core::fmt::Error);
        }
        self.bytes[self.len..end].copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

impl core::str::FromStr for NumBytes {
    type Err = NumBytesParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        NumBytes::parse_str(s)
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for NumBytes {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_u64(self.raw)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for NumBytes {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct Visitor;

        impl serde::de::Visitor<'_> for Visitor {
            type Value = NumBytes;

            fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                f.write_str("byte size")
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                NumBytes::parse_str(v)
                    .map_err(|_| E::invalid_value(serde::de::Unexpected::Str(v), &"byte size"))
            }

            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(NumBytes::new(v))
            }
        }

        deserializer.deserialize_u64(Visitor)
    }
}

impl NumBlocks {
    /// Convert the number of blocks to a number of bytes.
    ///
    /// # Panics
    ///
    /// Panics if the number of bytes does not fit into [`u64`].
    #[must_use]
    pub const fn to_bytes(self, block_size: NumBytes) -> NumBytes {
        NumBytes::new(
            self.raw
                .checked_mul(block_size.raw)
                .expect("overflow converting blocks to bytes"),
        )
    }
}

impl core::fmt::Display for NumBlocks {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}blocks", self.raw)
    }
}

/// Auxiliary macro for the definition of byte units.
macro_rules! define_units {
    ($($name:ident, $name_lower:ident, $suffix:literal, $suffix_lower:literal, $value:expr;)*) => {
        /// A _byte unit_ like Megabyte (MB) or Kibibyte (KiB).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum ByteUnit {
            /// Base unit of one byte.
            Byte,
            $(
                #[doc = concat!("1 ", $suffix, " is `", stringify!($value), "` bytes.")]
                $name,
            )*
        }

        impl ByteUnit {
            /// Slice of all units.
            pub const UNITS: &[Self] = &[Self::Byte, $(Self::$name),*];

            /// String representation of the unit.
            pub const fn as_str(self) -> &'static str {
                match self {
                    Self::Byte => "B",
                    $(
                        Self::$name => $suffix,
                    )*
                }
            }

            /// Number of bytes the unit corresponds to.
            pub const fn num_bytes(self) -> NumBytes {
                NumBytes::new(match self {
                    Self::Byte => 1,
                    $(
                        Self::$name => $value,
                    )*
                })
            }

            /// Parse the string representation of the unit (lowercase).
            const fn parse_ascii_lowercase(ascii: &[u8]) -> Result<Self, ByteUnitParseError> {
                #![expect(non_upper_case_globals)]
                $(
                    const $name: &[u8] = $suffix_lower.as_bytes();
                )*
                match ascii {
                    b"b" => Ok(Self::Byte),
                    b"k" => Ok(Self::Kibibyte),
                    b"m" => Ok(Self::Mebibyte),
                    b"g" => Ok(Self::Gibibyte),
                    b"t" => Ok(Self::Tebibyte),
                    b"p" => Ok(Self::Pebibyte),
                    b"e" => Ok(Self::Exbibyte),
                    $(
                        $name => Ok(Self::$name),
                    )*
                    _ => Err(ByteUnitParseError)
                }
            }

            /// The maximal number of digits of the fractional part of the unit.
            ///
            /// For instance, the maximal number of digits of `kB` is three. Everything
            /// beyond three digits represents fractional bytes.
            const fn base10_fractional_digits(self) -> u32 {
                match self {
                    Self::Byte => 0,
                    $(
                        Self::$name => (Self::$name.num_bytes().raw * 10 - 1).ilog10(),
                    )*
                }
            }
        }

        impl NumBytes {
            /// Construct [`NumBytes`] from the given number `n` of bytes.
            pub const fn bytes(n: u64) -> Self {
                Self::new(n)
            }

            $(
                #[doc = concat!("Construct [`NumBytes`] from the given number `n` of ", stringify!($name), "s.")]
                pub const fn $name_lower(n: u64) -> NumBytes {
                    NumBytes::new(n * $value)
                }
            )*
        }
    };
}

define_units! {
    Kilobyte, kilobytes, "kB", "kb", 10u64.pow(3);
    Kibibyte, kibibytes, "KiB", "kib", 1 << 10;
    Megabyte, megabytes, "MB", "mb", 10u64.pow(6);
    Mebibyte, mebibytes, "MiB", "mib", 1 << 20;
    Gigabyte, gigabytes, "GB", "gb", 10u64.pow(9);
    Gibibyte, gibibytes, "GiB", "gib", 1 << 30;
    Terabyte, terabytes, "TB", "tb", 10u64.pow(12);
    Tebibyte, tebibytes, "TiB", "tib", 1 << 40;
    Petabyte, petabytes, "PB", "pb", 10u64.pow(15);
    Pebibyte, pebibytes, "PiB", "pib", 1 << 50;
    Exabyte, exabytes, "EB", "eb", 10u64.pow(18);
    Exbibyte, exbibytes, "EiB", "eib", 1 << 60;
}

impl ByteUnit {
    /// Parse the string representation of a unit (case insensitive).
    ///
    /// # Errors
    ///
    /// Returns [`ByteUnitParseError`] if `ascii` is not a recognized unit suffix.
    pub const fn parse_ascii(ascii: &[u8]) -> Result<Self, ByteUnitParseError> {
        // We exploit the fact that we know the maximal length to make this work in
        // `const`.
        match ascii {
            [b1] => Self::parse_ascii_lowercase(&[b1.to_ascii_lowercase()]),
            [b1, b2] => {
                Self::parse_ascii_lowercase(&[b1.to_ascii_lowercase(), b2.to_ascii_lowercase()])
            }
            [b1, b2, b3] => Self::parse_ascii_lowercase(&[
                b1.to_ascii_lowercase(),
                b2.to_ascii_lowercase(),
                b3.to_ascii_lowercase(),
            ]),
            _ => Err(ByteUnitParseError),
        }
    }

    /// Parse the string representation of the unit (case insensitive).
    ///
    /// # Errors
    ///
    /// Returns [`ByteUnitParseError`] if `string` is not a recognized unit suffix.
    pub const fn parse_str(string: &str) -> Result<Self, ByteUnitParseError> {
        Self::parse_ascii(string.as_bytes())
    }
}

impl core::str::FromStr for ByteUnit {
    type Err = ByteUnitParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_str(s)
    }
}

impl From<ByteUnit> for NumBytes {
    fn from(value: ByteUnit) -> Self {
        value.num_bytes()
    }
}

impl core::convert::TryFrom<usize> for NumBytes {
    type Error = core::num::TryFromIntError;

    fn try_from(n: usize) -> Result<Self, Self::Error> {
        Ok(Self::new(u64::try_from(n)?))
    }
}

impl core::convert::TryFrom<NumBytes> for usize {
    type Error = core::num::TryFromIntError;

    fn try_from(value: NumBytes) -> Result<Self, Self::Error> {
        usize::try_from(value.raw)
    }
}

/// Type which has a well-defined length in bytes.
pub trait ByteLen {
    /// Length in bytes of the value.
    fn byte_len(&self) -> NumBytes;
}

impl ByteLen for str {
    fn byte_len(&self) -> NumBytes {
        NumBytes::expect_from_usize(
            self.len(),
            "length of an in-memory buffer always fits into u64",
        )
    }
}

impl ByteLen for [u8] {
    fn byte_len(&self) -> NumBytes {
        NumBytes::expect_from_usize(
            self.len(),
            "length of an in-memory buffer always fits into u64",
        )
    }
}

#[cfg(feature = "bytes")]
impl ByteLen for bytes::Bytes {
    fn byte_len(&self) -> NumBytes {
        NumBytes::expect_from_usize(
            self.len(),
            "length of an in-memory buffer always fits into u64",
        )
    }
}

#[cfg(feature = "bytes")]
impl ByteLen for bytes::BytesMut {
    fn byte_len(&self) -> NumBytes {
        NumBytes::expect_from_usize(
            self.len(),
            "length of an in-memory buffer always fits into u64",
        )
    }
}

/// Narrow a `u128` to a `u64`, `None` if it does not fit. Const-compatible counterpart
/// to `u64::try_from` (not const-stable), used where a narrowing conversion must remain
/// usable in `const fn`s, e.g. [`NumBytes::expect_from_usize`].
const fn checked_u64_from_u128(value: u128) -> Option<u64> {
    if value > u64::MAX as u128 {
        None
    } else {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "guarded above: value <= u64::MAX"
        )]
        {
            Some(value as u64)
        }
    }
}

/// Narrow a `u128` to a `usize`, `None` if it does not fit. Const-compatible
/// counterpart to `usize::try_from` (not const-stable), used where a narrowing
/// conversion must remain usable in `const fn`s, e.g. [`NumBytes::expect_usize`].
const fn checked_usize_from_u128(value: u128) -> Option<usize> {
    if value > usize::MAX as u128 {
        None
    } else {
        Some(value as usize)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::format;
    use std::string::ToString;

    use super::*;

    /// Byte units order by their number of bytes.
    #[test]
    fn byte_units_order_by_size() {
        let mut unit_iter = ByteUnit::UNITS.iter().peekable();
        while let Some(this) = unit_iter.next() {
            if let Some(next) = unit_iter.peek() {
                assert!(this.num_bytes() < next.num_bytes());
            }
        }
    }

    /// Verifies that sizes are displayed in a unit that shows them exactly if one does,
    /// and in the largest binary unit otherwise.
    #[test]
    fn display_prefers_exact_units() {
        for (bytes, displayed) in [
            (0, "0B"),
            (1023, "1023B"),
            (1500, "1.5kB"),
            (2560, "2.5KiB"),
            (4000, "4kB"),
            (4096, "4KiB"),
            (999_999, "976.56KiB"),
            (1_000_000, "1MB"),
            (1_024_000, "1000KiB"),
            (1_234_567, "1.17MiB"),
            (1_000_000_000, "1GB"),
            (1_050_000_000, "1.05GB"),
            (1_073_741_824, "1GiB"),
            (1_500_000_000, "1.5GB"),
            (2_684_354_560, "2.5GiB"),
        ] {
            assert_eq!(NumBytes::new(bytes).to_string(), displayed, "{bytes}");
        }
        for unit in ByteUnit::UNITS {
            assert_eq!(unit.num_bytes().display_unit(), *unit);
        }
        assert_eq!(
            NumBytes::megabytes(1).display_binary().to_string(),
            "976.56KiB"
        );
        assert_eq!(
            NumBytes::mebibytes(1).display_decimal().to_string(),
            "1.04MB"
        );
    }

    /// Verifies that zero, leading fractional zeros, and overlong fractions parse
    /// correctly.
    #[test]
    fn parse_handles_zeros_and_long_fractions() {
        assert_eq!(NumBytes::parse_str("0"), Ok(NumBytes::new(0)));
        assert_eq!(NumBytes::parse_str("0B"), Ok(NumBytes::new(0)));
        assert_eq!(NumBytes::parse_str("0.5MiB"), Ok(NumBytes::kibibytes(512)));
        assert_eq!(NumBytes::parse_str("1.05KiB"), Ok(NumBytes::bytes(1075)));
        assert_eq!(NumBytes::parse_str("0.05MiB"), Ok(NumBytes::bytes(52428)));
        assert_eq!(
            NumBytes::parse_str("1.000000000000000000000000000001MiB"),
            Ok(NumBytes::mebibytes(1))
        );
        assert_eq!(NumBytes::parse_str("_"), Err(NumBytesParseError::Format));
        assert_eq!(NumBytes::parse_str(".5K"), Err(NumBytesParseError::Format));
        assert_eq!(
            NumBytes::parse_str("18446744073709551616"),
            Err(NumBytesParseError::Overflow)
        );
    }

    /// Verifies that displayed sizes truncate to the precision and honor padding.
    #[test]
    fn display_truncates_and_pads() {
        assert_eq!(NumBytes::bytes(1536 + 1023).to_string(), "2.49KiB");
        assert_eq!(format!("{:.0}", NumBytes::bytes(1536)), "1KiB");
        assert_eq!(format!("{:.3}", NumBytes::bytes(1536)), "1.500KiB");
        assert_eq!(format!("{:<7}|", NumBytes::bytes(1536)), "1.5KiB |");
        assert_eq!(format!("{:^8}", NumBytes::bytes(1536)), " 1.5KiB ");
        assert_eq!(NumBytes::new(u64::MAX).to_string(), "15.99EiB");
        assert_eq!(
            format!("{:.19}", NumBytes::new(u64::MAX)),
            "18.446744073709551615EB"
        );
        assert_eq!(
            format!("{:.19}", NumBytes::new(u64::MAX).display_binary()),
            "15.9999999999999999991EiB"
        );
    }

    /// Each unit has as many fractional digits as its number of bytes needs.
    #[test]
    fn base10_fractional_digits_match_unit_sizes() {
        assert_eq!(ByteUnit::Byte.base10_fractional_digits(), 0);
        assert_eq!(ByteUnit::Kilobyte.base10_fractional_digits(), 3);
        assert_eq!(ByteUnit::Kibibyte.base10_fractional_digits(), 4);
        assert_eq!(ByteUnit::Exabyte.base10_fractional_digits(), 18);
        assert_eq!(ByteUnit::Exbibyte.base10_fractional_digits(), 19);
    }

    /// Checked addition reports overflow.
    #[test]
    fn checked_add_reports_overflow() {
        assert_eq!(NumBytes::new(1).checked_add(2u64), Ok(NumBytes::new(3)));
        assert_eq!(
            NumBytes::new(u64::MAX).checked_add(1u64),
            Err(ArithmeticError::Overflow)
        );
    }

    /// Checked subtraction reports underflow.
    #[test]
    fn checked_sub_reports_underflow() {
        assert_eq!(NumBytes::new(3).checked_sub(2u64), Ok(NumBytes::new(1)));
        assert_eq!(
            NumBytes::new(0).checked_sub(1u64),
            Err(ArithmeticError::Underflow)
        );
    }

    /// Checked multiplication reports overflow.
    #[test]
    fn checked_mul_reports_overflow() {
        assert_eq!(NumBytes::new(2).checked_mul(3u64), Ok(NumBytes::new(6)));
        assert_eq!(
            NumBytes::new(u64::MAX).checked_mul(2u64),
            Err(ArithmeticError::Overflow)
        );
    }

    /// Checked division reports division by zero.
    #[test]
    fn checked_div_reports_division_by_zero() {
        assert_eq!(NumBytes::new(6).checked_div(2u64), Ok(NumBytes::new(3)));
        assert_eq!(
            NumBytes::new(6).checked_div(0u64),
            Err(ArithmeticError::DivisionByZero)
        );
    }

    /// Converting from and to `usize` with `expect_*` round-trips.
    #[test]
    fn expect_from_usize_round_trips_expect_usize() {
        let bytes = NumBytes::expect_from_usize(5, "test value always fits");
        assert_eq!(bytes, NumBytes::new(5));
        assert_eq!(bytes.expect_usize("test value always fits"), 5);
    }

    /// Converting from and to `usize` with `TryFrom` round-trips.
    #[test]
    fn try_from_usize_and_back_round_trip() {
        let bytes = NumBytes::try_from(5usize).expect("5 always fits into u64");
        assert_eq!(bytes, NumBytes::new(5));
        assert_eq!(usize::try_from(bytes).expect("5 always fits into usize"), 5);
    }

    /// Alignment rounds to multiples and reports a zero alignment and overflow.
    #[test]
    fn align_rounds_to_multiples() {
        let align = NumBlocks::new(2048);
        assert_eq!(NumBlocks::new(0).align_floor(align), NumBlocks::ZERO);
        assert_eq!(NumBlocks::new(0).align_ceil(align), NumBlocks::ZERO);
        assert_eq!(
            NumBlocks::new(4096).align_floor(align),
            NumBlocks::new(4096)
        );
        assert_eq!(NumBlocks::new(4096).align_ceil(align), NumBlocks::new(4096));
        assert_eq!(
            NumBlocks::new(4097).align_floor(align),
            NumBlocks::new(4096)
        );
        assert_eq!(NumBlocks::new(4097).align_ceil(align), NumBlocks::new(6144));
        assert_eq!(
            NumBytes::new(u64::MAX).checked_align_ceil(NumBytes::new(2)),
            Err(ArithmeticError::Overflow)
        );
        assert_eq!(
            NumBits::new(1).checked_align_ceil(NumBits::ZERO),
            Err(ArithmeticError::DivisionByZero)
        );
        assert_eq!(
            NumBytes::new(u64::MAX).align_floor(NumBytes::new(2)),
            NumBytes::new(u64::MAX - 1)
        );
    }

    /// Alignment to zero panics instead of returning a nonsensical value.
    #[test]
    #[should_panic(expected = "alignment is zero")]
    fn align_floor_to_zero_panics() {
        let _ = NumBytes::new(1).align_floor(NumBytes::ZERO);
    }

    /// Long runs of zeros parse without overflowing the digit counters.
    #[test]
    fn parse_accepts_long_runs_of_zeros() {
        let zeros = "0".repeat(64);
        assert_eq!(
            NumBytes::parse_str(&format!("{zeros}1KiB")),
            Ok(NumBytes::kibibytes(1))
        );
        assert_eq!(
            NumBytes::parse_str(&format!("1.{zeros}5KiB")),
            Ok(NumBytes::kibibytes(1))
        );
        assert_eq!(
            NumBytes::parse_str(&format!("1.5{zeros}KiB")),
            Ok(NumBytes::bytes(1536))
        );
    }

    /// Fractions convert to bytes exactly, however many digits they have.
    #[test]
    fn parse_converts_fractions_exactly() {
        assert_eq!(
            NumBytes::parse_str("0.0009765625KiB"),
            Ok(NumBytes::bytes(1))
        );
        assert_eq!(
            NumBytes::parse_str("0.0009765624KiB"),
            Ok(NumBytes::bytes(0))
        );
        assert_eq!(NumBytes::parse_str("1.5"), Ok(NumBytes::bytes(1)));
        assert_eq!(
            NumBytes::parse_str("0.999999999999999999999999EiB"),
            Ok(NumBytes::new((1 << 60) - 1))
        );
        assert_eq!(
            NumBytes::parse_str("15.999999999999999999EiB"),
            Ok(NumBytes::new(u64::MAX - 1))
        );
        assert_eq!(
            NumBytes::parse_str("16EiB"),
            Err(NumBytesParseError::Overflow)
        );
        assert_eq!(NumBytes::parse_str("1."), Err(NumBytesParseError::Format));
        assert_eq!(
            NumBytes::parse_str(".5KiB"),
            Err(NumBytesParseError::Format)
        );
    }
}
