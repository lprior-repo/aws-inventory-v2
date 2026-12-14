#!/usr/bin/env bash
# One diagnostic process per invocation. Keep perf files private: recorded
# userspace stacks may contain process data. Do not use these runs as baselines.
set -euo pipefail
umask 077
if [[ $# -lt 4 || $3 != -- || ( $1 != cpu && $1 != counters ) ]]; then
    echo 'usage: profile_sweep.sh cpu|counters NEW_DIRECTORY -- COMMAND [ARGS...]' >&2
    exit 64
fi
mode=$1
out=$2
shift 3
mkdir -m 700 -- "$out"
if [[ $mode == counters ]]; then
    exec perf stat -o "$out/counters.csv" -x ';' --no-big-num \
        -e cycles:u,instructions:u,branches:u,branch-misses:u,cache-references:u,cache-misses:u,task-clock:u,context-switches,page-faults \
        -- "$@"
fi
scripts=$(dirname "$0")
renderer_manifest="$scripts/perf-flamegraph/Cargo.toml"
renderer_target="$scripts/perf-flamegraph/target"
cargo build --quiet --offline --locked --manifest-path "$renderer_manifest" --target-dir "$renderer_target"
renderer="$renderer_target/debug/perf-flamegraph"
stage=$(mktemp -d "$out/.flamegraph.XXXXXXXX")
cleanup_render_stage() {
    rm -f -- "$stage/cpu.json" "$stage/cpu.html"
    rmdir -- "$stage"
}
trap cleanup_render_stage EXIT
rc=0
perf record --all-user --user-callchains -o "$out/perf.data" \
    -e cycles:u -F 99 --call-graph dwarf,16384 -- "$@" || rc=$?
# Incomplete inventory runs can still have valuable profiles.
# On some PIE binaries libdw reports overlapping mappings and silently emits
# empty stacks. Detect that before interpreting the surviving subset.
if ! perf script --no-inline -i "$out/perf.data" -F comm,ip,sym,dso |
    "$renderer" "$stage" --require-complete; then
    if ! command -v samply >/dev/null || ! command -v addr2line >/dev/null ||
        ! command -v timeout >/dev/null; then
        echo "Incomplete stacks. Install samply, addr2line and timeout to reprocess perf.data." >&2
        exit 1
    fi
    rm -f -- "$stage/cpu.json" "$stage/cpu.html"
    binary=$(command -v -- "$1")
    samply import --save-only -o "$out/import.json.gz" "$out/perf.data"
    converter_manifest="$scripts/samply-stacks/Cargo.toml"
    converter_target="$scripts/samply-stacks/target"
    cargo build --quiet --offline --locked --manifest-path "$converter_manifest" --target-dir "$converter_target"
    "$converter_target/debug/samply-stacks" "$out/import.json.gz" --binary "$binary" |
        "$renderer" "$stage" --require-complete
fi
mv -- "$stage/cpu.json" "$stage/cpu.html" "$out/"
exit "$rc"
