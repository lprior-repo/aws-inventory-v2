#!/usr/bin/env bash
# Exercise the real staging checks with a tiny, deterministic generator fixture.
set -euo pipefail

script=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/regenerate-sdk.sh
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp"/{bin,models,registry,out}
touch "$tmp/catalog"
cat > "$tmp/bin/cargo" <<'GENERATOR'
#!/usr/bin/env bash
set -euo pipefail
while [[ $1 != --out ]]; do shift; done
mkdir -p "$2/crates/sdk-services"
cp "$FIXTURE" "$2/crates/sdk-services/dispatch-manifest.tsv"
GENERATOR
chmod +x "$tmp/bin/cargo"
export PATH="$tmp/bin:$PATH" CARGO_HOME="$tmp" FIXTURE="$tmp/dispatch.tsv"
args=(--catalog "$tmp/catalog" --models "$tmp/models" --registry "$tmp/registry" --destination "$tmp/out")
header=$'service\toperation\tsdk_crate\tsdk_operation\taccepted_aliases'
a=$'alpha\tList\talpha\tlist\tlist'
b=$'beta\tGet\tbeta\tget\tget'

check_result() {
  local flag=$1 expected=$2 hint=$3 status=0
  bash "$script" "${args[@]}" "$flag" >"$tmp/stdout" 2>"$tmp/stderr" || status=$?
  if [[ $status != "$expected" ]] ||
     [[ $(grep -Fc 'moon run aws-inventory:catalog-bootstrap' "$tmp/stderr" || true) != "$hint" ]]; then
    cat "$tmp/stdout" "$tmp/stderr" >&2
    printf 'Unexpected %s result, status %s, expected %s with %s hints\n' "$flag" "$status" "$expected" "$hint" >&2
    exit 1
  fi
}

printf '%s\n' "$header" "$a" "$b" > "$FIXTURE"
check_result --check 1 0 # No destination manifest yet.
bash "$script" "${args[@]}" > /dev/null
check_result --check 0 0
printf '%s\n' "$header" "$b" "${a%list}alias" > "$FIXTURE"
check_result --diff 1 0 # Same operation set, different order and alias.
printf '%s\n' "$header" "$a" > "$FIXTURE"
check_result --check 1 1
grep -Fq 'default catalog, rebuild it from the repository root' "$tmp/stderr"
check_result --diff 1 1
grep -q '^@@' "$tmp/stdout"
printf '%s\n' "$header" "$a" "$b" > "$FIXTURE"
check_result --check 0 0 # Neither diagnostic mode rewrote the destination.
