import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import gate


class PushScope(unittest.TestCase):
    head = 'a' * 40
    zero = '0' * 40

    def record(self, ref, oid=head):
        return f'HEAD {oid} {ref} {self.zero}\n'

    def test_only_deletions_and_beads_are_exempt(self):
        refs = [self.record('refs/heads/old', self.zero), self.record('refs/dolt/data')]
        self.assertIsNone(gate.push_scope(refs, self.head))

    def test_strongest_destination_wins(self):
        branch = self.record('refs/heads/topic')
        with patch.object(gate, 'output', return_value=self.head):
            self.assertEqual(gate.push_scope([branch], self.head), 'prepush')
            for ref in ['refs/heads/main', 'refs/tags/v1']:
                self.assertEqual(gate.push_scope([self.record(ref), branch], self.head), 'release')

    def test_other_revisions_and_invalid_records_are_refused(self):
        with patch.object(gate, 'output', return_value='b' * 40):
            for line in [self.record('refs/heads/main'), 'missing fields', self.record('refs/tags/a', 'oops')]:
                with self.assertRaises((RuntimeError, ValueError)):
                    gate.push_scope([line], self.head)


class Evidence(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.out = Path(root.name)
        self.enterContext(patch.object(gate, 'OUT', self.out))

    def test_standard_gate_uses_native_engine_and_its_limits(self):
        report = self.out / 'report.json'
        report.write_text('{"receipt":{"scope":"Release"}}')
        overrides = {'TITANIA_MOON_BIN': 'other', 'TITANIA_MOON_TIMEOUT_SECS': '7200'}
        with patch.dict(gate.os.environ, overrides), patch.object(gate, 'run') as run:
            gate.native_check('release', report, 'digest')
        check, verify = run.call_args_list
        self.assertEqual(check.args[:2], ('titania-check', 'check'))
        self.assertEqual(verify.args[:2], ('titania-check', 'verify-receipt'))
        self.assertFalse(overrides.keys() & check.kwargs['env'].keys())

    def test_skipped_and_stale_proofs_cannot_pass(self):
        path = self.out / 'extended/kani.json'
        path.parent.mkdir()
        path.write_text('{"lane":"Kani","outcome":{"Clean":{}}}')
        with patch.object(gate, 'run'):
            with self.assertRaises(FileNotFoundError):
                gate.extended('kani')
        def skip(*args):
            if args[0] == 'titania-extended':
                path.write_text('{"lane":"Kani","outcome":{"Skipped":{}}}')
        with patch.object(gate, 'run', side_effect=skip):
            with self.assertRaises(RuntimeError):
                gate.extended('kani')

    def test_only_the_matching_scope_is_accepted(self):
        report = self.out / 'report.json'
        report.write_text('{"receipt":{"scope":"Edit"}}')
        with patch.object(gate, 'run'):
            with self.assertRaises(RuntimeError):
                gate.native_check('release', report, 'digest')

    def test_release_needs_all_supplemental_checks_and_stable_inputs(self):
        receipt = {'scope': 'Release', 'source_digest': 'before'}
        def native(scope, path, digest):
            path.write_text(json.dumps({'receipt': receipt}))
            return receipt
        self.enterContext(patch.object(gate, 'doctor'))
        self.enterContext(patch.object(gate, 'policy_digest', return_value='digest'))
        self.enterContext(patch.object(gate, 'native_check', side_effect=native))
        self.enterContext(patch.object(gate, 'run'))
        result = self.enterContext(patch.object(gate, 'output', return_value=json.dumps({'receipt': receipt})))
        tasks = self.enterContext(patch.object(gate, 'moon'))
        verified = self.out / 'release-verified.json'
        gate.check('release')
        self.assertEqual([call.args[0] for call in tasks.call_args_list], ['strict', 'formal', 'kani', 'mutants'])
        self.assertTrue(verified.exists())
        result.return_value = '{"receipt":{"source_digest":"after"}}'
        with self.assertRaises(RuntimeError):
            gate.check('release')
        self.assertFalse(verified.exists())
        tasks.side_effect = subprocess.CalledProcessError(1, 'moon')
        with self.assertRaises(subprocess.CalledProcessError):
            gate.check('release')
        self.assertFalse(verified.exists())


if __name__ == '__main__':
    unittest.main()
