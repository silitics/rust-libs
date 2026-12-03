//! Settings of the initializer that override the environment.

use std::process::Command;

use si_observability::Initializer;
use tracing::level_filters::LevelFilter;

/// Environment variable that makes the test run as the logging child process.
const CHILD: &str = "SI_OBSERVABILITY_OVERRIDES_CHILD";

/// Environment variable prefix of the logging child process.
const PREFIX: &str = "SI_OBSERVABILITY_OVERRIDES_TEST";

/// Verifies that the stderr level overrides `APP_LOG` and that an unsupported
/// `APP_LOG_FORMAT` is logged as a warning. The logging runs in a child process, as it
/// configures itself from the environment and installs a global subscriber.
#[test]
fn stderr_levels_override_the_environment() {
    if std::env::var_os(CHILD).is_some() {
        let _guard = Initializer::new(PREFIX)
            .stderr_level(LevelFilter::WARN)
            .init();
        tracing::info!("hidden despite the environment");
        tracing::warn!("shown at the overriding level");
        return;
    }
    let output = Command::new(std::env::current_exe().expect("the test binary has a path"))
        .args(["--exact", "stderr_levels_override_the_environment"])
        .env(CHILD, "1")
        .env(format!("{PREFIX}_LOG"), "trace")
        .env(format!("{PREFIX}_LOG_FORMAT"), "unsupported")
        .output()
        .expect("the child process runs");
    assert!(output.status.success(), "{output:?}");
    let stderr = String::from_utf8(output.stderr).expect("log output is UTF-8");
    assert!(stderr.contains("shown at the overriding level"), "{stderr}");
    assert!(stderr.contains("unsupported log format"), "{stderr}");
    assert!(!stderr.contains("hidden"), "{stderr}");
}
