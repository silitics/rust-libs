//! Initialization when a global subscriber is already set.

use si_observability::Initializer;

/// Verifies that initializing a second time fails instead of panicking.
#[test]
fn second_initializations_fail() {
    let _guard = Initializer::new("SI_OBSERVABILITY_TEST")
        .try_init()
        .expect("no global subscriber is set yet");
    assert!(
        Initializer::new("SI_OBSERVABILITY_TEST")
            .try_init()
            .is_err()
    );
}
