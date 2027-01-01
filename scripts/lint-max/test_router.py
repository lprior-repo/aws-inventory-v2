import io
import os
import sys
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import router


class RouterTests(unittest.TestCase):
    def test_workspace_dry_run(self):
        out = io.StringIO()
        with redirect_stdout(out), patch.object(router, 'audit') as audit:
            self.assertEqual(router.main(['--dry-run']), 0)
        audit.assert_not_called()
        names = router.packages()
        self.assertIn('aws-inventory', names)
        lines = out.getvalue().splitlines()
        self.assertEqual(len(lines), 3 * len(names))
        for name in names:
            self.assertIn(f'{name} fmt: cargo fmt -p {name} -- --check', lines)
            self.assertIn(f'{name} clippy: scripts/lint-max/clippy-max.sh -p {name}', lines)
            self.assertIn(f'{name} test: cargo test --locked -p {name} --all-features', lines)

    def test_detached_execution_and_cleanup(self):
        with TemporaryDirectory(dir=router.ROOT) as directory:
            root = Path(directory)
            with patch.object(router, 'ROOT', root), patch.dict(os.environ, CARGO_TARGET_DIR=str(root / 'target')):
                router.output('git', 'init', '-q')
                router.output('git', '-c', 'user.email=test@example.org', '-c', 'user.name=test',
                              'commit', '--allow-empty', '-qm', 'fixture')
                (root / 'catalog').mkdir()
                models = '.local/aws-models'
                router.output('git', 'clone', '-q', '.', models)
                pin = router.output('git', 'rev-parse', 'HEAD')
                router.output('git', 'update-index', '--add', '--cacheinfo', f'160000,{pin},{models}')
                router.output('git', '-c', 'user.email=test@example.org', '-c', 'user.name=test',
                              'commit', '-qm', 'pin models')
                with patch.object(router, 'packages', return_value=['catalog-tool']), patch.object(
                    router, 'jobs', return_value={'test': ['test', '-d', f'{models}/.git']}
                ):
                    self.assertEqual(router.main([]), 0)
                    with patch.object(router, 'output', side_effect=[pin, 'wrong']):
                        with self.assertRaises(OSError):
                            router.model_mount(root, 'HEAD', root)
                before = router.output('git', 'worktree', 'list', '--porcelain')
                commands = {
                    'fmt': ['git', 'rev-parse', '--verify', 'HEAD'],
                    'clippy': [sys.executable, '-c', 'raise SystemExit(7)'],
                    'test': ['sh', '-ec', 'test "$(git branch --show-current)" = "" && '
                             'test -L catalog && ! touch catalog/probe && '
                             'echo "$CARGO_TARGET_DIR" >> ../../results'],
                }
                with patch.object(router, 'packages', return_value=['one', 'two']), patch.object(router, 'jobs', return_value=commands):
                    self.assertEqual(router.main(['-j', '2']), 1)
                    commands['clippy'] = ['true']
                    self.assertEqual(router.main(['-j', '1']), 0)
                self.assertEqual(router.output('git', 'worktree', 'list', '--porcelain'), before)
                self.assertFalse((root / 'catalog/probe').exists())
                results = root / 'target/results'
                self.assertEqual(len(set(results.read_text().splitlines())), 4)
                self.assertEqual(len(list(results.parent.glob('audit-logs-*/one.test.log'))), 2)
                self.assertFalse(list(results.parent.glob('audit-one-*')))
                self.assertFalse(list(results.parent.glob('audit-two-*')))

    def test_select_one_job(self):
        out = io.StringIO()
        with redirect_stdout(out), patch.object(router, 'packages', return_value=['one', 'two']):
            self.assertEqual(router.main(['--dry-run', '-p', 'two', '--only', 'clippy']), 0)
        self.assertEqual(out.getvalue().splitlines(), ['two clippy: scripts/lint-max/clippy-max.sh -p two'])

    def test_lint_sweep_includes_root_without_running_tests(self):
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(router.main(['--dry-run', '--only', 'fmt', '--only', 'standard',
                                          '--only', 'clippy']), 0)
        self.assertIn('aws-inventory standard: cargo clippy --locked -p aws-inventory ', out.getvalue())
        self.assertNotIn(' test: ', out.getvalue())

    def test_discovery_failure(self):
        with patch.object(router, 'packages', side_effect=OSError('no cargo')):
            self.assertEqual(router.main([]), 2)


if __name__ == '__main__':
    unittest.main()
