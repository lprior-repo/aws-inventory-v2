#!/usr/bin/env python3
"""Run one controlled local benchmark and retain bounded Linux process samples.

The sampled CPU values are lower bounds (processes may exit between samples).
wait4-style child rusage is captured separately. Neither is a hardware profiler.
No environment values or process command lines are recorded.
"""
import argparse
import json
import os
from pathlib import Path
import resource
import signal
import subprocess
import time


def snapshot(pid):
    try:
        raw = (Path("/proc") / str(pid) / "stat").read_text()
        close = raw.rfind(")")
        fields = raw[close + 2:].split()
        return {
            "pid": pid,
            "name": raw[raw.find("(") + 1:close],
            "parent": int(fields[1]),
            "start_ticks": int(fields[19]),
            "user_ticks": int(fields[11]),
            "system_ticks": int(fields[12]),
            "rss_pages": max(0, int(fields[21])),
            "threads": int(fields[17]),
        }
    except (OSError, ValueError, IndexError):
        return None


def sample_tree(root_pid, records, elapsed):
    current = {}
    for entry in Path("/proc").iterdir():
        if entry.name.isdecimal() and len(current) < 16384:
            row = snapshot(int(entry.name))
            if row is not None:
                current[row["pid"]] = row
    selected = {root_pid}
    for _ in range(16):
        added = {pid for pid, row in current.items() if row["parent"] in selected}
        if added <= selected:
            break
        selected.update(added)
    for pid in selected:
        row = current.get(pid)
        if row is None:
            continue
        key = f"{pid}:{row['start_ticks']}"
        previous = records.get(key)
        row["last_observed_seconds"] = elapsed
        row["peak_rss_pages"] = max(row["rss_pages"], 0 if previous is None else previous["peak_rss_pages"])
        row["peak_threads"] = max(row["threads"], 0 if previous is None else previous["peak_threads"])
        if len(records) < 32768 or key in records:
            records[key] = row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--timeout", type=float, default=600)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command or not 1 <= args.timeout <= 3600:
        parser.error("command and timeout from 1 through 3600 seconds required")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    log = args.output.with_suffix(".log")
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    records = {}
    started = time.monotonic()
    timed_out = False
    with log.open("xb") as output:
        child = subprocess.Popen(command, stdout=output, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            while child.poll() is None:
                elapsed = time.monotonic() - started
                sample_tree(child.pid, records, elapsed)
                if elapsed >= args.timeout:
                    timed_out = True
                    os.killpg(child.pid, signal.SIGTERM)
                    try:
                        child.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        os.killpg(child.pid, signal.SIGKILL)
                    break
                time.sleep(0.1)
        finally:
            if child.poll() is None:
                os.killpg(child.pid, signal.SIGKILL)
            code = child.wait()
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    result = {
        "version": 1,
        "command": command,
        "exit_code": code,
        "timed_out": timed_out,
        "wall_seconds": time.monotonic() - started,
        "sample_interval_seconds": 0.1,
        "clock_ticks_per_second": os.sysconf("SC_CLK_TCK"),
        "page_bytes": os.sysconf("SC_PAGE_SIZE"),
        "available_cpus": len(os.sched_getaffinity(0)),
        "waited_children_user_seconds": after.ru_utime - before.ru_utime,
        "waited_children_system_seconds": after.ru_stime - before.ru_stime,
        "waited_children_max_rss_kib": after.ru_maxrss,
        "process_samples": list(records.values()),
        "limits": "100ms samples can miss short-lived processes and exit-time CPU; RSS is per-process; rusage includes reaped descendants; PostgreSQL daemons may be reparented outside this tree; no hardware-counter attribution",
    }
    with args.output.open("x") as output:
        json.dump(result, output, indent=2)
        output.write("\n")
    print(json.dumps({key: value for key, value in result.items() if key != "process_samples"}))
    return 124 if timed_out else code


if __name__ == "__main__":
    raise SystemExit(main())
