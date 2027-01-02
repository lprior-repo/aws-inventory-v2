#!/usr/bin/env bash
# Opt-in release migration gate. Run from the repository root.
set -euo pipefail

if (( $# > 1 )); then
    printf 'Usage: bash scripts/check-generated-sdk.sh [target]\n' >&2
    exit 2
fi
target=${1:-x86_64-unknown-linux-gnu}

if ! tree=$(cargo tree --locked --offline -p aws-inventory --features fleet \
    --target "$target" -e normal,build --prefix none --format '{p}'); then
    printf 'Dependency graph could not be resolved for %s.\n' "$target" >&2
    exit 2
fi
if [[ -z "$tree" ]]; then
    printf 'Dependency graph was empty for %s.\n' "$target" >&2
    exit 2
fi
if ! printf '%s\n' "$tree" | awk 'NF && !seen { seen = 1; valid = ($1 == "aws-inventory" && $2 ~ /^v[0-9]/) } END { exit !valid }'; then
    printf 'Dependency graph has no valid aws-inventory root for %s.\n' "$target" >&2
    exit 2
fi
if ! generated=$(printf '%s\n' "$tree" | awk '$1 ~ /^aws-sdk-/ {print $1}' | LC_ALL=C sort -u); then
    printf 'Dependency graph could not be checked for %s.\n' "$target" >&2
    exit 2
fi
if [[ -n "$generated" ]]; then
    printf 'Generated SDK dependencies in fleet release graph (%s):\n%s\n' "$target" "$generated" >&2
    exit 1
fi
printf 'No generated SDK dependencies in fleet release graph (%s).\n' "$target"
