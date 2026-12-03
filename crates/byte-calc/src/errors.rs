//! Error types.

/// Unable to parse byte unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteUnitParseError;

impl core::fmt::Display for ByteUnitParseError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("unable to parse byte unit, the provided unit is invalid")
    }
}

impl core::error::Error for ByteUnitParseError {}

/// Unable to parse number of bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumBytesParseError {
    /// The string is not a number of bytes, optionally followed by a unit.
    Format,
    /// The number of bytes does not fit into a `u64`.
    Overflow,
}

impl core::fmt::Display for NumBytesParseError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            NumBytesParseError::Format => {
                f.write_str("unable to parse number of bytes, invalid format")
            }
            NumBytesParseError::Overflow => {
                f.write_str("unable to parse number of bytes, number does not fit into `u64`")
            }
        }
    }
}

impl core::error::Error for NumBytesParseError {}

/// Error returned by checked arithmetic on [`NumBits`](crate::NumBits),
/// [`NumBytes`](crate::NumBytes), and [`NumBlocks`](crate::NumBlocks).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticError {
    /// The operation overflowed.
    Overflow,
    /// The operation underflowed.
    Underflow,
    /// Division by zero.
    DivisionByZero,
}

impl core::fmt::Display for ArithmeticError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            ArithmeticError::Overflow => "arithmetic overflow",
            ArithmeticError::Underflow => "arithmetic underflow",
            ArithmeticError::DivisionByZero => "division by zero",
        })
    }
}

impl core::error::Error for ArithmeticError {}
