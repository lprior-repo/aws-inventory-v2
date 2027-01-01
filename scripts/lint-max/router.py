import argparse
import json
import os
import shlex
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory, mkdtemp

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_CHECKS = ('fmt', 'clippy', 'test')


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def packages():
    metadata = json.loads(output('cargo', 'metadata', '--locked', '--no-deps', '--format-version', '1'))
    names = {p['id']: p['name'] for p in metadata['packages']}
    return sorted(names[key] for key in metadata['workspace_members'])


def jobs(name):
    return {
        'fmt': ['cargo', 'fmt', '-p', name, '--', '--check'],
        'standard': ['cargo', 'clippy', '--locked', '-p', name, '--all-targets',
                     '--all-features', '--no-deps', '--', '-D', 'warnings'],
        'clippy': ['scripts/lint-max/clippy-max.sh', '-p', name],
        'test': ['cargo', 'test', '--locked', '-p', name, '--all-features'],
    }


def model_mount(main, revision, tree):
    relative = '.local/aws-models'
    models = (main / relative).resolve(strict=True)
    pin = output('git', 'rev-parse', f'{revision}:{relative}')
    if output('git', '-C', models, 'rev-parse', 'HEAD') != pin:
        raise OSError(f'{models} must be checked out at {pin}')
    mount = tree / relative
    if mount.is_dir():
        mount.rmdir()
    mount.symlink_to(models, target_is_directory=True)
    return ['--ro-bind', models, models]


def audit(name, commands, revision, main, catalog, target, logs, concurrency):
    with TemporaryDirectory(dir=target, prefix=f'audit-{name}-') as directory:
        tree = Path(directory) / 'source'
        env = dict(os.environ, CARGO_TARGET_DIR=str(Path(directory) / 'build'))
        env.setdefault('CARGO_BUILD_JOBS', str(max(1, (os.cpu_count() or 1) // concurrency)))
        git = ['git', 'worktree']
        subprocess.run([*git, 'add', '--quiet', '--detach', tree, revision], cwd=ROOT, check=True)
        try:
            (tree / 'catalog').symlink_to(catalog, target_is_directory=True)
            sandbox = ['bwrap', '--die-with-parent', '--bind', '/', '/', '--dev', '/dev', '--ro-bind', catalog, catalog]
            if 'test' in commands and name in {'catalog-tool', 'inventory-harness', 'inventory-sweep'}:
                sandbox.extend(model_mount(main, revision, tree))
            failed = False
            for kind, command in commands.items():
                print(f'{name} {kind}: {shlex.join(command)}', flush=True)
                with (logs / f'{name}.{kind}.log').open('xb') as log:
                    result = subprocess.run([*sandbox, '--', *command], cwd=tree, env=env,
                                            stdout=log, stderr=subprocess.STDOUT)
                print(f'{name} {kind}: exit {result.returncode}', flush=True)
                failed |= result.returncode != 0
            return failed
        finally:
            subprocess.run([*git, 'remove', '--force', tree], cwd=ROOT, check=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description='Audit committed HEAD in detached worktrees. Requires bubblewrap.')
    parser.add_argument('-j', '--jobs', type=int, default=2, help='maximum packages in parallel')
    parser.add_argument('--dry-run', action='store_true')
    parser.add_argument('-p', '--package', action='append', help='select a package (repeatable)')
    parser.add_argument('--only', action='append', choices=(*DEFAULT_CHECKS, 'standard'))
    args = parser.parse_args(argv)
    if args.jobs < 1:
        parser.error('--jobs must be positive')
    try:
        revision = output('git', 'rev-parse', 'HEAD')
        names = packages()
        if not names:
            parser.error('no workspace packages found')
        if args.package:
            unknown = set(args.package).difference(names)
            if unknown:
                parser.error(f'unknown packages: {sorted(unknown)}')
            names = sorted(set(args.package))
        checks = args.only or DEFAULT_CHECKS
        plan = {name: {k: v for k, v in jobs(name).items() if k in checks}
                for name in names}
        if args.dry_run:
            for name, commands in plan.items():
                for kind, command in commands.items():
                    print(f'{name} {kind}: {shlex.join(command)}')
            return 0
        common = Path(output('git', 'rev-parse', '--path-format=absolute', '--git-common-dir'))
        catalog = (common.parent / 'catalog').resolve(strict=True)
        if not catalog.is_dir():
            parser.error(f'not a catalog directory: {catalog}')
        target = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target')).resolve()
        target.mkdir(parents=True, exist_ok=True)
        logs = Path(mkdtemp(prefix='audit-logs-', dir=target))
        print(f'{revision} logs: {logs}', flush=True)
        failed = []
        concurrency = min(args.jobs, len(names))
        with ThreadPoolExecutor(max_workers=concurrency) as pool:
            tasks = {name: pool.submit(audit, name, commands, revision, common.parent,
                                       catalog, target, logs, concurrency) for name, commands in plan.items()}
            for name, task in tasks.items():
                try:
                    if task.result():
                        failed.append(name)
                except (OSError, subprocess.CalledProcessError) as error:
                    print(f'{name}: {error}', file=sys.stderr)
                    failed.append(name)
        if failed:
            print('Failed packages:', ', '.join(failed), file=sys.stderr)
        return int(bool(failed))
    except (OSError, subprocess.CalledProcessError, ValueError, KeyError) as error:
        print(f'router: {error}', file=sys.stderr)
        return 2


if __name__ == '__main__':
    sys.exit(main())
