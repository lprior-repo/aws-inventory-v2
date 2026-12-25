#!/usr/bin/env bash
set -euo pipefail
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
: "${TLA2TOOLS_JAR:?Point to tla2tools.jar (TLC 1.8.0)}"
jar="$(realpath -- "$TLA2TOOLS_JAR")"
printf '%s  %s\n' 28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b "$jar" | sha256sum -c -
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
cp -- "$here"/{OperationsRowBinding.tla,Main.cfg,RebindingNoGuard.cfg,EpochNoGuard.cfg,StaleNoGuard.cfg} "$work"
cd "$work"
check() {
    local config="$1" expected="$2" receipt="$3" status=0
    timeout 45 java -Xmx192m -cp "$jar" tlc2.TLC -workers 1 \
        -metadir "states-$config" -config "$config.cfg" OperationsRowBinding >"$config.log" 2>&1 || status=$?
    cat -- "$config.log"
    if [[ "$status" != "$expected" ]] || ! grep -Fq -- "$receipt" "$config.log"; then
        printf 'Unexpected %s result: exit %s (expected %s).\n' "$config" "$status" "$expected" >&2
        return 1
    fi
}
check Main 0 'No error has been found.'
check RebindingNoGuard 12 'Invariant ScopeUnchanged is violated.'
check EpochNoGuard 12 'Invariant ContextUnchanged is violated.'
check StaleNoGuard 12 'Invariant ReportMatchesDatabase is violated.'