import re
from pathlib import Path

keys = ("keep", "interrupted", "signal", "children", "db", "result")
tlc = set()
for block in Path("dump.txt.dump").read_text().split("State ")[1:]:
    fields = dict(re.findall(r'^[/\\]+ (\w+) = ("[^"]+"|TRUE|FALSE)$', block, re.M))
    if fields.get("phase") == '"done"':
        tlc.add(tuple(fields[key].strip('"').lower() for key in keys))
rust = {tuple(line.split(",")[1:]) for line in Path("receipt.log").read_text().splitlines() if line.startswith("case,")}
if not (len(tlc) == len(rust) == 18 and tlc == rust):
    raise SystemExit(f"mismatch: tlc-only {tlc-rust}; rust-only {rust-tlc}; total {len(tlc)}/{len(rust)}")
print("PASS: exact equality of all 18 reachable terminal projections (TLC vs extracted Rust)")
