"""Offline checks for profiler parsers and diagnostic output."""
import contextlib
import io
from pathlib import Path
import unittest
from unittest.mock import patch
import samply_stacks

import cold_trace
import flamegraph


class ProfilingTests(unittest.TestCase):
    def test_perf_stacks_are_complete_and_grouped(self):
        sample = ('worker\n\t 7f0 leaf::h0123456789abcdef (/private/exe)\n'
                  '\t 89 root (int) (/private/exe)\n\n')
        summary, data = flamegraph.summarize((sample * 2 + 'worker\n  123 [unknown] (/private/libc.so)').splitlines())
        self.assertEqual(summary['samples'], 3)
        self.assertEqual(summary['unresolved'], 1)
        self.assertEqual(summary['headers'], 3)
        self.assertEqual(summary['malformed_frames'], 0)
        self.assertEqual(summary['top'][0], ('leaf', 2))
        self.assertEqual(data['names'], ['root (int)', 'leaf', '[unknown] libc.so'])
        self.assertEqual(data['paths'], [[2, [0, 1]], [1, [2]]])
        self.assertNotIn('/private', flamegraph.render(data))

    def test_invalid_sample_and_html_injection(self):
        with self.assertRaises(ValueError):
            flamegraph.summarize(['not a stack'])
        hostile = '</script><script>throw 42</script>'
        self.assertNotIn(hostile, flamegraph.render({'names': [hostile], 'paths': []}))

    def test_samply_keeps_leaf_direction_and_skips_private_objects(self):
        binary = Path(__file__).resolve()
        thread = {
            'samples': {'stack': [1, 1], 'length': 2},
            'stackTable': {'length': 2, 'frame': [0, 1], 'prefix': [None, 0]},
            'frameTable': {'length': 2, 'func': [0, 1], 'address': [8, 20]},
            'funcTable': {'length': 2, 'isJS': [False, False], 'resource': [0, 0]},
            'resourceTable': {'length': 1, 'lib': [0]},
        }
        profile = {'threads': [thread], 'libs': [{'path': str(binary)}, {'path': '/etc/hosts'}]}
        _, libraries, skipped = samply_stacks.allowed_libraries(profile, binary)
        self.assertEqual(skipped, 1)
        self.assertEqual(set(libraries), {0})
        output = io.StringIO()
        lookup = {(binary, 8): 'entry', (binary, 20): 'leaf'}
        with patch.object(samply_stacks, 'resolve_addresses', return_value=lookup), \
                contextlib.redirect_stdout(output), contextlib.redirect_stderr(io.StringIO()):
            samply_stacks.convert(profile, libraries)
        summary, data = flamegraph.summarize(output.getvalue().splitlines())
        self.assertEqual(summary['top'], [('leaf', 2)])
        self.assertEqual(data, {'names': ['entry', 'leaf'], 'paths': [[2, [0, 1]]]})
        self.assertNotIn(str(binary), output.getvalue())

    def test_syn_retries_count_max_per_cookie(self):
        seen = {}
        for n in (1, 1, 3, 2):
            cold_trace.sample_sockets('syn-sent', [f'timer:(on,930ms,{n}) sk:ca7'], seen)
        data = cold_trace.sample_sockets('syn-sent', ['timer:(on,2sec,4) sk:ab', 'sk:99'], seen)
        self.assertEqual(data, dict(current=2, retrying=1, missing=1, observed=2, summed_max=7))
        self.assertEqual(cold_trace.sample_sockets('established', ['sk:ab retrans:0/7'], {})['summed_max'], 7)
        self.assertEqual(cold_trace.sample_sockets('established', ['sk:ab'], {})['missing'], 1)


if __name__ == '__main__':
    unittest.main()
