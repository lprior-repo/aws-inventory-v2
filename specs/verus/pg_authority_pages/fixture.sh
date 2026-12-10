#!/bin/bash
set -euo pipefail
umask 077
root=${PG18_ROOT:?set PG18_ROOT to the verified PostgreSQL 18.7 package root}
export LD_LIBRARY_PATH="$root/usr/lib/x86_64-linux-gnu"
p="$root/usr/lib/postgresql/18/bin"
d=$(mktemp -d ${TMPDIR:-/tmp}/pg-authority-cluster.XXXXXX)
port=$(python -c 'from socket import socket; s=socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
openssl rand -hex 32 > "$d/pw"
"$p/initdb" -D "$d/pg" --no-locale --encoding=UTF8 -U model_owner --auth-local=reject --auth-host=scram-sha-256 --pwfile="$d/pw" >/dev/null
openssl req -new -x509 -nodes -newkey rsa:2048 -days 1 -keyout "$d/ca.key" -out "$d/ca.crt" -subj /CN=fixture-ca -addext basicConstraints=critical,CA:TRUE -addext keyUsage=critical,keyCertSign,cRLSign 2>/dev/null
openssl req -new -nodes -newkey rsa:2048 -keyout "$d/pg/server.key" -out "$d/server.csr" -subj /CN=127.0.0.1 2>/dev/null
printf '%s\n' 'basicConstraints=critical,CA:FALSE' 'subjectAltName=IP:127.0.0.1' 'extendedKeyUsage=serverAuth' > "$d/server.ext"
openssl x509 -req -days 1 -in "$d/server.csr" -CA "$d/ca.crt" -CAkey "$d/ca.key" -CAcreateserial -out "$d/pg/server.crt" -extfile "$d/server.ext" 2>/dev/null
"$p/pg_ctl" -D "$d/pg" -w -l "$d/server.log" -o "-h 127.0.0.1 -p $port -c unix_socket_directories= -c ssl=on -c fsync=on -c synchronous_commit=on" start
cleanup(){ "$p/pg_ctl" -D "$d/pg" -w -m fast stop; test ! -e "$d/pg/postmaster.pid"; rm -rf -- "$d"; }
trap cleanup EXIT
env -i PATH="/usr/bin:/bin" HOME="$d" FORMAL_PG_URL="postgresql://model_owner:$(cat "$d/pw")@127.0.0.1:$port/postgres?sslmode=verify-full&sslrootcert=$d/ca.crt" timeout 40 "$1"
