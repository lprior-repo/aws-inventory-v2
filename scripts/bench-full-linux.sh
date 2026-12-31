#!/usr/bin/env bash
set -euo pipefail
umask 077

usage() {
    cat >&2 <<'EOF'
Usage:
  scripts/bench-full-linux.sh <collector-binary> <empty-work-dir> [--runs N] [--database-only]
  scripts/bench-full-linux.sh --smoke

Set BENCH_CPUS to an optional comma-separated list of eight CPU IDs. Defaults
to the first eight available physical cores. CMDB_BENCH_BINARY,
INVENTORY_HARNESS_BINARY, and INVENTORY_EMULATOR_BINARY can override defaults.
EOF
}

fail() {
    printf 'bench-full-linux: %s\n' "$1" >&2
    exit 2
}

owned_work=
work_tmp=
cleanup() {
    if [[ -n "$owned_work" ]]; then
        rm -f -- "$owned_work/credentials" "$owned_work/config"
        find "$owned_work/emulator" -type f -name emulator_credentials -delete 2>/dev/null || true
    fi
    if [[ -n "${work_tmp:-}" ]]; then
        rm -rf -- "$work_tmp"
    fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"

smoke=false
if [[ "${1:-}" == "--smoke" ]]; then
    [[ "$#" == 1 ]] || { usage; exit 2; }
    smoke=true
    collector=
    work=
    runs=1
    database_only=false
else
    if [[ "$#" -lt 2 ]]; then
        usage
        exit 2
    fi
    collector="$(realpath -- "$1")"
    work_input=$2
    shift 2
    runs=3
    database_only=false
    while (($#)); do
        case "$1" in
            --runs)
                [[ "$#" -ge 2 && "$2" =~ ^[1-9][0-9]*$ ]] || fail "--runs needs a positive integer"
                runs=$2
                shift 2
                ;;
            --database-only)
                [[ "$database_only" == false ]] || fail "--database-only was repeated"
                database_only=true
                shift
                ;;
            *) usage; exit 2 ;;
        esac
    done
    ((runs <= 100)) || fail "--runs must be in 1..=100"
    [[ -f "$collector" && -x "$collector" ]] || fail "collector must be an executable file"
    [[ ! -L ${work_input%/} ]] || fail "work directory must not be a symlink"
    mkdir -p -- "$work_input"
    [[ ! -L ${work_input%/} && -O $work_input ]] || fail "work directory must be owned by this user"
    work="$(realpath -- "$work_input")"
    [[ "$work" != / && "$work" != "$repo_root" ]] || fail "work path must be a dedicated empty directory"
    [[ -z "$(find "$work" -mindepth 1 -maxdepth 1 -print -quit)" ]] || fail "work directory must be empty"
    chmod 700 "$work"
    owned_work=$work
fi

[[ "$(uname -s)" == Linux ]] || fail "Linux is required"
[[ "$EUID" != 0 ]] || fail "run as an unprivileged user; PostgreSQL fixture cannot run as root"

for command in python3 taskset systemd-run; do
    command -v "$command" >/dev/null || fail "required executable is missing: $command"
done

if [[ "$smoke" == true ]]; then
    harness="${INVENTORY_HARNESS_BINARY:-$repo_root/target/release/inventory-harness}"
    work_tmp="$(mktemp -d "$repo_root/.bench-full-smoke.XXXXXXXX")"
else
    harness="${INVENTORY_HARNESS_BINARY:-$repo_root/target/release/inventory-harness}"
    bench="${CMDB_BENCH_BINARY:-$repo_root/target/release/cmdb-bench}"
    emulator="${INVENTORY_EMULATOR_BINARY:-$HOME/.local/share/aws-inventory-runtimes/emulator/unpacked/opt/aws-emulator/bin/aws-emulator}"
    [[ -x "$collector" ]] || fail "collector must be executable"
    [[ -x "$bench" ]] || fail "release cmdb-bench binary not found: $bench"
    [[ -x "$emulator" ]] || fail "local emulator binary not found: $emulator"
    work_tmp="$(mktemp -d "$(dirname -- "$work")/.bench-full-tmp.XXXXXXXX")"
    [[ "$(stat -c %d -- "$work_tmp")" == "$(stat -c %d -- "$work")" ]] || fail "temporary PostgreSQL directory must be on the work directory's filesystem"
fi
[[ -x "$harness" ]] || fail "inventory-harness binary not found: $harness"
command -v initdb >/dev/null || fail "initdb is missing"
command -v pg_ctl >/dev/null || fail "pg_ctl is missing"

redis_server="${INVENTORY_REDIS_SERVER:-$HOME/.local/share/aws-inventory-runtimes/graph/redis-8.10.3/src/redis-server}"
falkor_module="${INVENTORY_FALKOR_MODULE:-$HOME/.local/share/aws-inventory-runtimes/graph/falkordb.so}"
[[ -x "$redis_server" ]] || fail "local Redis server not found: $redis_server"
[[ -f "$falkor_module" ]] || fail "local FalkorDB module not found: $falkor_module"

resource_selection="$(python3 - "${BENCH_CPUS:-}" <<'PY'
import os
from pathlib import Path
import re
import sys

REQUIRED_MEMORY = 64 * 1024 ** 3

def fail(message):
    raise SystemExit(f"resource validation failed: {message}")

cgroups = Path("/proc/self/cgroup").read_text().splitlines()
unified = next((line.split("::", 1)[1] for line in cgroups if line.startswith("0::")), None)
if unified is None:
    fail("cgroup v2 is required for a 64 GiB memory cap")
current = Path("/sys/fs/cgroup") / unified.lstrip("/")
limit = None
for directory in (current, *current.parents):
    if not directory.is_relative_to("/sys/fs/cgroup"):
        continue
    path = directory / "memory.max"
    if path.is_file():
        value = path.read_text().strip()
        if value != "max":
            numeric = int(value)
            limit = numeric if limit is None else min(limit, numeric)
if limit is not None and limit < REQUIRED_MEMORY:
    fail(f"current cgroup memory ceiling is {limit / (1024 ** 3):.2f} GiB, below 64 GiB")
print(
    "inherited memory ceiling: " + ("unlimited" if limit is None else f"{limit / REQUIRED_MEMORY:.2f} x 64 GiB"),
    file=sys.stderr,
)

allowed = os.sched_getaffinity(0)
topology = {}
for cpu in sorted(allowed):
    base = Path(f"/sys/devices/system/cpu/cpu{cpu}/topology")
    try:
        package = (base / "physical_package_id").read_text().strip()
        core = (base / "core_id").read_text().strip()
    except OSError:
        continue
    topology[cpu] = (package, core)

requested = sys.argv[1].strip()
if requested:
    if not re.fullmatch(r"[0-9]+(?:,[0-9]+){7}", requested):
        fail("BENCH_CPUS must be eight comma-separated CPU IDs")
    cpus = [int(value) for value in requested.split(",")]
    if len(set(cpus)) != 8:
        fail("BENCH_CPUS repeats a CPU ID")
    if any(cpu not in allowed or cpu not in topology for cpu in cpus):
        fail("BENCH_CPUS includes an offline or unavailable CPU")
else:
    by_socket = {}
    for cpu, physical in topology.items():
        by_socket.setdefault(physical[0], {}).setdefault(physical[1], cpu)
    sockets = sorted(by_socket, key=lambda socket: int(socket))
    one_socket = next((socket for socket in sockets if len(by_socket[socket]) >= 8), None)
    if one_socket is not None:
        cpus = [by_socket[one_socket][core] for core in sorted(by_socket[one_socket], key=lambda core: int(core))[:8]]
    else:
        physical = {}
        for cpu, pair in topology.items():
            physical.setdefault(pair, cpu)
        cpus = [physical[pair] for pair in sorted(physical, key=lambda pair: (int(pair[0]), int(pair[1])))[:8]]
    if len(cpus) != 8:
        fail("fewer than eight available physical cores")

physical_cores = [topology[cpu] for cpu in cpus]
if len(set(physical_cores)) != 8:
    fail("CPU choice contains sibling threads from the same physical core")
print(",".join(str(cpu) for cpu in cpus))
PY
)" || exit 2

scope_command=(
    /usr/bin/taskset -c "$resource_selection"
    /usr/bin/systemd-run --user --scope --quiet
    --property="AllowedCPUs=$resource_selection"
    --property=MemoryMax=64G
    --property=MemorySwapMax=0
)

common_env=(
    PATH="$PATH"
    HOME="$HOME"
    LANG="${LANG:-C.UTF-8}"
    TMPDIR="$work_tmp"
    INVENTORY_REDIS_SERVER="$redis_server"
    INVENTORY_FALKOR_MODULE="$falkor_module"
)

if [[ "$smoke" == true ]]; then
    printf 'Smoke check: eight physical CPUs [%s], MemoryMax=64G, temporary loopback PostgreSQL fixture.\n' "$resource_selection"
    "${scope_command[@]}" -- /usr/bin/env -i "${common_env[@]}" \
        "$harness" postgres fixture -- /usr/bin/true
    printf 'Smoke check passed; PostgreSQL fixture stopped cleanly.\n'
    exit 0
fi

bench_args=(
    sweep
    --collector "$collector"
    --profile full
    --runs "$runs"
    --server native
    --volume native-disk
    --build release
    --require-under-ms 12000
    --work "$work"
)
if [[ "$database_only" == true ]]; then
    bench_args+=(--database-only)
fi

printf 'Strict full sweep: CPUs=[%s] (eight physical cores), MemoryMax=64G, PostgreSQL bound to loopback.\n' "$resource_selection"
printf 'Artifacts: %s\n' "$work"
"${scope_command[@]}" -- /usr/bin/env -i "${common_env[@]}" \
    "INVENTORY_EMULATOR_BINARY=$emulator" \
    "$harness" postgres fixture -- "$bench" "${bench_args[@]}"
