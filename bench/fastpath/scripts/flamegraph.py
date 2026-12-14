#!/usr/bin/env python3
"""Turn perf script -F comm,ip,sym,dso --no-inline into a private offline CPU flame graph."""
from collections import Counter
import json
from pathlib import Path
import re
import sys

FRAME = re.compile(r'^\s+[0-9a-fA-F]+\s+(.+)\s+\((.*)\)\s*$')
HASH = re.compile(r'::h[0-9a-f]{16}\b')


def stacks(lines, diagnostics):
    frames = []
    for line in lines:
        if line.startswith('#'):
            continue
        if line.strip() and not line[0].isspace():
            diagnostics['headers'] += 1
            if frames:
                yield tuple(reversed(frames))
                frames.clear()
            continue
        if not line.strip():
            if frames:
                yield tuple(reversed(frames))
                frames.clear()
            continue
        match = FRAME.match(line)
        if match:
            symbol = HASH.sub('', match[1])
            if symbol == '[unknown]':
                symbol += ' ' + Path(match[2]).name
            frames.append(symbol)
        else:
            diagnostics['malformed_frames'] += 1
    if frames:
        yield tuple(reversed(frames))


def summarize(lines):
    diagnostics = Counter()
    counts = Counter(stacks(lines, diagnostics))
    if not counts:
        raise ValueError('No CPU stacks parsed. Check the perf event and script format.')
    leaves = Counter()
    names = {}
    paths = []
    for stack, count in counts.most_common():
        leaves[stack[-1]] += count
        paths.append([count, [names.setdefault(name, len(names)) for name in stack]])
    unknown = sum(n for stack, n in counts.items()
                  if any(f.startswith('[unknown]') for f in stack))
    return dict(samples=counts.total(), distinct=len(counts),
                stacks_with_unknown=unknown, malformed_frames=diagnostics['malformed_frames'],
                headers=diagnostics['headers'],
                unresolved=sum(v for k, v in leaves.items() if k.startswith('[unknown]')),
                top=leaves.most_common(40)), dict(names=list(names), paths=paths)


def render(data):
    # Symbols are untrusted text. Never interpolate into HTML or innerHTML.
    payload = json.dumps(data, separators=(',', ':')).replace('<', r'\u003c')
    return Path(__file__).with_name('flamegraph.html').read_text().replace('__PROFILE__', payload)


if __name__ == '__main__':
    out = Path(sys.argv[1])
    summary, profile = summarize(sys.stdin)
    if '--require-complete' in sys.argv and (
            summary['headers'] != summary['samples'] or summary['malformed_frames']):
        raise SystemExit(f"Only {summary['samples']}/{summary['headers']} CPU stacks parsed cleanly")
    (out / 'cpu.json').write_text(json.dumps(summary, indent=2) + '\n')
    (out / 'cpu.html').write_text(render(profile))
