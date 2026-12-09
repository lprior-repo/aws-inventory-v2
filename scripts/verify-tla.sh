#!/usr/bin/env bash
# Model-check every TLA+ spec under specs/tla with TLC.
#
#   scripts/verify-tla.sh                 # every area
#   scripts/verify-tla.sh specs/tla/fleet # one or more areas
#
# Layout: specs/tla/<area>/<Module>.tla with one or more configs named
# <Module>.cfg or <Module>.<variant>.cfg. A config whose name ends in
# .expect-violation.cfg is a non-vacuity witness: it enables a known-bad
# guard via a constant and must make TLC report a violation.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
command -v tlc >/dev/null || { echo "verify-tla: tlc not on PATH" >&2; exit 2; }
export JAVA_TOOL_OPTIONS="${JAVA_TOOL_OPTIONS:--Xmx4g -XX:+UseParallelGC}"
workers="${TLC_WORKERS:-4}"

if [ "$#" -eq 0 ]; then set -- specs/tla/*/; fi
mapfile -t configs < <(find "$@" -maxdepth 1 -name '*.cfg' | sort)
[ "${#configs[@]}" -gt 0 ] || { echo "verify-tla: no configs under $*" >&2; exit 2; }

failed=0
for cfg in "${configs[@]}"; do
	dir="$(dirname "$cfg")"
	base="$(basename "$cfg" .cfg)"
	module="${base%%.*}"
	meta="target/tla/${dir#specs/tla/}/$base"
	log="$meta.log"
	mkdir -p "$meta"
	set +e
	(cd "$dir" && tlc -workers "$workers" -cleanup -metadir "$root/$meta" \
		-teSpecOutDir "$root/$meta" -config "$base.cfg" "$module.tla") >"$log" 2>&1
	status=$?
	set -e
	states="$(grep -Eo '[0-9,]+ distinct states found' "$log" | tail -1 || true)"
	if [[ "$base" == *.expect-violation ]]; then
		if [ "$status" -ne 0 ] && grep -Eq 'is violated|Deadlock reached' "$log"; then
			echo "ok   $cfg (violation found as expected)"
		else
			echo "FAIL $cfg (expected a violation, exit $status; see $log)"
			failed=1
		fi
	elif [ "$status" -eq 0 ]; then
		echo "ok   $cfg (${states:-states unknown})"
	else
		echo "FAIL $cfg (exit $status; see $log)"
		failed=1
	fi
done
exit "$failed"
