#!/usr/bin/env bash
# Provision pinned native-graph test artifacts (no test-time download).
# Usage: AWS_INVENTORY_GRAPH_ARTIFACTS=<dir> scripts/provision-graph-artifacts.sh
# Default dir: .local/graph-artifacts (gitignored, generated). Pins from
# crates/harness/src/install/graph.rs: REDIS_URL/REDIS_SHA256 and
# LINUX_X86_64_MODULE (falkordb-x64.so -> falkordb.so). Then:
#   AWS_INVENTORY_GRAPH_ARTIFACTS=$PWD/.local/graph-artifacts cargo test -p inventory-harness --lib --all-features install::graph
set -euo pipefail
DIR="${AWS_INVENTORY_GRAPH_ARTIFACTS:-$PWD/.local/graph-artifacts}"
mkdir -p "$DIR"
fetch() { # url file sha256
  [ -f "$DIR/$2" ] && sha256sum "$DIR/$2" | grep -q "^$3" && return 0
  curl -fsSL "$1" -o "$DIR/$2"
  echo "$3  $DIR/$2" | sha256sum -c -
}
fetch "https://download.redis.io/releases/redis-8.10.3.tar.gz" redis-8.10.3.tar.gz edde778f6bdee7581e42fc139ca9e07e2822212092f7501f99989656e3629d02
fetch "https://github.com/FalkorDB/FalkorDB/releases/download/v6.0.4/falkordb-x64.so" falkordb.so 0e71f1b4add13ab1831dc68dc03fdb715e0e813e23216163cc5ab37b0ae3f1f2
echo "Provisioned $DIR"
