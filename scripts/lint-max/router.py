import argparse
import json
import os
import shlex
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def packages():
    metadata = json.loads(output('cargo', 'metadata', '--locked', '--no-deps', '--format-version', '1'))
    names = {p['id']: p['name'] for p in metadata['packages']}
    return sorted(names[key] for key in metadata['workspace_members'])


def jobs(name):
    return {
        'fmt': ['cargo', 'fmt', '-p', name, '--', '--check'],
        'clippy': ['scripts/lint-max/clippy-max.sh', '-p', name],
        'test': ['cargo', 'test', '--locked', '-p', name, '--all-features'],
    }


def audit(name, revision, catalog, target):
    with TemporaryDirectory(dir=target, prefix=f'audit-{name}-') as directory:
        tree = Path(directory) / 'source'
        env = dict(os.environ, CARGO_TARGET_DIR=str(Path(directory) / 'build'))
        git = ['git', 'worktree']
        subprocess.run([*git, 'add', '--quiet', '--detach', tree, revision], cwd=ROOT, check=True)
        try:
            (tree / 'catalog').symlink_to(catalog, target_is_directory=True)
            sandbox = ['bwrap', '--die-with-parent', '--bind', '/', '/', '--dev', '/dev', '--ro-bind', catalog, catalog, '--']
            failed = False
            for kind, command in jobs(name).items():
                print(f'{name} {kind}: {shlex.join(command)}', flush=True)
                result = subprocess.run([*sandbox, *command], cwd=tree, env=env)
                print(f'{name} {kind}: exit {result.returncode}', flush=True)
                failed |= result.returncode != 0
            return failed
        finally:
            subprocess.run([*git, 'remove', '--force', tree], cwd=ROOT, check=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description='Audit committed HEAD in detached worktrees. Requires bubblewrap.')
    parser.add_argument('-j', '--jobs', type=int, default=2, help='maximum packages in parallel')
    parser.add_argument('--dry-run', action='store_true')
    args = parser.parse_args(argv)
    if args.jobs < 1:
        parser.error('--jobs must be positive')
    try:
        revision = output('git', 'rev-parse', 'HEAD')
        names = packages()
        if not names:
            parser.error('no workspace packages found')
        if args.dry_run:
            for name in names:
                for kind, command in jobs(name).items():
                    print(f'{name} {kind}: {shlex.join(command)}')
            return 0
        common = Path(output('git', 'rev-parse', '--path-format=absolute', '--git-common-dir'))
        catalog = (common.parent / 'catalog').resolve(strict=True)
        if not catalog.is_dir():
            parser.error(f'not a catalog directory: {catalog}')
        target = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target')).resolve()
        target.mkdir(parents=True, exist_ok=True)
        failed = []
        with ThreadPoolExecutor(max_workers=min(args.jobs, len(names))) as pool:
            tasks = {name: pool.submit(audit, name, revision, catalog, target) for name in names}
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
