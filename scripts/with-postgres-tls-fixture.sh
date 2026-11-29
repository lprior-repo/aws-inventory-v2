#!/usr/bin/env bash
# Disposable local integration fixture, never a production database launcher.
# INVENTORY_TEST_PG_STAT_STATEMENTS=1 enables an already installed extension.
set -euo pipefail

if [[ $# -eq 0 ]]; then
  printf 'Usage: scripts/with-postgres-tls-fixture.sh COMMAND [ARG ...]\n' >&2
  exit 2
fi
if [[ "$(id -u)" == 0 ]]; then
  printf 'PostgreSQL initdb requires an unprivileged operating-system user.\n' >&2
  exit 2
fi
for fixture_tool in initdb pg_ctl postgres psql createdb openssl python3; do
  if ! command -v "$fixture_tool" >/dev/null 2>&1; then
    printf 'Required fixture executable is unavailable: %s\n' "$fixture_tool" >&2
    exit 2
  fi
done
fixture_port="${INVENTORY_TEST_PG_PORT:-55432}"
if [[ ! "$fixture_port" =~ ^[0-9]{4,5}$ ]] || (( 10#$fixture_port < 1024 || 10#$fixture_port > 65535 )); then
  printf 'INVENTORY_TEST_PG_PORT must be an integer from 1024 through 65535.\n' >&2
  exit 2
fi
fixture_statements="${INVENTORY_TEST_PG_STAT_STATEMENTS:-0}"
if [[ "$fixture_statements" != 0 && "$fixture_statements" != 1 ]]; then
  printf 'INVENTORY_TEST_PG_STAT_STATEMENTS must be 0 or 1.\n' >&2
  exit 2
fi
fixture_major="$(postgres --version | sed -E 's/.* ([0-9]+).*/\1/')"
if [[ ! "$fixture_major" =~ ^[0-9]+$ ]] || (( fixture_major < 18 )); then
  printf 'The native inventory reader requires PostgreSQL 18 or newer.\n' >&2
  exit 2
fi

umask 077
fixture_root="$(mktemp -d /tmp/inventory-pg-tls.XXXXXXXX)"
fixture_data="$fixture_root/data"
fixture_tls="$fixture_root/tls"
fixture_started=0
mkdir -p "$fixture_tls"
cleanup() {
  local fixture_result=$?
  trap - EXIT INT TERM
  if [[ "$fixture_started" == 1 ]]; then
    pg_ctl -D "$fixture_data" -m fast -w -t 20 stop >> "$fixture_root/stop.log" 2>&1 || fixture_result=1
  fi
  if [[ "$fixture_result" == 0 ]]; then
    rm -rf -- "$fixture_root"
  else
    printf 'Fixture diagnostics retained at %s\n' "$fixture_root" >&2
  fi
  exit "$fixture_result"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

initdb -D "$fixture_data" --username=inventory --auth-local=reject --auth-host=reject \
  --encoding=UTF8 --locale=C --no-instructions > "$fixture_root/initdb.log" 2>&1
openssl req -x509 -newkey rsa:2048 -sha256 -nodes -days 2 \
  -keyout "$fixture_tls/ca.key" -out "$fixture_tls/ca.pem" \
  -subj '/CN=Inventory disposable test CA' > "$fixture_root/certificates.log" 2>&1
openssl req -newkey rsa:2048 -sha256 -nodes \
  -keyout "$fixture_tls/server.key" -out "$fixture_tls/server.csr" \
  -subj '/CN=localhost' >> "$fixture_root/certificates.log" 2>&1
cat > "$fixture_tls/server.ext" <<'EXT'
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
subjectAltName=DNS:localhost,IP:127.0.0.1
EXT
openssl x509 -req -in "$fixture_tls/server.csr" -CA "$fixture_tls/ca.pem" \
  -CAkey "$fixture_tls/ca.key" -CAcreateserial -out "$fixture_tls/server.crt" \
  -days 2 -sha256 -extfile "$fixture_tls/server.ext" >> "$fixture_root/certificates.log" 2>&1
cat > "$fixture_data/pg_hba.conf" <<'HBA'
hostssl all inventory 127.0.0.1/32 trust
hostnossl all all 127.0.0.1/32 reject
HBA
cat > "$fixture_data/postgresql.auto.conf" <<CONFIG
listen_addresses = '127.0.0.1'
port = $fixture_port
unix_socket_directories = ''
max_connections = 60
shared_buffers = '128MB'
fsync = on
full_page_writes = on
synchronous_commit = on
ssl = on
ssl_cert_file = '$fixture_tls/server.crt'
ssl_key_file = '$fixture_tls/server.key'
ssl_ca_file = '$fixture_tls/ca.pem'
CONFIG
if [[ "$fixture_statements" == 1 ]]; then
  cat >> "$fixture_data/postgresql.auto.conf" <<'STATEMENTS'
shared_preload_libraries = 'pg_stat_statements'
compute_query_id = on
STATEMENTS
fi
fixture_started=1
pg_ctl -D "$fixture_data" -l "$fixture_root/postgresql.log" -w -t 20 start
export PGHOST=127.0.0.1 PGPORT="$fixture_port" PGUSER=inventory PGDATABASE=postgres
export PGSSLMODE=verify-full PGSSLROOTCERT="$fixture_tls/ca.pem"
createdb inventory_test
export PGDATABASE=inventory_test
if [[ "$fixture_statements" == 1 ]]; then
  psql -X -v ON_ERROR_STOP=1 -c 'CREATE EXTENSION pg_stat_statements'
fi
INVENTORY_POSTGRES_URL="$(python3 - "$fixture_port" "$fixture_tls/ca.pem" <<'PY'
import sys
from urllib.parse import urlencode
print(f"postgres://inventory@127.0.0.1:{sys.argv[1]}/inventory_test?" +
      urlencode({"sslmode": "verify-full", "sslrootcert": sys.argv[2]}))
PY
)"
export INVENTORY_POSTGRES_URL
"$@"
