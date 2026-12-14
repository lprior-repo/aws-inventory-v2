#!/usr/bin/env python3
"""Validate a completed single-account inventory_timing log and export a local timeline."""
import argparse
from collections import Counter, defaultdict
import csv
import json
import os
from pathlib import Path
import re

ANSI = re.compile(r'\x1b\[[0-9;]*m')
FIELDS = re.compile(r'(\w+)=(?:"([\w.-]+)"|(\d+|true|false))(?=\s|$)')
COMMON = 'kind start_us elapsed_us ok'.split()
OP = 'service operation region'.split()
SCHEMA = {
    'startup': COMMON + ['stage'],
    'attempt': COMMON + OP + ['trace_id', 'attempt', 'dropped', 'class'],
    'call': COMMON + OP + ['trace_id', 'attempts', 'class'],
    'page_ready': COMMON + OP + ['generation', 'prepare_us', 'cache_check_us'],
    'page_commit': COMMON + OP + ['generation', 'rows', 'done'],
}
COLUMNS = list(dict.fromkeys(k for fields in SCHEMA.values() for k in fields))


def events(lines):
    metrics = None
    rows = []
    for raw in lines:
        line = ANSI.sub('', raw).strip()
        if line.startswith('metrics '):
            if metrics is not None:
                raise ValueError('supply a single sweep log')
            metrics = {k: int(v) for k, v in re.findall(r'(\w+)=(\d+)\b', line)}
        if 'TRACE inventory_timing: ' not in line:
            continue
        payload = line.split('TRACE inventory_timing: ', 1)[1]
        event = {k: quoted or plain for k, quoted, plain in FIELDS.findall(payload)}
        kind = event.get('kind')
        if kind == 'attempt':
            # Older, complete captures only emitted completed attempts.
            dropped = event.setdefault('dropped', 'false')
            if dropped not in ('true', 'false') or (dropped == 'true' and event.get('ok') != 'false'):
                raise ValueError('invalid dropped attempt')
        if kind in ('attempt', 'call'):
            # Captures made before the class field carry only the ok flag.
            event.setdefault('class', 'ok' if event.get('ok') == 'true' else 'unclassified')
            if (event['class'] == 'ok') != (event.get('ok') == 'true'):
                raise ValueError('class disagrees with ok')
        if kind not in SCHEMA or set(event) != set(SCHEMA[kind]) or FIELDS.sub('', payload).strip():
            raise ValueError('unexpected timing event format')
        for key in ('start_us', 'elapsed_us', 'attempts', 'trace_id', 'attempt', 'generation', 'rows',
                    'prepare_us', 'cache_check_us'):
            if key in event:
                event[key] = int(event[key])
        rows.append(event)
    if not metrics or not rows:
        raise ValueError('missing metrics or events, use RUST_LOG=inventory_timing=trace')
    counts = Counter(r['kind'] for r in rows)
    if counts['attempt'] != metrics.get('api_attempts') or counts['page_commit'] != metrics.get('store_commits'):
        raise ValueError(f"event counts disagree with the sweep summary "
                         f"(attempts {counts['attempt']}/{metrics.get('api_attempts')}, "
                         f"commits {counts['page_commit']}/{metrics.get('store_commits')})")
    calls = {r['trace_id']: r for r in rows if r['kind'] == 'call'}
    if len(calls) != counts['call']:
        raise ValueError('duplicate call ID')
    attempts = defaultdict(list)
    for r in rows:
        if r['kind'] != 'attempt':
            continue
        call = calls.get(r['trace_id'])
        if not call or any(call[key] != r[key] for key in OP):
            raise ValueError('unmatched attempt')
        attempts[r['trace_id']].append(r['attempt'])
    for i, call in calls.items():
        if sorted(attempts[i]) != list(range(1, call['attempts'] + 1)):
            raise ValueError('missing or duplicate attempt')
    return sorted(rows, key=lambda r: r['start_us'])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('log', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    with args.log.open() as src:
        rows = events(src)
    args.output.mkdir(mode=0o700)
    with (args.output / 'events.csv').open('w', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=COLUMNS)
        writer.writeheader()
        writer.writerows(rows)
    # Only the allowlisted metadata reaches the offline viewer.
    payload = [[r.get(k) for k in COLUMNS] for r in rows]
    data = json.dumps([COLUMNS, payload], separators=(',', ':')).replace('<', r'\u003c')
    template = Path(__file__).with_suffix('.html').read_text()
    (args.output / 'timeline.html').write_text(template.replace('__EVENTS__', data))
    print(dict(Counter(r['kind'] for r in rows)))


if __name__ == '__main__':
    main()
