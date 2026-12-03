#!/usr/bin/env bash
# Check every crate that declares a minimum Rust version with that version.
set -euo pipefail

repository_root=$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repository_root"

for manifest in crates/*/Cargo.toml; do
    version=$(sed -n 's/^rust-version = "\(.*\)"$/\1/p' "$manifest")
    if [[ -z "$version" ]]; then
        continue
    fi
    crate=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$manifest" | head -n 1)
    echo "Checking $crate with Rust $version"
    rustup toolchain install "$version" --profile minimal --no-self-update
    cargo "+$version" check -p "$crate" --all-features
    cargo "+$version" check -p "$crate" --no-default-features
done
