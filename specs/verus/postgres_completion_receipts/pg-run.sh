#!/bin/bash
set -euo pipefail
umask 077
pg_root=${PG18_ROOT:?set PG18_ROOT to verified PostgreSQL 18.7 package extraction}
p="$pg_root/usr/lib/postgresql/18/bin"
export LD_LIBRARY_PATH="$pg_root/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
port=$(python -c 'from socket import socket; s=socket(); s.bind(("127.0.0.1", 0));print(s.getsockname()[1])')
d=$(mktemp -d "$PWD/fixture.XXXX")
fixture=${1:?missing input SQL filename}
output=${2:?missing output receipt filename}
openssl rand -hex 28 > "$d/fixture-password"
"$p/initdb" -D "$d/pg" --no-locale --encoding=UTF8 -U model_owner --auth-local=trust --auth-host=scram-sha-256 --pwfile="$d/fixture-password" >/dev/null
openssl req -new -x509 -nodes -newkey rsa:2048 -days 1 -keyout "$d/pg/server.key" -out "$d/pg/server.crt" -subj /CN=127.0.0.1 -addext subjectAltName=IP:127.0.0.1 2>/dev/null
"$p/pg_ctl" -D "$d/pg" -w -l "$d/server.log" -o "-h 127.0.0.1 -p $port -c unix_socket_directories= -c ssl=on -c fsync=on -c synchronous_commit=on" start
trap '"$p/pg_ctl" -D "$d/pg" -w -m fast stop; if [[ ! -e "$d/pg/postmaster.pid" ]]; then rm -rf -- "$d"; fi' EXIT
psql() { env -i PATH="$p:/usr/bin:/bin" HOME="$d" LD_LIBRARY_PATH="$LD_LIBRARY_PATH" PGHOST=127.0.0.1 PGPORT="$port" PGSSLMODE=verify-full PGSSLROOTCERT="$d/pg/server.crt" PGUSER=model_owner PGDATABASE=postgres PGPASSWORD="$(cat "$d/fixture-password")" timeout 100s "$p/psql" -XAtq -v ON_ERROR_STOP=1 "$@"; }
server="$(psql -c "SELECT current_setting('server_version_num'),current_setting('fsync'),current_setting('synchronous_commit'),ssl FROM pg_stat_ssl WHERE pid=pg_backend_pid();")"
test "$server" = '180007|on|on|t'
printf '%s\n' "$server"
psql -f "$fixture" > "$output"
wc -l "$output"
sha256sum "$output"
