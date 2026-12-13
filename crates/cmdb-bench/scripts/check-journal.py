#!/usr/bin/env python3
"""Check a suite's synced prefix, or compare complete runs on two output devices.

Capture stderr to OUT/sync.log. An interrupted prefix is never a passing run.
The database registration check only verifies ledger pairing. Run the ignored
PostgreSQL cleanup tests to independently verify actual database removal.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import statistics
import sys

MAX = 256 << 20
RECEIPT = re.compile(rb"^\[(\d+)/(\d+)\] \w+ (\S+) journal_sync_ns=(\d+) journal_sha256=([0-9a-f]{64})$")


def read_file(path):
    with path.open("rb") as stream:
        data = stream.read(MAX + 1)
    if len(data) > MAX:
        raise ValueError(f"oversize {path}")
    return data


def check(root):
    manifest = json.loads(read_file(root / "manifest.json"))
    expected = {entry["metadata"]["id"]: entry for entry in manifest["cases"]}
    if not expected or len(expected) != manifest["selected"] or len(expected) != len(manifest["cases"]):
        raise ValueError("empty or duplicate manifest")
    receipts = [m.groups() for line in read_file(root / "sync.log").splitlines()
                if (m := RECEIPT.fullmatch(line))]
    journal = read_file(root / "results.jsonl")
    lines = journal.splitlines(keepends=True)
    if len(receipts) > len(lines):
        raise ValueError("acknowledged records missing from journal")
    observed = set()
    sync_ns = []
    for index, (seq, total, name, latency, sha) in enumerate(receipts):
        record = lines[index]
        if not record.endswith(b"\n") or hashlib.sha256(record).hexdigest().encode() != sha:
            raise ValueError(f"journal checksum mismatch at {index}")
        key = name.decode()
        if (int(seq) != index+1 or int(total) != len(expected) or key in observed
                or key not in expected or json.loads(record)["entry"] != expected[key]):
            raise ValueError(f"unexpected journal entry at {index}")
        observed.add(key)
        sync_ns.append(int(latency))
    paired = 0
    unconfirmed = 0
    for path in (root / "workers").glob("*/db-names"):
        pending = set()
        for line in read_file(path).decode().splitlines():
            state, name = line.split("\t")
            if state == "pending" and name not in pending:
                pending.add(name)
            elif state == "owned" and name in pending:
                pending.remove(name)
                paired += 1
            else:
                raise ValueError(f"invalid registration ledger {path}")
        unconfirmed += len(pending)
    report_path = root / "report.json"
    complete = report_path.exists()
    if complete:
        report = json.loads(read_file(report_path))
        if (observed != expected.keys() or len(lines) != len(receipts)
                or len(report["results"]) != len(receipts)
                or any(json.loads(line) != result for line, result in zip(lines, report["results"]))):
            raise ValueError("journal, report and manifest disagree")
        complete = (unconfirmed == 0 and report["counts"]["passed"] == len(expected)
                    and all(row["status"] == "passed" for row in report["results"]))
    result = dict(output=str(root),device=root.stat().st_dev,selected=len(expected),
                  synced=len(receipts),unverified_lines=len(lines)-len(receipts),
                  registrations=paired,unconfirmed=unconfirmed,complete=complete,
                  median_sync_ns=statistics.median(sync_ns) if sync_ns else None,
                  max_sync_ns=max(sync_ns, default=None))
    return result, expected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, nargs="+")
    args = parser.parse_args()
    previous = None
    success = True
    for root in args.out:
        result, cases = check(root)
        if previous is not None and previous != cases:
            raise ValueError("cannot compare different workloads")
        previous = cases
        print(json.dumps(result))
        success &= result["complete"]
    return 0 if success else 1


if __name__ == "__main__":
    sys.exit(main())
