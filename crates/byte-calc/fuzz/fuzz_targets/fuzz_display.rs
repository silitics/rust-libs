#![no_main]

use libfuzzer_sys::fuzz_target;

use byte_calc::NumBytes;

fuzz_target!(|data: &[u8]| {
    if let Ok(num) = NumBytes::parse_ascii(data) {
        // The alternate form is the exact number of bytes and parses back to it.
        assert_eq!(NumBytes::parse_str(&format!("{num:#}")), Ok(num));
        // The default form truncates, so it never parses to more than the actual size.
        let displayed = NumBytes::parse_str(&num.to_string()).expect("display output parses");
        assert!(displayed <= num);
    }
});
