//! Log to stderr and export via OTLP, configured from command line arguments.

use std::time::Duration;

use clap::Parser;
use tracing::Level;

use si_observability::clap4::LoggingArgs;

#[derive(Debug, Parser)]
struct AppArgs {
    #[clap(flatten)]
    logging: LoggingArgs,
}

#[tracing::instrument(level = Level::INFO)]
fn do_stuff(iterations: u64) {
    tracing::info!(iterations, "Doing stuff for {iterations} iterations.");
    for iteration in 0..iterations {
        tracing::debug!(iteration, "Actually getting something done!");
        std::thread::sleep(Duration::from_millis(50));
        do_stuff_inner();
    }
}

#[tracing::instrument(level = Level::DEBUG)]
fn do_stuff_inner() {
    tracing::debug!("Doing some internal stuff!");
    std::thread::sleep(Duration::from_millis(50));
    tracing::error!("Oops! Something went wrong.");
}

fn main() {
    let args = AppArgs::parse();

    let _guard = si_observability::Initializer::new("APP")
        .logging_args(&args.logging)
        .init();

    tracing::info!("Hello, World!");

    do_stuff(5);
}
