//! Initialization when the application already set a `log` logger.

use si_observability::Initializer;

/// Logger that discards every record.
struct DiscardingLogger;

impl log::Log for DiscardingLogger {
    fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
        false
    }

    fn log(&self, _record: &log::Record<'_>) {}

    fn flush(&self) {}
}

/// Verifies that initialization succeeds and returns its guard although `log` records
/// cannot be forwarded, as another logger is set.
#[test]
fn initialization_succeeds_with_another_log_logger() {
    log::set_logger(&DiscardingLogger).expect("no logger is set yet");
    let guard = Initializer::new("SI_OBSERVABILITY_TEST")
        .try_init()
        .expect("the subscriber can be set");
    tracing::info!("still logged through tracing");
    guard.finalize();
}
