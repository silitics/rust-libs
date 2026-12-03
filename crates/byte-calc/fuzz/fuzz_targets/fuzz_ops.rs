#![no_main]

use libfuzzer_sys::fuzz_target;

use byte_calc::{NumBits, NumBlocks, NumBytes};

/// Check that the operators and `checked_*` methods of `$type` agree with those of `u64`.
macro_rules! test_ops {
    ($type:ident, $left:expr, $right:expr) => {{
        let (left, right): (u64, u64) = ($left, $right);
        let (a, b) = ($type::new(left), $type::new(right));
        assert_eq!(a.checked_add(b).map($type::get), left.checked_add(right));
        assert_eq!(a.checked_sub(b).map($type::get), left.checked_sub(right));
        assert_eq!(a.checked_mul(right).map($type::get), left.checked_mul(right));
        assert_eq!(a.checked_div(right).map($type::get), left.checked_div(right));
        if let Some(sum) = left.checked_add(right) {
            assert_eq!((a + b).get(), sum);
        }
        if let Some(difference) = left.checked_sub(right) {
            assert_eq!((a - b).get(), difference);
        }
        if let Some(product) = left.checked_mul(right) {
            assert_eq!((a * right).get(), product);
        }
        if right != 0 {
            assert_eq!((a / right).get(), left / right);
            assert_eq!(a / b, left / right);
            assert_eq!((a % b).get(), left % right);
            let floor = left - left % right;
            assert_eq!(a.align_floor(b).get(), floor);
            let ceil = if floor == left { Some(left) } else { floor.checked_add(right) };
            assert_eq!(a.checked_align_ceil(b).map($type::get), ceil);
        } else {
            assert_eq!(a.checked_align_ceil(b), None);
        }
    }};
}

fuzz_target!(|pair: (u64, u64)| {
    let (left, right) = pair;
    test_ops!(NumBits, left, right);
    test_ops!(NumBlocks, left, right);
    test_ops!(NumBytes, left, right);
});
