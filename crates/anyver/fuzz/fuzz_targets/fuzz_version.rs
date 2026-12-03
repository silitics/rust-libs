#![no_main]

use std::cmp::Ordering;

use libfuzzer_sys::fuzz_target;

use anyver::Version;

fuzz_target!(|input: (&str, &str)| {
    let (left, right) = input;
    let (Ok(left), Ok(right)) = (Version::parse(left), Version::parse(right)) else {
        return;
    };
    // A version displays as spelled and parses back to itself.
    assert_eq!(Version::parse(&left.to_string()), Ok(left.clone()));
    // The order is consistent with equality and refines precedence.
    assert_eq!(left.cmp(&right) == Ordering::Equal, left == right);
    assert_eq!(left.cmp(&right), right.cmp(&left).reverse());
    assert_eq!(
        left.cmp_precedence(&right),
        right.cmp_precedence(&left).reverse()
    );
    if left.cmp_precedence(&right) != Ordering::Equal {
        assert_eq!(left.cmp(&right), left.cmp_precedence(&right));
    }
});
