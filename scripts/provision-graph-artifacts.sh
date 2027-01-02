#!/usr/bin/env bash
set -euo pipefail
DIR="${AWS_INVENTORY_GRAPH_ARTIFACTS:-$PWD/.local/graph-artifacts}"
mkdir -p "$DIR"
fetch() {
  [ -f "$DIR/$2" ] && sha256sum "$DIR/$2" | grep -q "^$3" && return 0
  curl -fsSL "$1" -o "$DIR/$2"
  echo "$3  $DIR/$2" | sha256sum -c -
}
fetch "https://download.redis.io/releases/redis-8.10.3.tar.gz" redis-8.10.3.tar.gz edde778f6bdee7581e42fc139ca9e07e2822212092f7501f99989656e3629d02
fetch "https://github.com/FalkorDB/FalkorDB/releases/download/v6.0.4/falkordb-x64.so" falkordb.so 0e71f1b4add13ab1831dc68dc03fdb715e0e813e23216163cc5ab37b0ae3f1f2
echo "Provisioned $DIR"
