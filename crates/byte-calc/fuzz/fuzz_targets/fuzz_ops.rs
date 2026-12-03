#![no_main]

use libfuzzer_sys::fuzz_target;

use byte_calc::{NumBits, NumBlocks, NumBytes};

fuzz_target!(|pair: (u64, u64)| {
    let (left, right) = pair;
    test_ops::<NumBits>(left, right);
    test_ops::<NumBlocks>(left, right);
    test_ops::<NumBytes>(left, right);
});

fn test_ops<T: Type>(left: u64, right: u64) {
    if let Some(value) = left.checked_add(right) {
        assert_eq!(T::new(left) + T::new(right), T::new(value));
    }
    if let Some(value) = left.checked_sub(right) {
        assert_eq!(T::new(left) - T::new(right), T::new(value));
    }
    if let Some(value) = left.checked_mul(right) {
        assert_eq!(T::new(left) * T::new(right), T::new(value));
    }
    if let Some(value) = left.checked_div(right) {
        assert_eq!(T::new(left) / T::new(right), T::new(value));
    }
    if right != 0 {
        let floor = left - left % right;
        assert_eq!(T::new(left).align_floor(T::new(right)), T::new(floor));
        let ceil = if floor == left { Some(left) } else { floor.checked_add(right) };
        assert_eq!(T::new(left).checked_align_ceil(T::new(right)).ok(), ceil.map(T::new));
    }
}

trait Type:
    Sized
    + PartialEq
    + std::fmt::Debug
    + std::ops::Add<Output = Self>
    + std::ops::Sub<Output = Self>
    + std::ops::Mul<Output = Self>
    + std::ops::Div<Output = Self>
{
    fn new(raw: u64) -> Self;
    fn align_floor(self, align: Self) -> Self;
    fn checked_align_ceil(self, align: Self) -> Result<Self, byte_calc::errors::ArithmeticError>;
}

impl Type for NumBytes {
    fn new(raw: u64) -> Self {
        NumBytes::new(raw)
    }

    fn align_floor(self, align: Self) -> Self {
        NumBytes::align_floor(self, align)
    }

    fn checked_align_ceil(self, align: Self) -> Result<Self, byte_calc::errors::ArithmeticError> {
        NumBytes::checked_align_ceil(self, align)
    }
}

impl Type for NumBits {
    fn new(raw: u64) -> Self {
        NumBits::new(raw)
    }

    fn align_floor(self, align: Self) -> Self {
        NumBits::align_floor(self, align)
    }

    fn checked_align_ceil(self, align: Self) -> Result<Self, byte_calc::errors::ArithmeticError> {
        NumBits::checked_align_ceil(self, align)
    }
}

impl Type for NumBlocks {
    fn new(raw: u64) -> Self {
        NumBlocks::new(raw)
    }

    fn align_floor(self, align: Self) -> Self {
        NumBlocks::align_floor(self, align)
    }

    fn checked_align_ceil(self, align: Self) -> Result<Self, byte_calc::errors::ArithmeticError> {
        NumBlocks::checked_align_ceil(self, align)
    }
}
