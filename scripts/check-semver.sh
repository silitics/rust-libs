#!/usr/bin/env bash
# Check every published crate for changes that its version does not allow, compared
# with its latest release on crates.io.
set -euo pipefail

repository_root=$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repository_root"

for manifest in crates/*/Cargo.toml; do
    crate=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$manifest" | head -n 1)
    status=$(curl --silent --output /dev/null --write-out '%{http_code}' \
        --user-agent "silitics-rust-libs-ci" "https://crates.io/api/v1/crates/$crate")
    if [[ "$status" == "404" ]]; then
        echo "Skipping $crate, which has no release yet"
        continue
    fi
    cargo semver-checks --package "$crate" --all-features
done
