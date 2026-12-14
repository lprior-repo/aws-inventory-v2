"""Offline checks for profiler parsers and diagnostic output."""
import contextlib
import io
from pathlib import Path
import unittest
from unittest.mock import patch
import samply_stacks

import call_trace
import cold_trace
import ec2_root_token_replay as token_replay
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

    def test_completed_call_and_retry(self):
        prefix = 'time TRACE inventory_timing: '
        timing = ' service="ec2" operation="DescribeRegions" region="us-east-1" elapsed_us=9 ok=true'
        rows = [
            prefix + 'kind="attempt" trace_id=4 attempt=1 start_us=2' + timing.replace('true', 'false'),
            prefix + 'kind="attempt" trace_id=4 attempt=2 start_us=12' + timing,
            prefix + 'kind="call" trace_id=4 attempts=2 start_us=1' + timing.replace('=9', '=22'),
            prefix + 'kind="page_commit" generation=1 rows=0 done=false start_us=26' + timing,
            'metrics api_attempts=2 store_commits=1',
        ]
        actual = call_trace.events(['ignore this unrelated log line', *rows])
        self.assertEqual([r['kind'] for r in actual], ['call', 'attempt', 'attempt', 'page_commit'])
        self.assertEqual(actual[-1]['done'], 'false')
        retry = call_trace.events([rows[0] + ' dropped=true', *rows[1:]])
        self.assertEqual([r['dropped'] for r in retry if r['kind'] == 'attempt'], ['true', 'false'])
        with self.assertRaisesRegex(ValueError, 'invalid dropped attempt'):
            call_trace.events([rows[0], rows[1] + ' dropped=true', *rows[2:]])
        self.assertEqual([r['class'] for r in actual if r['kind'] == 'attempt'], ['unclassified', 'ok'])
        classed = call_trace.events([rows[0] + ' class="throttled"', rows[1] + ' class="ok"',
                                     rows[2] + ' class="ok"', *rows[3:]])
        self.assertEqual([r['class'] for r in classed if r['kind'] != 'page_commit'], ['ok', 'throttled', 'ok'])
        with self.assertRaisesRegex(ValueError, 'class disagrees with ok'):
            call_trace.events([rows[0] + ' class="ok"', *rows[1:]])
        # Scheduler probes share the log but not the timing target.
        self.assertEqual(len(call_trace.events(['t TRACE inventory_sched: kind="claim" got=256', *rows])), 4)
        for broken in ([rows[0].replace('ec2', 'sts'), *rows[1:]], rows[1:], [rows[0], rows[0], *rows[2:]], rows[:-1], rows + [rows[2]],
                       [rows[0] + ' secret="hidden"', *rows[1:]]):
            with self.assertRaises(ValueError):
                call_trace.events(broken)

    def test_token_replay_verdicts(self):
        def chain(tokens, expires=False):
            """Three empty pages. `tokens` names the continuation of a page."""
            state = {'calls': 0, 'held': False}

            def call(region, token):
                state['calls'] += 1
                page = 0 if token is None else int(token.split(':')[1])
                if expires and state['held'] and token is not None:
                    raise RuntimeError('InvalidNextToken')
                following = tokens(page + 1, state['calls']) if page < 2 else None
                return {'ReplaceRootVolumeTasks': [], **({'NextToken': following} if following else {})}
            return call, state

        stable, _ = chain(lambda page, _: f'p:{page}')
        result = token_replay.study(stable, 'us-east-1', 1, sleep=lambda _: None)
        self.assertEqual((result['pages'], result['rows'], result['deterministic']), (3, 0, True))
        self.assertTrue(result['replay_now']['same'] and result['replay_after_hold']['same'])
        self.assertEqual(result['verdict'], 'parallel walk is sound here')
        self.assertNotIn('p:1', str(result))

        fresh, _ = chain(lambda page, calls: f'p:{page}:{calls}')
        result = token_replay.study(fresh, 'us-east-1', 0)
        self.assertFalse(result['deterministic'])
        self.assertEqual(result['verdict'], 'keep the serial walk')

        expiring, state = chain(lambda page, _: f'p:{page}', expires=True)
        result = token_replay.study(expiring, 'us-east-1', 1,
                                    sleep=lambda _: state.update(held=True))
        self.assertTrue(result['replay_now']['same'])
        self.assertEqual(len(result['replay_after_hold']['rejected']), 2)
        self.assertEqual(result['verdict'], 'keep the serial walk')

        with self.assertRaises(RuntimeError):
            token_replay.walk(lambda region, token: {'NextToken': 'loop'}, 'us-east-1')


if __name__ == '__main__':
    unittest.main()
