#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage: scripts/regenerate-sdk.sh [OPTIONS]

Regenerate tracked official-SDK dispatch sources from the pinned catalog,
models, published SDK list, and Cargo registry source cache.

Options:
  --catalog FILE       Catalog path (default: catalog/aws-api.catalog)
  --models DIR         Smithy JSON model directory (default: .local/aws-models/models)
  --registry DIR       Cargo registry source index directory; auto-detected if unique
  --destination DIR    Workspace receiving generated crates (default: repository root)
  --release            Use the optimized generator build
  --offline            Run Cargo without network access
  --check              Stage and validate; fail if generated output differs; write nothing
  --diff               Show staged-vs-current unified diffs; write nothing

CARGO_HOME may be set in the environment. The code generator's pinned
published.tsv is the sole SDK package/version authority.
USAGE
}

fail() {
  printf 'regenerate-sdk: %s\n' "$*" >&2
  exit 1
}

repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
catalog=catalog/aws-api.catalog
models=.local/aws-models/models
registry=
destination=$repo_root
offline=false
release=false
check=false
show_diff=false

while (($# > 0)); do
  case "$1" in
    --catalog|--models|--registry|--destination)
      (($# >= 2)) || fail "$1 requires a path"
      case "$1" in
        --catalog) catalog=$2 ;;
        --models) models=$2 ;;
        --registry) registry=$2 ;;
        --destination) destination=$2 ;;
      esac
      shift 2
      ;;
    -h|--help) usage; exit 0 ;;
    --offline) offline=true; shift ;;
    --release) release=true; shift ;;
    --check) check=true; shift ;;
    --diff) check=true; show_diff=true; shift ;;
    *) fail "unknown option: $1" ;;
  esac
done

absolute_from_root() {
  case "$1" in
    /*) printf '%s\n' "$1" ;;
    *) printf '%s/%s\n' "$repo_root" "$1" ;;
  esac
}
catalog=$(absolute_from_root "$catalog")
models=$(absolute_from_root "$models")
destination=$(absolute_from_root "$destination")
[[ -f "$catalog" && -r "$catalog" ]] || fail "catalog missing or unreadable: $catalog"
[[ -d "$models" && -r "$models" ]] || fail "models directory missing or unreadable: $models"
[[ -d "$destination" && -w "$destination" && ! -L "$destination" ]] || fail "destination must be an existing writable, non-symlink directory: $destination"

cargo_home=${CARGO_HOME:-${HOME:?HOME is unset}/.cargo}
[[ -d "$cargo_home" ]] || fail "Cargo home does not exist: $cargo_home"
if [[ -z "$registry" ]]; then
  registry_src="$cargo_home/registry/src"
  [[ -d "$registry_src" ]] || fail "Cargo registry source cache missing: $registry_src (set --registry explicitly)"
  candidates=()
  for candidate in "$registry_src"/*; do
    [[ -d "$candidate" ]] && candidates+=("$candidate")
  done
  ((${#candidates[@]} == 1)) || fail "expected one Cargo registry source index under $registry_src; found ${#candidates[@]} (use --registry DIR)"
  registry=${candidates[0]}
else
  registry=$(absolute_from_root "$registry")
fi
[[ -d "$registry" && -r "$registry" ]] || fail "registry source directory missing or unreadable: $registry"

stage=$(mktemp -d "${TMPDIR:-/tmp}/inventory-sdk-stage.XXXXXXXX")
cleanup() { rm -rf -- "$stage"; }
trap cleanup EXIT HUP INT TERM
cargo_args=(run --locked --manifest-path "$repo_root/Cargo.toml" -p inventory-sdk-codegen)
$offline && cargo_args+=(--offline)
$release && cargo_args+=(--release)
CARGO_HOME="$cargo_home" cargo "${cargo_args[@]}" -- \
  --catalog "$catalog" --models "$models" --registry "$registry" --out "$stage"

manifest="$destination/.sdk-codegen-managed.tsv"
if [[ -e "$manifest" || -L "$manifest" ]]; then
  [[ -f "$manifest" && ! -L "$manifest" ]] || fail "managed-file manifest is not a regular file: $manifest"
fi
declare -A old_hashes=() new_hashes=()
if [[ -f "$manifest" ]]; then
  IFS= read -r header < "$manifest" || fail "empty managed-file manifest: $manifest"
  [[ "$header" == "# inventory-sdk-codegen-managed-v1" ]] || fail "unrecognized managed-file manifest: $manifest"
  while IFS=$'\t' read -r path digest extra || [[ -n "${path:-}${digest:-}${extra:-}" ]]; do
    [[ -n "${path:-}" && -z "${extra:-}" ]] || fail "malformed managed-file manifest row"
    case "/$path/" in
      */../*|*/./*|*//*) fail "non-canonical path in managed-file manifest: $path" ;;
    esac
    [[ "$path" == crates/sdk-services/* || "$path" == crates/sdk-services-harness/* || \
       "$path" == crates/inventory-sdk-services-group-*/* || \
       "$path" == crates/inventory-sdk-services-harness-group-*/* ]] || fail "manifest path is outside generated SDK outputs: $path"
    [[ "$digest" =~ ^[0-9a-f]{64}$ ]] || fail "invalid digest in managed-file manifest: $path"
    [[ -z "${old_hashes[$path]+present}" ]] || fail "duplicate managed-file manifest path: $path"
    old_hashes["$path"]=$digest
  done < <(tail -n +2 "$manifest")
fi

mapfile -d '' staged_files < <(find "$stage/crates" -type f -print0 | sort -z)
((${#staged_files[@]} > 0)) || fail "generator produced no SDK files"
for staged in "${staged_files[@]}"; do
  path=${staged#"$stage"/}
  [[ "$path" == crates/sdk-services/* || "$path" == crates/sdk-services-harness/* || \
     "$path" == crates/inventory-sdk-services-group-*/* || \
     "$path" == crates/inventory-sdk-services-harness-group-*/* ]] || fail "generator emitted an unmanaged path: $path"
  parent="$destination"
  IFS=/ read -r -a parent_components <<< "${path%/*}"
  for component in "${parent_components[@]}"; do
    parent="$parent/$component"
    if [[ -e "$parent" || -L "$parent" ]]; then
      [[ -d "$parent" && ! -L "$parent" ]] || fail "generated path has a non-directory or symlink parent: $parent"
    fi
  done
  digest=$(sha256sum -- "$staged")
  digest=${digest%% *}
  new_hashes["$path"]=$digest
  target="$destination/$path"
  if [[ -e "$target" || -L "$target" ]]; then
    [[ -f "$target" && ! -L "$target" ]] || fail "generated path collides with non-regular/user output: $target"
    [[ -n "${old_hashes[$path]+present}" ]] || fail "refusing to overwrite untracked/user file: $target"
    current=$(sha256sum -- "$target")
    current=${current%% *}
    [[ "$current" == "${old_hashes[$path]}" ]] || fail "managed output was edited outside generation; refusing to overwrite: $target"
  fi
done

stale_paths=()
for path in "${!old_hashes[@]}"; do
  if [[ -z "${new_hashes[$path]+present}" ]]; then
    target="$destination/$path"
    if [[ -e "$target" || -L "$target" ]]; then
      parent="$destination"
      IFS=/ read -r -a parent_components <<< "${path%/*}"
      for component in "${parent_components[@]}"; do
        parent="$parent/$component"
        [[ ! -L "$parent" ]] || fail "stale generated path has a symlink parent: $parent"
      done
      [[ -f "$target" && ! -L "$target" ]] || fail "stale managed path is not a regular file: $target"
      current=$(sha256sum -- "$target")
      current=${current%% *}
      [[ "$current" == "${old_hashes[$path]}" ]] || fail "stale managed output was edited; refusing to delete: $target"
      stale_paths+=("$path")
    fi
  fi
done

dispatch_pairs() {
  tail -n +2 "$1" | cut -f1,2 | LC_ALL=C sort -u
}

if $check; then
  # Adding or dropping one service can shift every subsequent SDK group.
  dispatch=crates/sdk-services/dispatch-manifest.tsv
  if [[ -f "$stage/$dispatch" && -f "$destination/$dispatch" ]] &&
     staged_pairs=$(dispatch_pairs "$stage/$dispatch") &&
     current_pairs=$(dispatch_pairs "$destination/$dispatch") &&
     [[ "$staged_pairs" != "$current_pairs" ]]; then
    printf '%s\n' 'Staged and destination SDK operation sets differ. If this is unexpected and you use the default catalog, rebuild it from the repository root with moon run aws-inventory:catalog-bootstrap.' >&2
  fi
  changed=false
  for staged in "${staged_files[@]}"; do
    path=${staged#"$stage"/}
    target="$destination/$path"
    if [[ ! -f "$target" ]]; then
      printf 'missing generated file: %s\n' "$path"
      $show_diff && diff -u --label "$path (current)" --label "$path (staged)" /dev/null "$staged" || true
      changed=true
    elif ! cmp -s -- "$staged" "$target"; then
      printf 'changed generated file: %s\n' "$path"
      $show_diff && diff -u --label "$path (current)" --label "$path (staged)" "$target" "$staged" || true
      changed=true
    fi
  done
  for path in "${stale_paths[@]}"; do
    printf 'stale generated file: %s\n' "$path"
    $show_diff && diff -u --label "$path (current)" --label "$path (staged)" "$destination/$path" /dev/null || true
    changed=true
  done
  if [[ ! -f "$manifest" ]]; then
    printf 'missing managed-file manifest: %s\n' "$manifest"
    changed=true
  else
    expected=$(printf '# inventory-sdk-codegen-managed-v1\n%s\n' "$(printf '%s\n' "${!new_hashes[@]}" | sort | while IFS= read -r path; do printf '%s\t%s\n' "$path" "${new_hashes[$path]}"; done)")
    actual=$(cat -- "$manifest")
    [[ "$actual" == "$expected" ]] || {
      printf 'managed-file manifest differs\n'
      $show_diff && diff -u --label '.sdk-codegen-managed.tsv (current)' --label '.sdk-codegen-managed.tsv (staged)' "$manifest" <(printf '%s\n' "$expected") || true
      changed=true
    }
  fi
  $changed && exit 1
  printf 'SDK generated outputs match staged generation.\n'
  exit 0
fi

for staged in "${staged_files[@]}"; do
  path=${staged#"$stage"/}
  target="$destination/$path"
  if [[ -f "$target" ]] && cmp -s -- "$staged" "$target"; then
    continue
  fi
  mkdir -p -- "$(dirname "$target")"
  temporary=$(mktemp "$(dirname "$target")/.sdk-regenerate.XXXXXXXX")
  cp -- "$staged" "$temporary"
  mv -f -- "$temporary" "$target"
done
for path in "${stale_paths[@]}"; do rm -- "$destination/$path"; done
manifest_tmp=$(mktemp "$destination/.sdk-codegen-managed.XXXXXXXX")
{
  printf '# inventory-sdk-codegen-managed-v1\n'
  printf '%s\n' "${!new_hashes[@]}" | sort | while IFS= read -r path; do
    printf '%s\t%s\n' "$path" "${new_hashes[$path]}"
  done
} > "$manifest_tmp"
if [[ -f "$manifest" ]] && cmp -s -- "$manifest_tmp" "$manifest"; then
  rm -- "$manifest_tmp"
else
  mv -f -- "$manifest_tmp" "$manifest"
fi
printf 'Regenerated %d official SDK files under %s.\n' "${#staged_files[@]}" "$destination"
