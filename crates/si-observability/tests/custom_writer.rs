//! Logging to stderr through a custom writer.

use std::io;
use std::sync::{Arc, Mutex};

use si_observability::Initializer;

/// Writer appending to a shared buffer.
#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl io::Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .expect("the buffer lock is not poisoned")
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Verifies that a custom writer receives events at the default level only.
#[test]
fn custom_writers_receive_events_at_the_default_level() {
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let _guard = Initializer::new("SI_OBSERVABILITY_TEST")
        .with_stderr_writer(move || writer.clone())
        .try_init()
        .expect("no global subscriber is set yet");
    tracing::info!("hello from the test");
    tracing::debug!("hidden by the default level");
    let output = String::from_utf8(buffer.0.lock().expect("not poisoned").clone())
        .expect("log output is UTF-8");
    assert!(output.contains("hello from the test"), "{output}");
    assert!(!output.contains("hidden"), "{output}");
}
