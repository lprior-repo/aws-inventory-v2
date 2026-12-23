#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/../../.." && pwd)"
source="$root/specs/verus/assessment_aio25.rs"
: "${VERUS_BIN:?Point at the installed pinned Verus executable}"
: "${VERUS_RUSTUP_HOME:?Point at the isolated pinned Rust toolchain home}"
tool=$(realpath -e "$VERUS_BIN")
rustup_home=$(realpath -e "$VERUS_RUSTUP_HOME")
output=$(mktemp)
log=$(mktemp)
trap 'rm -f "$output" "$log"' EXIT
if ! RUSTUP_HOME="$rustup_home" RUSTUP_TOOLCHAIN=1.100.1 timeout --kill-after=5s 90s "$tool" --edition=2024 --cfg inventory_verus --compile -o "$output" "$source" >"$log" 2>&1; then
    cat "$log" >&2
    exit 1
fi
cat "$log"
if ! grep -Eq 'verification results:: [1-9][0-9]* verified, 0 errors' "$log"; then
    echo "Verus reported no verified results" >&2
    exit 1
fi
RUSTUP_HOME="$rustup_home" RUSTUP_TOOLCHAIN=1.100.1 timeout --kill-after=5s 15s "$output"
