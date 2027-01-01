#!/usr/bin/env python3
import argparse
import fcntl
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


OUT = Path('.titania/out')
PROFILE = Path('.titania/profiles/strict-ai')
NIGHTLY = 'nightly-2026-08-21'


def output(*args):
    return subprocess.check_output(args, text=True, stdin=subprocess.DEVNULL).strip()


def run(*args, env=None):
    subprocess.run(args, env=env, check=True, stdin=subprocess.DEVNULL)


def doctor(scope):
    if os.environ.get('TITANIA_DYLINT_LIB'):
        raise RuntimeError('unset TITANIA_DYLINT_LIB to use the pinned Moon Dylint plugin')
    binary = shutil.which('titania-check')
    if not binary:
        raise RuntimeError('titania-check is not on PATH')
    host = output('rustup', 'run', NIGHTLY, 'rustc', '--print', 'host-tuple')
    library = Path(binary).resolve().with_name(f'libtitania_dylint@{NIGHTLY}-{host}.so')
    with tempfile.TemporaryDirectory(prefix='titania-abi-') as directory:
        plugin = Path(directory) / 'libtitania_dylint.so'
        plugin.symlink_to(library.resolve(strict=True))
        env = dict(os.environ, LD_LIBRARY_PATH=directory, RUSTUP_TOOLCHAIN=NIGHTLY)
        result = subprocess.run([binary, 'doctor', '--scope', scope, '--emit', 'json'],
                                env=env, capture_output=True, text=True)
        if result.returncode:
            raise RuntimeError(result.stderr or result.stdout or 'doctor failed')
        report = json.loads(result.stdout)
        row = next((tool for tool in report['tools'] if tool['name'] == 'dylint-lib'), {})
        if row.get('version') != 'abi:verified' or not plugin.samefile(row['path']):
            raise RuntimeError(f'Dylint ABI not verified against {library}')
    print(f'Titania {scope}: {library} abi:verified', flush=True)
    if scope == 'release':
        for tool in ('kani', 'mutants'):
            run('cargo', tool, '--version')
        run('rustup', 'run', '1.100.1', 'rustc', '--version')


def extended(lane):
    run('cargo', lane, '--version')
    path = OUT / 'extended' / f'{lane}.json'
    path.unlink(missing_ok=True)
    run('titania-extended', 'run-lane', lane)
    artifact = json.loads(path.read_text())
    if artifact['lane'] != lane.title() or set(artifact['outcome']) != {'Clean'}:
        raise RuntimeError(f'{lane} missing clean evidence: {path}')
    evidence = artifact['outcome']['Clean']['evidence']
    if evidence['exit_status'] != {'Exited': {'code': 0}} or not evidence['parsed_result_digest']:
        raise RuntimeError(f'invalid {lane} evidence: {path}')


def policy_digest():
    for name in ('policy.toml', 'exceptions.toml', 'mutants.baseline.json'):
        if not (PROFILE / name).is_file():
            raise RuntimeError(f'missing strict-ai/{name}')
    audit = json.loads(output('titania-check', 'policy-audit', '--emit', 'json'))
    if audit['active_exception_count'] or json.loads((PROFILE / 'mutants.baseline.json').read_text())['entries']:
        raise RuntimeError('strict gate does not admit policy exceptions or surviving mutants')
    return audit['policy_digest']


def moon(task):
    run('moon', 'run', f'aws-inventory:titania-{task}')


def native_check(scope, report, digest):
    env = os.environ.copy()
    env.pop('TITANIA_MOON_TIMEOUT_SECS', None)
    env.pop('TITANIA_MOON_BIN', None)
    try:
        run('titania-check', 'check', '--scope', scope, '--emit', 'json', '--out', report, env=env)
    except subprocess.CalledProcessError:
        if report.is_file():
            rejected = OUT / f'{scope}-rejected.json'
            report.replace(rejected)
            print(f'Rejection report: {rejected}', file=sys.stderr)
        raise
    run('titania-check', 'verify-receipt', report, '--expect-policy-digest', digest)
    receipt = json.loads(report.read_text())['receipt']
    if receipt['scope'] != scope.title():
        raise RuntimeError('receipt scope does not match requested gate')
    return receipt


def check(scope):
    OUT.mkdir(parents=True, exist_ok=True)
    with (OUT / 'gate.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        receipt = OUT / f'{scope}-verified.json'
        receipt.unlink(missing_ok=True)
        doctor(scope)
        digest = policy_digest()
        if scope == 'release':
            moon('strict')
        if scope != 'edit':
            run('moon', 'run', 'aws-inventory:tiger')
        with tempfile.TemporaryDirectory(dir=OUT) as temp:
            report = Path(temp) / 'report.json'
            first = native_check(scope, report, digest)
            if scope == 'release':
                for task in ('formal', 'kani', 'mutants'):
                    moon(task)
            current = json.loads(output('titania-check', 'aggregate', '--scope', scope, '--emit', 'json'))
            if policy_digest() != digest or current['receipt'] != first:
                raise RuntimeError('inputs or verification evidence changed during the gate')
            report.replace(receipt)
        print(f'Passed {scope}: {receipt}')


def push_scope(records, head):
    scope = None
    for record in records:
        _, oid, ref, _ = record.split()
        if oid == '0' * len(head) or ref == 'refs/dolt/data':
            continue
        if len(oid) != len(head) or not all(c in '0123456789abcdef' for c in oid):
            raise RuntimeError('invalid pre-push object ID')
        if output('git', 'rev-parse', '--verify', oid + '^{commit}') != head:
            raise RuntimeError('check out the exact commit being pushed first')
        if ref == 'refs/heads/main' or ref.startswith('refs/tags/'):
            scope = 'release'
        elif scope is None:
            scope = 'prepush'
    return scope


def require_clean(head):
    if output('git', 'rev-parse', 'HEAD') != head or output(
        'git', 'status', '--porcelain', '--untracked-files=normal', '--ignore-submodules=none'
    ):
        raise RuntimeError('push requires a clean checkout of the exact outgoing revision')


def pre_push():
    head = output('git', 'rev-parse', 'HEAD')
    scope = push_scope(sys.stdin, head)
    if scope:
        require_clean(head)
        check(scope)
        require_clean(head)


def main():
    parser = argparse.ArgumentParser(prog='titania')
    parser.add_argument('--all', action='store_true', help='enforce the complete release gate')
    commands = parser.add_subparsers(dest='command')
    for name in ('doctor', 'check'):
        commands.add_parser(name).add_argument('--scope', choices=('edit', 'prepush', 'release'), default='release')
    commands.add_parser('extended').add_argument('lane', choices=('kani', 'mutants'))
    commands.add_parser('hook')
    args = parser.parse_args()
    if args.all == bool(args.command):
        parser.error('choose --all or a single command')
    os.chdir(output('git', 'rev-parse', '--show-toplevel'))
    if not Path('scripts/titania/gate.py').is_file():
        raise RuntimeError('this command requires an inventory checkout')
    if args.command == 'doctor':
        doctor(args.scope)
    elif args.command == 'extended':
        extended(args.lane)
    elif args.command == 'hook':
        pre_push()
    else:
        check('release' if args.all else args.scope)


if __name__ == '__main__':
    try:
        main()
    except (OSError, RuntimeError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f'Titania rejected: {error}')
