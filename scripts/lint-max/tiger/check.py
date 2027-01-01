import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
LIMITS = HERE / 'limits.json'
LINTS = (
    'too_many_lines', 'too_many_arguments', 'excessive_nesting', 'cognitive_complexity',
    'large_types_passed_by_value', 'large_futures', 'wildcard_enum_match_arm',
    'shadow_same', 'shadow_reuse', 'shadow_unrelated', 'wildcard_imports',
    'allow_attributes_without_reason', 'cast_possible_truncation', 'cast_possible_wrap',
    'cast_precision_loss', 'cast_sign_loss', 'unwrap_in_result', 'must_use_candidate',
    'disallowed_methods', 'disallowed_types', 'mem_forget',
)


def package(path):
    parts = Path(path).parts
    if len(parts) > 2 and parts[0] == 'crates':
        return parts[1]
    return 'root'


def collect(stream):
    sites = set()
    complete = False
    for line in stream:
        record = json.loads(line)
        if record['reason'] == 'build-finished':
            complete = record['success']
        if record['reason'] != 'compiler-message':
            continue
        message = record['message']
        if message['level'] == 'error':
            print(message['rendered'], file=sys.stderr)
        rule = (message.get('code') or {}).get('code', '').removeprefix('clippy::')
        if rule not in LINTS:
            continue
        for span in message['spans']:
            if not span['is_primary']:
                continue
            location = Path(os.path.normpath(ROOT / span['file_name']))
            if not location.is_relative_to(ROOT):
                continue
            path = location.relative_to(ROOT).as_posix()
            if rule.startswith('disallowed_') and not path.startswith('crates/core/src/'):
                continue
            sites.add((package(path), rule, path, span['line_start'], span['column_start']))
    if not complete:
        raise RuntimeError('Clippy did not complete the workspace')
    return sorted(sites)


def counts(sites):
    result = {}
    for crate, rule, *_ in sites:
        group = result.setdefault(crate, {})
        group[rule] = group.get(rule, 0) + 1
    return result


def check(sites, limits):
    failed = False
    for crate, rules in counts(sites).items():
        for rule, total in rules.items():
            ceiling = limits.get(crate, {}).get(rule, 0)
            if total > ceiling:
                failed = True
                print(f'{crate}: {rule}: {total} exceeds {ceiling}', file=sys.stderr)
                for pkg, lint, path, line, col in sites:
                    if pkg == crate and lint == rule:
                        print(f'{path}:{line}:{col}: {rule}', file=sys.stderr)
    return int(failed)


def main():
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--strict', action='store_true', help='reject all measured violations')
    mode.add_argument('--report', action='store_true', help='print actual counts, never edit limits')
    args = parser.parse_args()
    command = ['cargo', 'clippy', '--locked', '--workspace', '--all-targets', '--all-features',
               '--no-deps', '--keep-going', '--message-format=json', '--', '-D', 'warnings']
    for rule in LINTS:
        command.extend(['--force-warn', f'clippy::{rule}'])
    with subprocess.Popen(command, cwd=ROOT, stdout=subprocess.PIPE, text=True,
                          env=dict(os.environ, CLIPPY_CONF_DIR=str(HERE))) as process:
        sites = collect(process.stdout)
        if process.wait():
            return 2
    if args.report:
        print(json.dumps(counts(sites), indent=2, sort_keys=True))
        return 0
    return check(sites, {} if args.strict else json.loads(LIMITS.read_text()))


if __name__ == '__main__':
    sys.exit(main())
