//! Export of traces and logs via OTLP over HTTP.
#![cfg(any(feature = "otlp-traces", feature = "otlp-logs"))]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::mpsc;

use si_observability::Initializer;

/// Environment variable that makes the test run as the exporting child process.
const CHILD: &str = "SI_OBSERVABILITY_OTLP_CHILD";

/// Environment variable prefix of the exporting child process.
const PREFIX: &str = "SI_OBSERVABILITY_OTLP_TEST";

/// Verifies that traces and logs reach an OTLP endpoint, if their features are enabled,
/// and that finalizing flushes them. The export runs in a child process, as it configures
/// itself from the environment and installs a global subscriber.
#[test]
fn traces_and_logs_are_exported() {
    if std::env::var_os(CHILD).is_some() {
        export();
        return;
    }
    let listener = TcpListener::bind("127.0.0.1:0").expect("binding to localhost succeeds");
    let address = listener.local_addr().expect("the listener has an address");
    let (paths, received) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let paths = paths.clone();
            std::thread::spawn(move || serve(stream, &paths));
        }
    });
    let status = Command::new(std::env::current_exe().expect("the test binary exists"))
        .args(["--exact", "traces_and_logs_are_exported", "--nocapture"])
        .env(CHILD, "1")
        .env(format!("{PREFIX}_LOG_OTLP"), "info")
        .env("OTEL_EXPORTER_OTLP_ENDPOINT", format!("http://{address}"))
        .env("NO_PROXY", "127.0.0.1")
        .status()
        .expect("the child process starts");
    assert!(status.success(), "the child process failed");
    let paths = received.try_iter().collect::<Vec<_>>();
    let exported = |signal: &str| paths.iter().any(|path| *path == format!("/v1/{signal}"));
    assert_eq!(
        exported("traces"),
        cfg!(feature = "otlp-traces"),
        "{paths:?}"
    );
    assert_eq!(exported("logs"), cfg!(feature = "otlp-logs"), "{paths:?}");
}

/// Environment variable that makes the test run as the strictly initializing child
/// process.
const STRICT_CHILD: &str = "SI_OBSERVABILITY_OTLP_STRICT_CHILD";

/// Verifies that strict initialization fails if a requested exporter cannot be created.
#[test]
fn strict_initialization_fails_without_exporters() {
    if std::env::var_os(STRICT_CHILD).is_some() {
        let error = Initializer::new(PREFIX)
            .strict_otlp()
            .try_init()
            .expect_err("the endpoint is invalid");
        assert!(
            error.to_string().starts_with("unable to create OTLP"),
            "{error}"
        );
        // The failed attempt sets no subscriber, so initializing without OTLP succeeds.
        let _guard = Initializer::new("SI_OBSERVABILITY_OTLP_RECOVERY")
            .try_init()
            .expect("no global subscriber is set yet");
        return;
    }
    let status = Command::new(std::env::current_exe().expect("the test binary exists"))
        .args(["--exact", "strict_initialization_fails_without_exporters"])
        .env(STRICT_CHILD, "1")
        .env(format!("{PREFIX}_LOG_OTLP"), "info")
        .env("OTEL_EXPORTER_OTLP_ENDPOINT", "not a valid endpoint")
        .status()
        .expect("the child process starts");
    assert!(status.success(), "the child process failed");
}

/// Emit a span and an event, and flush them by finalizing.
fn export() {
    let guard = Initializer::new(PREFIX)
        .try_init()
        .expect("no global subscriber is set yet");
    tracing::info_span!("exported span").in_scope(|| {
        tracing::info!("exported event");
    });
    guard.finalize();
}

/// Answer HTTP requests on `stream` with an empty success response, reporting the path
/// of each request to `paths` before answering.
fn serve(stream: TcpStream, paths: &mpsc::Sender<String>) {
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    loop {
        let mut request_line = String::new();
        if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
            return;
        }
        let path = request_line
            .split_whitespace()
            .nth(1)
            .unwrap_or_default()
            .to_owned();
        let mut length = 0;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).unwrap_or(0) == 0 {
                return;
            }
            if header == "\r\n" {
                break;
            }
            if let Some((name, value)) = header.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        let _ = paths.send(path);
        let response =
            b"HTTP/1.1 200 OK\r\ncontent-type: application/x-protobuf\r\ncontent-length: 0\r\n\r\n";
        if writer.write_all(response).is_err() {
            return;
        }
    }
}
