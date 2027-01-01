#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

: "${VERUS_BIN:=$HOME/.local/share/verus/0.2026.12.06.d8ac11a/verus-x86-linux/verus}"
compiler=toolchains/1.100.1-x86_64-unknown-linux-gnu/bin/rustc
: "${VERUS_RUSTUP_HOME:=$HOME/.rustup}"
if [[ $VERUS_RUSTUP_HOME != /* || ! -x $VERUS_RUSTUP_HOME/$compiler ]]; then
  echo 'Set VERUS_RUSTUP_HOME to an absolute Rust 1.100.1 toolchain home' >&2
  exit 1
fi
export VERUS_BIN VERUS_RUSTUP_HOME
export RUSTUP_HOME=$VERUS_RUSTUP_HOME RUSTUP_TOOLCHAIN=1.100.1
python3 -B -c 'import os, sys; sys.path.insert(0, "specs/verus"); import pinned_inputs; pinned_inputs.verus_env(os.environ["VERUS_BIN"])'
rustc --version | grep '^rustc 1\.100\.1 '
moon run aws-inventory:formal-shared-verus-visibility
for proof in proofaio13.rs specs/verus/proofAiwbalancing01.rs; do
  printf 'Verifying %s\n' "$proof"
  timeout --kill-after=5s 180s "$VERUS_BIN" --edition=2024 --crate-type lib \
    --cfg inventory_verus --no-cheating --num-threads 8 "$proof" 2>&1 |
    awk '{ print } /^verification results:: [1-9][0-9]* verified, 0 errors$/ { ok=1 } END { exit !ok }'
done
