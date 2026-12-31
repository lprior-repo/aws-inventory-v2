#!/usr/bin/env bash
set -euo pipefail

if (( $# > 1 )); then
  echo "usage: $0 [candidate-commit]" >&2
  exit 2
fi
commit=$(git rev-parse --verify --end-of-options "${1-HEAD}^{commit}")
rustup run 1.100.0 rustfmt --version >&2

git ls-tree -r --full-tree --name-only -z "$commit" |
  (
    checked=0
    failed=0
    while IFS= read -r -d '' path; do
      [[ "$path" == proof*.rs || "$path" == specs/verus/proof*.rs ]] || continue
      checked=$((checked + 1))
      if ! git cat-file blob "$commit:$path" |
          rustup run 1.100.0 rustfmt --edition 2024 --config skip_children=true --emit stdout >/dev/null; then
        printf 'proof shell failed syntax check: %q\n' "$path" >&2
        failed=$((failed + 1))
      fi
    done
    printf 'proof shell syntax: %s checked, %s failed at %s\n' "$checked" "$failed" "$commit"
    (( checked > 0 && failed == 0 ))
  )
