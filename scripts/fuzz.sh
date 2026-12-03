#!/usr/bin/env bash
# Run every fuzz target of every crate for a short time.
set -euo pipefail

repository_root=$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repository_root"

seconds="${FUZZ_SECONDS:-30}"

for fuzz_manifest in crates/*/fuzz/Cargo.toml; do
    fuzz_dir=$(dirname "$fuzz_manifest")
    # Assign the list first, as a failing command in a `for` list does not fail the script.
    targets=$(cargo fuzz list --fuzz-dir "$fuzz_dir")
    if [[ -z "$targets" ]]; then
        echo "No fuzz targets in $fuzz_dir" >&2
        exit 1
    fi
    for target in $targets; do
        echo "Fuzzing $fuzz_dir $target for $seconds seconds"
        cargo fuzz run --fuzz-dir "$fuzz_dir" "$target" -- -max_total_time="$seconds"
    done
done
