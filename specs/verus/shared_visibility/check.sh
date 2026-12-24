#!/usr/bin/env bash
set -euo pipefail

: "${VERUS_BIN:?Point VERUS_BIN at the pinned Verus executable}"
printf '%s  %s\n' e3ae645e2621ca57ad29425dbd440fde8ea6e9616b051daf8d08951849530cb8 "$VERUS_BIN" | sha256sum -c -
printf '%s  %s\n' b98bc7e0cc83d8e4586dd16698966779d66b8a8db39a72d9976b888477d25900 "$(dirname "$VERUS_BIN")/rust_verify" | sha256sum -c -
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT

run_verus() {
  local source=$1
  shift
  local output
  if ! output="$(cd "$work" && timeout --kill-after=5s 180s "$VERUS_BIN" "$@" "$source" 2>&1)"; then
    printf '%s\n' "$output"
    return 1
  fi
  printf '%s\n' "$output"
  grep -Eq 'verification results:: [1-9][0-9]* verified, 0 errors' <<<"$output"
}

run_verus "$here/library.rs" \
  --edition=2024 \
  --crate-type lib \
  --crate-name shared_visibility \
  --cfg inventory_verus \
  --no-cheating \
  --num-threads 8 \
  --export "$work/shared_visibility.vir" \
  --compile \
  -o "$work/libshared_visibility.rlib"

run_verus "$here/consumer.rs" \
  --edition=2024 \
  --crate-type lib \
  --crate-name visibility_consumer \
  --cfg inventory_verus \
  --no-cheating \
  --num-threads 8 \
  --import "shared_visibility=$work/shared_visibility.vir" \
  --extern "shared_visibility=$work/libshared_visibility.rlib" \
  --compile \
  -o "$work/libvisibility_consumer.rlib"

negative_root="$work/negative"
mkdir -p "$negative_root/specs/verus/shared_visibility" "$negative_root/crates/assessment/src/evidence/fact/decision"
cp "$here/library.rs" "$negative_root/specs/verus/shared_visibility/library.rs"
cp "$here/../../../crates/assessment/src/evidence/fact/decision.rs" \
  "$negative_root/crates/assessment/src/evidence/fact/decision.rs"
cp "$here/../../../crates/assessment/src/evidence/fact/identity.rs" \
  "$negative_root/crates/assessment/src/evidence/fact/identity.rs"
cp "$here/../../../crates/assessment/src/evidence/fact/decision/lookup.rs" \
  "$negative_root/crates/assessment/src/evidence/fact/decision/lookup.rs"
perl -0pi -e '
  s/pub closed spec fn ordinary_fresh_model/pub open spec fn ordinary_fresh_model/ == 1 or die "fresh visibility mutation failed\n";
  s/pub closed spec fn ordinary_stale_model/closed spec fn ordinary_stale_model/ == 1 or die "stale visibility mutation failed\n";
  s/pub closed spec fn competing_recovery_model/closed spec fn competing_recovery_model/ == 1 or die "competing visibility mutation failed\n";
  s/pub closed spec fn recovery_supersedes/closed spec fn recovery_supersedes/ == 1 or die "supersedes visibility mutation failed\n";
' "$negative_root/crates/assessment/src/evidence/fact/decision.rs"

run_verus "$negative_root/specs/verus/shared_visibility/library.rs" \
  --edition=2024 \
  --crate-type lib \
  --crate-name shared_visibility \
  --cfg inventory_verus \
  --no-cheating \
  --num-threads 8 \
  --export "$work/negative_visibility.vir" \
  --compile \
  -o "$work/libnegative_visibility.rlib"

if negative_output="$(cd "$work" && timeout --kill-after=5s 180s "$VERUS_BIN" \
  --edition=2024 \
  --crate-type lib \
  --crate-name visibility_consumer \
  --cfg inventory_verus \
  --no-cheating \
  --num-threads 8 \
  --import "shared_visibility=$work/negative_visibility.vir" \
  --extern "shared_visibility=$work/libnegative_visibility.rlib" \
  --compile \
  -o "$work/libnegative_consumer.rlib" \
  "$here/consumer.rs" 2>&1)"; then
  printf '%s\n' "$negative_output"
  echo 'FAIL reverted visibility control unexpectedly compiled' >&2
  exit 1
fi
if ! grep -q 'E0603' <<<"$negative_output"; then
  printf '%s\n' "$negative_output"
  echo 'FAIL reverted visibility control failed without E0603' >&2
  exit 1
fi
grep -m1 'E0603' <<<"$negative_output"
printf '%s\n' 'PASS reverted visibility control: cross-crate consumer rejected private contracts with E0603'

echo 'shared Verus visibility: production library exported and cross-crate consumer verified'
