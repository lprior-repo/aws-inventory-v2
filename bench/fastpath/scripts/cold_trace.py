#!/usr/bin/env python3
"""Sample one Linux sweep cgroup. Record counts only, never addresses or command arguments."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import sys
import subprocess
import threading
import time

COUNTERS = {'ActiveOpens', 'AttemptFails', 'RetransSegs', 'TCPSynRetrans',
            'TCPTimeouts', 'TCPBacklogDrop', 'TCPMemoryPressures', 'TCPRcvQDrop'}
COOKIE = re.compile(r'\bsk:([a-f0-9]+)\b')
TIMER = re.compile(r'timer:\(on,[^,]+,(\d+)\)')
TOTAL = re.compile(r'\bretrans:\d+/(\d+)\b')


def host_snapshot(interface):
    counts = {}
    for name in ('snmp', 'netstat'):
        lines = Path('/proc/net', name).read_text().splitlines()
        for header, values in zip(lines[::2], lines[1::2]):
            if header.startswith(('Tcp:', 'TcpExt:')):
                counts.update({k: int(v) for k, v in zip(header.split(), values.split())
                               if k in COUNTERS})
    if interface:
        for metric in ('rx_bytes', 'tx_bytes', 'rx_dropped', 'tx_dropped', 'rx_errors', 'tx_errors'):
            counts[metric] = int(Path('/sys/class/net', interface, 'statistics', metric).read_text())
    return counts


def sample_sockets(state, lines, seen):
    """A sampled socket's highest counter is a lower bound, not a count per poll."""
    missing = current = retrying = 0
    for line in lines:
        current += 1
        cookie = COOKIE.search(line)
        retries = (TIMER if state == 'syn-sent' else TOTAL).search(line)
        if not cookie or not retries:
            missing += 1
            continue
        n = int(retries[1])
        key = cookie[1]
        seen[key] = max(n, seen.get(key, 0))
        retrying += int(n > 0)
    return dict(current=current, retrying=retrying, missing=missing,
                observed=len(seen), summed_max=sum(seen.values()))


def sockets(state, cgroup, port, seen):
    flags = '-HtOneo' if state == 'syn-sent' else '-HtOnei'
    result = subprocess.run(['ss', flags, 'state', state, f'cgroup = {cgroup} and dport = :{port}'],
                            text=True, capture_output=True, timeout=3, check=True)
    return sample_sockets(state, result.stdout.splitlines(), seen)


def process_cpu(pid):
    try:
        fields = Path('/proc', str(pid), 'stat').read_text().rsplit(')', 1)[1].split()
        return round((int(fields[11]) + int(fields[12])) / os.sysconf('SC_CLK_TCK'), 4)
    except (FileNotFoundError, ProcessLookupError):
        return None


def scheduler(pid, seen):
    """Sum per-thread cumulative Linux run-queue wait. Short-lived threads can be missed."""
    try:
        for task in Path('/proc', str(pid), 'task').iterdir():
            try:
                run, wait, switches = map(int, (task / 'schedstat').read_text().split())
                seen[task.name] = (run, wait, switches)
            except (FileNotFoundError, ProcessLookupError):
                continue
    except (FileNotFoundError, ProcessLookupError):
        pass
    return dict(threads_seen=len(seen), runtime_ns=sum(t[0] for t in seen.values()),
                runqueue_ns=sum(t[1] for t in seen.values()), slices=sum(t[2] for t in seen.values()))


def current_group():
    group = Path('/proc/self/cgroup').read_text().strip().split('::')[-1]
    if not group.startswith('/') or group == '/':
        raise RuntimeError('use a dedicated cgroup v2 scope')
    return group


def monitor(start, stop, pid, path, interface=None, port=443):
    group = current_group()
    threads = {}
    seen = {'syn-sent': {}, 'established': {}}
    rows = []
    errors = 0
    next_established = 0
    while True:
        now = time.monotonic_ns()
        row = dict(t=round((now - start) / 1e9, 6), process_cpu_s=process_cpu(pid),
                   host=host_snapshot(interface), scheduler=scheduler(pid, threads))
        rows.append(row)
        if stop.is_set():
            break
        for state in seen:
            if state == 'established':
                if row['t'] < next_established:
                    continue
                next_established = row['t'] + 1
            before = time.monotonic_ns()
            try:
                row[state] = sockets(state, group, port, seen[state])
            except (subprocess.SubprocessError, OSError):
                errors += 1
                continue
            row[state]['probe_ms'] = round((time.monotonic_ns() - before) / 1e6, 3)
        stop.wait(max(0, 0.25 - (time.monotonic_ns() - now) / 1e9))
    host_delta = {k: v - rows[0]['host'][k] for k, v in rows[-1]['host'].items()}
    data = dict(errors=errors, samples=rows, port=port, host_delta=host_delta)
    for state, counts in seen.items():
        # ss may omit zero counters. Keep omissions explicit instead of assuming zero.
        missing = sum(r[state]['missing'] for r in rows if state in r)
        data[state] = dict(missing_observations=missing, observed=len(counts), with_repeat=sum(n > 0 for n in counts.values()),
                           summed_max=sum(counts.values()), peak=max((r[state]['current'] for r in rows
                                                                     if state in r), default=None))
    Path(path).write_text(json.dumps(data, separators=(',', ':')) + '\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--interface', choices=os.listdir('/sys/class/net'))
    parser.add_argument('--port', type=int, default=443)
    parser.add_argument('command', nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if args.command[:1] != ['--'] or len(args.command) < 2 or not 1 <= args.port <= 65535:
        parser.error('use -- COMMAND [ARGS] and a valid destination port')
    current_group()
    os.umask(0o077)
    with args.output.open('x'):
        pass
    stop = threading.Event()
    started = time.monotonic_ns()
    with ThreadPoolExecutor(max_workers=1) as pool, subprocess.Popen(args.command[1:]) as proc:
        watcher = pool.submit(monitor, started, stop, proc.pid, args.output, args.interface, args.port)
        try:
            code = proc.wait()
        finally:
            stop.set()
            watcher.result()
    data = json.loads(args.output.read_text())
    if data['errors'] or not data['syn-sent']['observed']:
        print('Trace incomplete or no connecting sockets sampled', file=sys.stderr)
    return code if code >= 0 else 128 - code


if __name__ == '__main__':
    raise SystemExit(main())
