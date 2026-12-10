#!/bin/bash
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
export INVENTORY_SOURCE_ROOT="${INVENTORY_SOURCE_ROOT:-$(git -C "$root" rev-parse --show-toplevel)}"
TLA_TOOLS_JAR="${TLA_TOOLS_JAR:-${TLA2TOOLS_JAR:?set absolute path to pinned TLC}}"
: "${VERUS_BIN:?set absolute verifier or wrapper path}"
: "${PG18_ROOT:?set absolute path to verified PostgreSQL package extraction}"
printf '%s  %s\n' 28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b "$TLA_TOOLS_JAR" | sha256sum -c -
d=$(mktemp -d /tmp/inventory-completion-mark.XXXXXX)
echo "Fixture: $d"
cd "$d"
cp -- "$root"/{*.cfg,CompletionMark.tla,bridge.rs,cases.py,pg-run.sh} .
tlc() { timeout 90s java -Xmx192m -cp "$TLA_TOOLS_JAR" tlc2.TLC -workers 1 -config "$1.cfg" CompletionMark.tla > "$1.log" 2>&1; }
tlc receipts
grep -q '38400 states generated, 38400 distinct states found,' receipts.log
expected_tlc_failure() {
    local rc=0
    tlc "$1" || rc=$?
    test "$rc" = 12
    grep -Fq "Invariant $2 is violated." "$1.log"
}
for mode in mismatch missing authorityOnly joinLeak rewrite; do expected_tlc_failure "$mode" Safety; done
for mode in ReachClaimedMissing ReachUnclaimedLatest ReachNegativeTimestamp; do expected_tlc_failure "$mode" "$mode"; done
python3 cases.py
timeout 90s "$VERUS_BIN" --compile -o bridge bridge.rs | tee verus.log
grep -Fq '3 verified, 0 errors' verus.log
./bridge < cases.csv > verus.csv
cmp tlc.csv verus.csv
bash pg-run.sh full.sql pg.csv
cmp tlc.csv pg.csv
python3 - <<'PY'
from pathlib import Path
def replace_once(s,a,b,count=1):
    if s.count(a) != count:
        raise SystemExit('mutation input mismatch')
    return s.replace(a,b)
s=Path('bridge.rs').read_text()
a=s.index('    if prior.0 != 0 ||')
p=s[a:]
p=replace_once(p,'w.0 == 2 && o.0 != 1','w.0 == 2 && o.0 != 1 && o.0 != 0')
p=replace_once(p,'w.1 == 2 && o.1 != 1','w.1 == 2 && o.1 != 1 && o.1 != 0')
Path('missing_mut.rs').write_text(s[:a]+p)
q=Path('full.sql').read_text()
q=replace_once(q,"coalesce(outcomes.outcome,'partial')","coalesce(outcomes.outcome,'complete')")
Path('mutated.sql').write_text(q)
PY
rc=0
timeout 90s "$VERUS_BIN" missing_mut.rs > missing-mut-verus.log 2>&1 || rc=$?
test "$rc" = 1
grep -Fq 'postcondition not satisfied' missing-mut-verus.log
bash pg-run.sh mutated.sql pg-mut.csv
python3 - <<'PY'
from pathlib import Path
a,b=(f.read_text().splitlines() for f in map(Path,('pg.csv','pg-mut.csv')))
if len(a) != 19200 or len(b) != 19200 or any(x.split(',')[0] != y.split(',')[0] for x,y in zip(a,b)):
    raise SystemExit('mutation receipt identity mismatch')
n=sum(x!=y for x,y in zip(a,b))
if n != 268:
    raise SystemExit(f'expected 268 changed PostgreSQL receipts, found {n}')
print(f'{n} changed PostgreSQL outcomes under missing-as-complete mutation')
PY
sha256sum pg.csv verus.csv tlc.csv
