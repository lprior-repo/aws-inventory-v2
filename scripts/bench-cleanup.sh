#!/usr/bin/env bash
set -euo pipefail
umask 077
export LC_ALL=C

apply=false
if [[ ${1:-} == --apply ]]; then
    apply=true
    shift
fi
if [[ $# != 1 || $EUID == 0 || ! -d $1 || -L $1 ]]; then
    printf 'Usage: %s [--apply] <sweep-benchmark-root>\n' "$0" >&2
    exit 2
fi
root=$(realpath -e -- "$1")
[[ $root != / && -O $root && ! -L $root/socket && -d $root/socket ]] || exit 2
exec 9<"$root/socket"
flock -n -x 9 || { printf 'Busy benchmark root: %s\n' "$root" >&2; exit 1; }

eligible() {
    local run=$1 data=$1/pg rows state
    [[ ! -L $run && -O $run && ! -L $data && -d $data && -O $data ]] || return 1
    [[ ! -e $data/postmaster.pid && ! -L $data/postmaster.pid ]] || return 1
    [[ -f $run/init.log && -f $run/postgres.log && -f $run/summary.txt && -f $data/PG_VERSION ]] || return 1
    grep -Fxq "listen_addresses = ''" "$data/postgresql.conf" || return 1
    grep -Fxq "unix_socket_directories = '$root/socket'" "$data/postgresql.conf" || return 1
    grep -Fq "\"-D\" \"$data\" \"-c\" \"default_transaction_read_only=on\"" "$data/postmaster.opts" || return 1
    rows=$(grep -E '^rows_final=[0-9]+ rows_after_restart=[0-9]+$' "$run/summary.txt") || return 1
    [[ $rows =~ ^rows_final=([0-9]+)\ rows_after_restart=([0-9]+)$ ]] || return 1
    [[ ${BASH_REMATCH[1]} == "${BASH_REMATCH[2]}" ]] || return 1
    state=$(pg_controldata "$data" | awk -F ':[[:space:]]+' '$1 == "Database cluster state" {print $2}') || return 1
    [[ $state == 'shut down' ]]
}

for data in "$root"/*/pg; do
    [[ -e $data || -L $data ]] || continue
    run=${data%/pg}
    if ! eligible "$run"; then
        printf 'KEEP %s\n' "$data"
    elif $apply; then
        [[ ! -L $run && ! -L $data && ! -e $data/postmaster.pid && ! -L $data/postmaster.pid ]] || exit 1
        rm -r --one-file-system --preserve-root=all -- "$data"
        printf 'REMOVED %s\n' "$data"
    else
        printf 'ELIGIBLE %s\n' "$data"
    fi
done
