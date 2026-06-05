#!/usr/bin/env bash
# Build and install rainmachine CLI to ~/.cargo/bin, then smoke-test against the device.
set -euo pipefail
cd "$(dirname "$0")"

cargo fmt --check
cargo clippy --release -- -D warnings
cargo install --path . --locked

# Read-only smoke test against the live device
rainmachine zones >/dev/null
echo "deployed: $(command -v rainmachine)"
