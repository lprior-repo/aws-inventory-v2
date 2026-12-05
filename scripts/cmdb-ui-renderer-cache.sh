#!/usr/bin/env bash
set -euo pipefail
umask 077

usage() {
    cat >&2 <<'EOF'
usage:
  cmdb-ui-renderer-cache.sh generate PACKAGE_DIR
  cmdb-ui-renderer-cache.sh run PACKAGE_DIR USER_CACHE_DIR -- COMMAND [ARG...]

generate captures and packages the active Mesa shader cache from the CMDB frame
fixture. run installs that snapshot once into USER_CACHE_DIR, then launches the
command using the same writable Mesa cache on subsequent runs.
EOF
    exit 2
}

fail() { printf 'cmdb-ui-renderer-cache: %s\n' "$*" >&2; exit 1; }

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd -- "$script_dir/.." && pwd)
frame_scale="$repo_root/crates/cmdb-ui/tests/operations/frame-scale.sh"

[[ $# -ge 1 ]] || usage
mode=$1
shift

case "$mode" in
    generate)
        [[ $# == 1 ]] || usage
        package_dir=$(realpath -m -- "$1")
        [[ ! -e $package_dir ]] || fail "package path already exists: $package_dir"
        ui_bin=${CMDB_UI_BIN:-${CARGO_TARGET_DIR:-$repo_root/target}/fast/cmdb-ui}
        harness_bin=${INVENTORY_HARNESS_BIN:-${CARGO_TARGET_DIR:-$repo_root/target}/debug/inventory-harness}
        [[ -x $ui_bin ]] || fail "set CMDB_UI_BIN to the cmdb-ui binary"
        [[ -x $harness_bin ]] || fail "set INVENTORY_HARNESS_BIN to inventory-harness"
        [[ -x $frame_scale ]] || fail "missing frame-scale fixture: $frame_scale"

        parent=$(dirname -- "$package_dir")
        mkdir -p -- "$parent"
        scratch=$(mktemp -d "${TMPDIR:-/tmp}/cmdb-ui-cache-generate.XXXXXXXX")
        stage=$(mktemp -d "$parent/.$(basename -- "$package_dir").tmp.XXXXXXXX")
        cleanup() {
            if [[ -d $stage ]]; then chmod -R u+rwX -- "$stage"; fi
            rm -rf -- "$scratch" "$stage"
        }
        trap cleanup EXIT
        trap 'exit 1' HUP INT TERM

        cache_root="$scratch/cache"
        artifacts="$scratch/artifacts"
        mkdir -p -- "$cache_root" "$artifacts"
        export MESA_DISK_CACHE_DATABASE=1
        export MESA_SHADER_CACHE_SHOW_STATS="${MESA_SHADER_CACHE_SHOW_STATS:-true}"
        export CMDB_FRAME_CACHE="$cache_root"
        export CMDB_FRAME_ARTIFACTS="$artifacts"
        export CMDB_FRAME_SECONDS="${CMDB_RENDERER_CACHE_CAPTURE_SECONDS:-12}"
        CMDB_UI_BIN=$(realpath -- "$ui_bin")
        INVENTORY_HARNESS_BIN=$(realpath -- "$harness_bin")
        export CMDB_UI_BIN INVENTORY_HARNESS_BIN

        "$frame_scale"

        source_cache="$cache_root/mesa_shader_cache_db"
        [[ -d $source_cache ]] || fail "Mesa did not create its database cache"
        populated=$(find "$source_cache" -type f -size +20c -print -quit)
        [[ -n $populated ]] || fail "Mesa database cache has no populated entries"
        cp -a -- "$source_cache" "$stage/mesa_shader_cache_db"
        chmod -R a+rX,a-w -- "$stage/mesa_shader_cache_db"
        chmod 0755 -- "$stage"
        mv -nT -- "$stage" "$package_dir"
        [[ ! -e $stage ]] || fail "package path already exists: $package_dir"
        printf 'Generated Mesa database cache package: %s\n' "$package_dir"
        du -sh -- "$package_dir/mesa_shader_cache_db"
        ;;
    run)
        [[ $# -ge 4 ]] || usage
        [[ $3 == -- ]] || usage
        package_dir=$(realpath -- "$1")
        cache_root=$(realpath -m -- "$2")
        shift 3
        source_cache="$package_dir/mesa_shader_cache_db"
        [[ -d $source_cache ]] || fail "missing package cache: $source_cache"

        mkdir -p -- "$cache_root"
        target_cache="$cache_root/mesa_shader_cache_db"
        if [[ ! -e $target_cache && ! -L $target_cache ]]; then
            stage=$(mktemp -d "$cache_root/.mesa_shader_cache_db.seed.XXXXXXXX")
            cleanup() { rm -rf -- "$stage"; }
            trap cleanup EXIT
            trap 'exit 1' HUP INT TERM
            cp -a -- "$source_cache/." "$stage/"
            chmod -R u+rwX -- "$stage"
            # A concurrent launch may publish its complete copy first.
            mv -nT -- "$stage" "$target_cache"
            cleanup
            trap - EXIT HUP INT TERM
        fi
        [[ -d $target_cache && ! -L $target_cache ]] || fail "cache path is not a normal directory: $target_cache"
        [[ -w $target_cache ]] || fail "user cache is not writable: $target_cache"

        export MESA_DISK_CACHE_DATABASE=1
        export MESA_SHADER_CACHE_DIR="$cache_root"
        export CMDB_FRAME_CACHE="$cache_root"
        exec "$@"
        ;;
    *) usage ;;
esac
