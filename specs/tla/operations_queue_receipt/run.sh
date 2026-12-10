#!/usr/bin/env bash
set -euo pipefail
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo="$(git -C "$here" rev-parse --show-toplevel 2>/dev/null || true)"
repo="${1:-$repo}"
: "${repo:?Pass an Inventory Git checkout}"
historical=4dab443bcd953d2a62a06a56b15ee74096411831
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
if ! GIT_NO_LAZY_FETCH=1 GIT_NO_REPLACE_OBJECTS=1 git -C "$repo" cat-file blob \
    "$historical:crates/cmdb-ui/src/operations.rs" >"$work/source.rs"; then
    printf 'Historical source unavailable at %s. Fetch that commit explicitly or use a checkout with its history; this runner does not fetch.\n' "$historical" >&2
    exit 1
fi
printf '%s  %s\n' f5db953edab85dd57be823ee0bcfe2619dfbce475b09c4bf2f54213fa4dd0fec "$work/source.rs" | sha256sum -c -
: "${TLA2TOOLS_JAR:?Point to tla2tools.jar}"
TLA2TOOLS_JAR="$(realpath "$TLA2TOOLS_JAR")"
: "${VERUS_BIN:?Point to the pinned Verus executable}"
: "${VERUS_RUSTUP_HOME:?Set isolated Rust 1.100.1 home}"
VERUS_BIN="$(realpath "$VERUS_BIN")"
printf '%s  %s\n' 28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b "$TLA2TOOLS_JAR" | sha256sum -c -
printf '%s  %s\n' e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8 "$VERUS_BIN" | sha256sum -c -
printf '%s  %s\n' b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900 "$(dirname "$VERUS_BIN")/rust_verify" | sha256sum -c -
rustc --version | grep -F 'rustc 1.100.0 '

cp "$here"/OperationsReceipt.tla "$here"/*.cfg "$here"/receipt_verus.rs "$work"
cd "$work"
check() {
    local expected="$1" pattern="$2" code=0
    shift 2
    timeout 45 "$@" > check.log 2>&1 || code=$?
    cat check.log
    [[ "$code" == "$expected" ]] && grep -Eq "$pattern" check.log
}
for variant in current guarded partial reach retained; do
    code=12
    case "$variant" in
        guarded) code=0; pattern='No error has been found';;
        reach) pattern='Invariant NoOldAfterError is violated';;
        retained) pattern='Invariant NoCurrentAvailableAfterRoundTrip is violated';;
        *) pattern='Invariant ActionMatchesCurrent is violated';;
    esac
    check "$code" "$pattern" java -Xmx192m -cp "$TLA2TOOLS_JAR" tlc2.TLC -workers 1 -config "$variant.cfg" OperationsReceipt
done
rustc --edition=2024 -Dwarnings "$here"/extract.rs -o extract
./extract "$work/source.rs"
for variant in baseline candidate; do
    rustc --edition=2024 --test "$variant.rs" -o "$variant"
done
check 101 '1 passed; 2 failed' ./baseline
check 0 '3 passed; 0 failed' ./candidate
check 0 '1 verified, 0 errors' env RUSTUP_HOME="$VERUS_RUSTUP_HOME" RUSTUP_TOOLCHAIN=1.100.1 "$VERUS_BIN" receipt_verus.rs
sed 's/report_present \&\& receipt_filter == selected_filter \&\& receipt_search == selected_search$/report_present \&\& receipt_filter == selected_filter/' receipt_verus.rs > receipt_verus_nosearch.rs
check 1 'postcondition not satisfied' env RUSTUP_HOME="$VERUS_RUSTUP_HOME" RUSTUP_TOOLCHAIN=1.100.1 "$VERUS_BIN" receipt_verus_nosearch.rs
