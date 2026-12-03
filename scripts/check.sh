#!/usr/bin/env bash
set -euo pipefail

repository_root=$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repository_root"

shellcheck scripts/*.sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo clippy --all-targets --no-default-features -- -D warnings
# Build the documentation the way docs.rs does.
RUSTDOCFLAGS="--cfg docsrs -D warnings" cargo doc --no-deps --all-features
cargo deny check
taplo fmt --check
