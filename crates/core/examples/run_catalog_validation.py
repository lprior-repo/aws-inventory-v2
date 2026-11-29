#!/usr/bin/env python3
"""Run alternating fresh-process baseline/candidate validation probes.

Both executables must be linked from catalog_validation_bench.rs using the same
release flags. Run on an otherwise idle CPU; this script does not reserve cores.
"""

import argparse
import hashlib
import json
import os
import resource
import subprocess
import time
from pathlib import Path

from compare_catalog_validation import compare, load


def bounded_samples(value):
    count = int(value)
    if not 3 <= count <= 31:
        raise argparse.ArgumentTypeError("samples must be between 3 and 31")
    return count


def run_one(mode, binary, catalog, log, pair):
    command = [str(binary.resolve()), str(catalog.resolve()), "1", "0"]
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    started = time.perf_counter_ns()
    result = subprocess.run(command, capture_output=True, text=True, timeout=120, check=True)
    elapsed = time.perf_counter_ns() - started
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    log.write(result.stdout)
    log.flush()
    rows = [json.loads(line) for line in result.stdout.splitlines()]
    print(pair, mode, [(row["phase"], row["elapsed_ns"]) for row in rows if "phase" in row], flush=True)
    return {
        "pair": pair, "mode": mode, "command": command, "rows": rows,
        "process_wall_ns": elapsed,
        "user_s": after.ru_utime - before.ru_utime,
        "system_s": after.ru_stime - before.ru_stime,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("catalog", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--samples", type=bounded_samples, default=5)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    results = []
    with (args.output / "baseline.jsonl").open("w") as baseline, (args.output / "candidate.jsonl").open("w") as candidate:
        logs = {"baseline": baseline, "candidate": candidate}
        binaries = {"baseline": args.baseline, "candidate": args.candidate}
        for pair in range(args.samples):
            order = ["baseline", "candidate"] if pair % 2 == 0 else ["candidate", "baseline"]
            for mode in order:
                results.append(run_one(mode, binaries[mode], args.catalog, logs[mode], pair))
    (args.output / "paired-runs.json").write_text(json.dumps(results, indent=2) + "\n")
    environment = {
        "catalog_sha256": hashlib.sha256(args.catalog.read_bytes()).hexdigest(),
        "binary_sha256": {mode: hashlib.sha256(path.read_bytes()).hexdigest() for mode, path in binaries.items()},
        "samples_per_mode": args.samples, "processes": "fresh process per sample",
        "order": "alternating AB/BA", "warmups": 0, "logical_cpus": os.cpu_count(),
        "file_io_and_hashing_excluded_from_phase_timers": True,
    }
    (args.output / "run-environment.json").write_text(json.dumps(environment, indent=2) + "\n")
    old = load(args.output / "baseline.jsonl")
    new = load(args.output / "candidate.jsonl")
    result = compare(old, new, {"service_validation": 0.5, "runtime_catalog": 0.8})
    result.update({"baseline": old, "candidate": new})
    (args.output / "comparison.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result["phases"], indent=2))
    raise SystemExit(0 if result["passed"] else 1)


if __name__ == "__main__":
    main()
