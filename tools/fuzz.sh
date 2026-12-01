#!/usr/bin/env bash
# The property tests with many more cases (default 50000 each): parsers and matchers get random and half-broken input until something panics.
# This is the fuzz run that needs no nightly compiler; a failing case is shrunk and written to proptest-regressions/ (commit that file).
#   tools/fuzz.sh [cases]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PROPTEST_CASES="${1:-50000}"
cargo test --release --locked --manifest-path "$ROOT/shell/Cargo.toml" property
cargo test --release --locked --manifest-path "$ROOT/shell/px/Cargo.toml" property
