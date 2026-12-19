"""Offline checks for the cold socket sampler."""
import unittest

import cold_trace


class ProfilingTests(unittest.TestCase):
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
