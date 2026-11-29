#!/usr/bin/env python3
"""Check paired baseline/candidate JSONL from catalog_validation_bench.

The relative guard is hardware-independent: both binaries must run on the same
host with the same catalog and an otherwise idle CPU. The default improvement
thresholds were selected before the indexed-validator measurement.
"""

import argparse
import json
import statistics
import re
from pathlib import Path

PHASES = {
    "service_validation": ("services", "shapes"),
    "runtime_catalog": ("plans", "schemas", "relations"),
}


def load(path):
    records = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    headers = [row for row in records if "catalog_bytes" in row]
    if not headers or any(row.get("file_io_excluded") is not True for row in headers):
        raise ValueError(f"{path}: missing or incompatible benchmark metadata")
    if len({row["catalog_bytes"] for row in headers}) != 1:
        raise ValueError(f"{path}: catalog size changed between samples")
    digests = {row.get("catalog_sha256") for row in headers}
    if len(digests) != 1 or not all(isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value) for value in digests):
        raise ValueError(f"{path}: missing or inconsistent catalog content digest")
    result = {"catalog_bytes": headers[0]["catalog_bytes"], "catalog_sha256": headers[0]["catalog_sha256"], "phases": {}}
    for phase, fields in PHASES.items():
        rows = [row for row in records if row.get("phase") == phase]
        if len(rows) < 3:
            raise ValueError(f"{path}: {phase} needs at least three samples")
        counts = {tuple(row[field] for field in fields) for row in rows}
        if len(counts) != 1:
            raise ValueError(f"{path}: {phase} output counts changed between samples")
        timings = [row["elapsed_ns"] for row in rows]
        if any(type(value) is not int or value <= 0 for value in timings):
            raise ValueError(f"{path}: {phase} has a nonpositive/noninteger duration")
        result["phases"][phase] = {
            "counts": dict(zip(fields, next(iter(counts)))),
            "samples_ns": timings,
            "median_ns": statistics.median(timings),
            "minimum_ns": min(timings),
            "maximum_ns": max(timings),
        }
    return result


def compare(baseline, candidate, thresholds):
    if baseline["catalog_bytes"] != candidate["catalog_bytes"] or baseline["catalog_sha256"] != candidate["catalog_sha256"]:
        raise ValueError("catalog content differs; benchmarks are not comparable")
    comparisons = {}
    for phase, threshold in thresholds.items():
        old = baseline["phases"][phase]
        new = candidate["phases"][phase]
        if len(old["samples_ns"]) != len(new["samples_ns"]):
            raise ValueError(f"{phase}: sample counts differ")
        if old["counts"] != new["counts"]:
            raise ValueError(f"{phase}: semantic output counts differ")
        ratio = new["median_ns"] / old["median_ns"]
        comparisons[phase] = {
            "counts": old["counts"],
            "baseline_median_ns": old["median_ns"],
            "candidate_median_ns": new["median_ns"],
            "candidate_over_baseline": ratio,
            "speedup": old["median_ns"] / new["median_ns"],
            "reduction_percent": (1 - ratio) * 100,
            "maximum_ratio": threshold,
            "passed": ratio <= threshold,
        }
    return {"passed": all(row["passed"] for row in comparisons.values()), "phases": comparisons}


def ratio(value):
    parsed = float(value)
    if not 0 < parsed <= 1:
        raise argparse.ArgumentTypeError("ratio must be in (0, 1]")
    return parsed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--max-service-ratio", type=ratio, default=0.5)
    parser.add_argument("--max-runtime-ratio", type=ratio, default=0.8)
    args = parser.parse_args()
    old = load(args.baseline)
    new = load(args.candidate)
    result = compare(old, new, {
        "service_validation": args.max_service_ratio,
        "runtime_catalog": args.max_runtime_ratio,
    })
    result.update({"baseline": old, "candidate": new})
    args.output.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result["phases"], indent=2))
    raise SystemExit(0 if result["passed"] else 1)


if __name__ == "__main__":
    main()
