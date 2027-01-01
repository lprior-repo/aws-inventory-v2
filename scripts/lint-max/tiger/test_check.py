import io
import json
import unittest
from contextlib import redirect_stderr

from check import ROOT, check, collect, counts


def diagnostic(path, rule='too_many_lines', primary=True):
    span = {'file_name': str(path), 'is_primary': primary, 'line_start': 8, 'column_start': 2}
    return json.dumps({'reason': 'compiler-message', 'message': {
        'level': 'warning', 'code': {'code': 'clippy::' + rule}, 'spans': [span],
    }})


def finish(success=True):
    return json.dumps({'reason': 'build-finished', 'success': success})


class TigerGate(unittest.TestCase):
    def test_duplicate_targets_have_one_site(self):
        sites = collect([diagnostic('crates/core/src/../src/lib.rs'),
                         diagnostic(ROOT / 'crates/core/src/lib.rs'),
                         diagnostic('src/main.rs', primary=False),
                         diagnostic(ROOT.parent / 'external.rs'), finish()])
        self.assertEqual(sites, [('core', 'too_many_lines', 'crates/core/src/lib.rs', 8, 2)])

    def test_effects_only_apply_to_core(self):
        sites = collect([diagnostic(path, rule)
                         for path in ('src/main.rs', 'crates/core/src/lib.rs', 'crates/core/tests/t.rs')
                         for rule in ('disallowed_methods', 'disallowed_types', 'unrelated')]
                        + [finish()])
        self.assertEqual(counts(sites), {'core': {'disallowed_methods': 1, 'disallowed_types': 1}})

    def test_failed_or_truncated_cargo_is_not_clean(self):
        for stream in ([], [diagnostic('src/main.rs')], [finish(False)]):
            with self.assertRaises(RuntimeError):
                collect(stream)

    def test_new_rules_and_packages_default_to_zero(self):
        sites = collect([diagnostic('src/main.rs'), finish()])
        self.assertEqual(check(sites, {'root': {'too_many_lines': 1}}), 0)
        for budget in ({}, {'core': {'too_many_lines': 2}}, {'root': {'shadow_same': 1}}):
            with redirect_stderr(io.StringIO()) as log:
                self.assertEqual(check(sites, budget), 1)
                self.assertIn('src/main.rs:8:2: too_many_lines', log.getvalue())


if __name__ == '__main__':
    unittest.main()
