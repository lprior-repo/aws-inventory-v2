#!/usr/bin/env bash
# Checks the viewer's three proven decisions with Verus, then checks that each proof
# rejects a seeded fault, so a contract that proves nothing cannot pass.
#
#   VERUS_BIN=/path/to/verus specs/verus/viewer_decisions.sh
#
# Verus must find its Rust toolchain (RUSTUP_TOOLCHAIN) and Z3 (VERUS_Z3_PATH) as usual.
set -euo pipefail
: "${VERUS_BIN:?Point VERUS_BIN at the verus binary}"
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT

prove() { # topic expected-count
    local out
    out="$(cd "$work" && timeout --kill-after=5s 180s "$VERUS_BIN" "$here/$1/decision.rs" 2>&1)" || {
        printf '%s\n' "$out"; echo "FAIL $1: proof did not verify"; exit 1; }
    grep -q "verification results:: $2 verified, 0 errors" <<<"$out" || {
        printf '%s\n' "$out"; echo "FAIL $1: expected $2 verified"; exit 1; }
    echo "PASS $1: $2 verified, 0 errors"
}

reject() { # topic fault old new
    local source mutant out
    source="$here/$1/decision.rs"
    mutant="$work/$1-$2.rs"
    OLD="$3" NEW="$4" perl -0pe 's/\Q$ENV{OLD}\E/$ENV{NEW}/ or die "fault text not found\n"' "$source" > "$mutant"
    if out="$(cd "$work" && timeout --kill-after=5s 180s "$VERUS_BIN" "$mutant" 2>&1)"; then
        printf '%s\n' "$out"; echo "FAIL $1: fault '$2' was accepted"; exit 1
    fi
    grep -q -E "postcondition not satisfied|invariant not satisfied|assertion failed|possible arithmetic" <<<"$out" || {
        printf '%s\n' "$out"; echo "FAIL $1: fault '$2' failed for another reason"; exit 1; }
    echo "PASS $1: rejects $2"
}

prove explore_held_budget 7
reject explore_held_budget grant-all-when-short \
    $'            incoming\n        } else {\n            room\n        }' \
    $'            incoming\n        } else {\n            incoming\n        }'
reject explore_held_budget grant-at-cap \
    $'    if held >= cap {\n        0\n    } else {\n        let room' \
    $'    if held >= cap {\n        incoming\n    } else {\n        let room'
reject explore_held_budget refuse-with-room \
    'if incoming < room {' 'if incoming < room / 2 {'

prove explore_back_history 5
reject explore_back_history select-undrawn \
    'if drawn[index] {' 'if !drawn[index] {'
reject explore_back_history keep-target-in-history \
    'Some(i) => (Some(i), i),' 'Some(i) => (Some(i), drawn.len()),'
reject explore_back_history stop-early \
    'while index > 0' 'while index > 1'

prove estate_chip_window 8
reject estate_chip_window full-last-page \
    'let len = if rest < CHIP_SLOTS { rest } else { CHIP_SLOTS };' 'let len = CHIP_SLOTS;'
reject estate_chip_window no-clamp \
    'let shown = if page < last { page } else { last };' 'let shown = page;'
reject estate_chip_window off-by-one-pages \
    '(total - 1) / CHIP_SLOTS + 1' 'total / CHIP_SLOTS + 1'

echo "viewer decisions: 3 proofs verified, 9 seeded faults rejected"
