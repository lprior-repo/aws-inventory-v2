#!/usr/bin/env bash
set -euo pipefail

[[ $# -ge 4 && $1 == postgres && $2 == fixture && $3 == -- ]] || exit 2
shift 3
fixture=$(mktemp -d "${RUNNER_TEMP:-/tmp}/cmdb-tls-pg.XXXXXXXX")
trap 'pg_ctl -D "$fixture/data" -m immediate -w stop >/dev/null 2>&1 || true; rm -rf -- "$fixture"' EXIT
port=$(python3 - <<'PY'
import socket
with socket.socket() as listener:
    listener.bind(('127.0.0.1', 0))
    print(listener.getsockname()[1])
PY
)
initdb -D "$fixture/data" --no-locale --encoding=UTF8 --username=inventory_review --auth=trust >/dev/null
openssl req -x509 -newkey rsa:2048 -sha256 -days 1 -nodes -keyout "$fixture/ca.key" -out "$fixture/ca.pem" -subj '/CN=CMDB fixture CA' -addext 'basicConstraints=critical,CA:TRUE' -addext 'keyUsage=critical,keyCertSign,cRLSign' >/dev/null 2>&1
openssl req -newkey rsa:2048 -nodes -keyout "$fixture/server.key" -out "$fixture/server.csr" -subj '/CN=localhost' >/dev/null 2>&1
printf 'basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n' > "$fixture/extensions"
openssl x509 -req -in "$fixture/server.csr" -CA "$fixture/ca.pem" -CAkey "$fixture/ca.key" -CAcreateserial -out "$fixture/server.pem" -days 1 -sha256 -extfile "$fixture/extensions" >/dev/null 2>&1
chmod 600 "$fixture/server.key"
cat >> "$fixture/data/postgresql.conf" <<EOF
listen_addresses = '127.0.0.1'
unix_socket_directories = ''
port = $port
ssl = on
ssl_cert_file = '$fixture/server.pem'
ssl_key_file = '$fixture/server.key'
EOF
pg_ctl -D "$fixture/data" -l "$fixture/postgres.log" -w start >/dev/null
export PGHOST=127.0.0.1 PGPORT="$port" PGUSER=inventory_review PGDATABASE=postgres
export PGSSLMODE=verify-full PGSSLROOTCERT="$fixture/ca.pem"
export INVENTORY_POSTGRES_URL="postgresql://inventory_review@127.0.0.1:$port/postgres?sslmode=verify-full&sslrootcert=$fixture/ca.pem"
psql -X -tAqc 'SELECT version()'
"$@"
