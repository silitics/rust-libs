#![no_main]

use libfuzzer_sys::fuzz_target;

use anyver::{Version, VersionReq};

fuzz_target!(|input: (&str, &str)| {
    let (requirement, version) = input;
    let Ok(requirement) = VersionReq::parse(requirement) else {
        return;
    };
    // A requirement displays in a form that parses back to it.
    assert_eq!(VersionReq::parse(&requirement.to_string()), Ok(requirement.clone()));
    if let Ok(version) = Version::parse(version) {
        let _ = requirement.matches(&version);
    }
});
