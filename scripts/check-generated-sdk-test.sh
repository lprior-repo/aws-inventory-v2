#!/usr/bin/env bash
# Offline fixture tests. No real Cargo calls.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
cat > "$scratch/cargo" <<'MOCK'
#!/usr/bin/env bash
touch "$MARKER"
if [[ "$*" != "tree --locked --offline -p aws-inventory --features fleet --target ${EXPECT_TARGET:-x86_64-unknown-linux-gnu} -e normal,build --prefix none --format {p}" ]]; then
    exit 99
fi
case "$CASE" in
    clean) printf 'aws-inventory v2.0.0\naws-smithy-types v1.0.0\n' ;;
    generated) printf 'aws-inventory v2.0.0\naws-sdk-sts v1.0.0\naws-sdk-sso v1.0.0\naws-sdk-sts v1.0.0 (*)\n' ;;
    failed) exit 42 ;;
    empty) exit 0 ;;
    whitespace) printf '  \n\t\n' ;;
    missing-root) printf 'aws-smithy-types v1.0.0\n' ;;
    *) exit 99 ;;
esac
MOCK
chmod +x "$scratch/cargo"

run_case() {
    local mode=$1 expected=$2 actual
    shift 2
    actual=0
    rm -f "$scratch/cargo-called"
    CASE="$mode" MARKER="$scratch/cargo-called" EXPECT_TARGET="${EXPECT_TARGET:-x86_64-unknown-linux-gnu}" PATH="$scratch:$PATH" bash "$root/scripts/check-generated-sdk.sh" "$@" > "$scratch/output" 2>&1 || actual=$?
    if [[ "$actual" != "$expected" ]]; then
        cat "$scratch/output" >&2
        printf 'Expected %s for %s, got %s\n' "$expected" "$mode" "$actual" >&2
        return 1
    fi
}

run_case clean 0
grep -Fq 'No generated SDK dependencies' "$scratch/output"
run_case generated 1
[[ $(grep -cx 'aws-sdk-sts' "$scratch/output") == 1 ]]
grep -Fxq 'aws-sdk-sso' "$scratch/output"
run_case failed 2
grep -Fq 'could not be resolved' "$scratch/output"
run_case empty 2
grep -Fq 'Dependency graph was empty' "$scratch/output"
run_case whitespace 2
grep -Fq 'no valid aws-inventory root' "$scratch/output"
run_case missing-root 2
grep -Fq 'no valid aws-inventory root' "$scratch/output"
EXPECT_TARGET=aarch64-apple-darwin run_case clean 0 aarch64-apple-darwin
grep -Fq 'No generated SDK dependencies in fleet release graph (aarch64-apple-darwin)' "$scratch/output"
run_case clean 2 x86_64-unknown-linux-gnu unexpected
grep -Fq 'Usage:' "$scratch/output"
[[ ! -e "$scratch/cargo-called" ]]
printf '8/8 dependency graph gate fixtures passed.\n'
