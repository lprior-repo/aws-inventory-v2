#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
root=$PWD
fixture=$(mktemp -d)
trap 'rm -rf -- "$fixture"' EXIT
export GIT_DIR
GIT_DIR=$(git rev-parse --absolute-git-dir)
export GIT_WORK_TREE="$fixture"
inputs=crates/catalog-tool/src/catalog_inputs.txt
mkdir -p "$fixture/crates/catalog-tool/src"
cp -- "$inputs" "$fixture/$inputs"
cd -- "$fixture"

prepare() {
    python3 "$root/scripts/prepare-catalog-inputs.py"
}

expect_failure() {
    if prepare >log 2>&1 || ! grep -Fxq -- "$1" log; then
        cat log >&2
        echo "Expected failure matching $1" >&2
        exit 1
    fi
}

prepare
report=catalog/aws-relations.report
test ! -e "$report"
while IFS= read -r input; do
    cmp -- "$input" "$root/$input"
done < "$inputs"

printf 'new compiler output\n' > generated
cp generated "$report"
prepare
cmp generated "$report"
rm -- "$report"
ln -s ../generated "$report"
expect_failure "Refusing symlink at $report"
rm -- "$report"

# A failed verification must leave both the edit and the missing input alone.
rm -- catalog/aws-operations.toml
printf 'local edit\n' > edit
cp edit catalog/aws-service-regions.report
expect_failure "Local source differs from reviewed input at catalog/aws-service-regions.report"
cmp edit catalog/aws-service-regions.report
test ! -e catalog/aws-operations.toml
