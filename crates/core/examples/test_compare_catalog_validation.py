"""Evidence guard regressions: incomparable or insufficient samples must fail."""

import copy
import json
import tempfile
import unittest
from pathlib import Path

from compare_catalog_validation import compare, load


def records(duration=100, digest="a" * 64, samples=3):
    output = [{"catalog_bytes": 19_220_741, "catalog_sha256": digest,
               "file_io_excluded": True}]
    for sample in range(samples):
        output.extend([
            {"sample": sample, "phase": "service_validation", "elapsed_ns": duration,
             "services": 436, "shapes": 142_762},
            {"sample": sample, "phase": "runtime_catalog", "elapsed_ns": duration,
             "plans": 2231, "schemas": 1971, "relations": 527},
        ])
    return output


class EvidenceGuardTests(unittest.TestCase):
    def parsed(self, rows):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "samples.jsonl"
            path.write_text("".join(json.dumps(row) + "\n" for row in rows))
            return load(path)

    def checked(self, old, new):
        return compare(old, new, {"service_validation": 0.5, "runtime_catalog": 0.8})

    def test_declared_improvement_passes_and_unchanged_performance_fails(self):
        old = self.parsed(records())
        self.assertTrue(self.checked(old, self.parsed(records(25)))["passed"])
        self.assertFalse(self.checked(old, old)["passed"])

    def test_same_sized_different_catalog_is_not_comparable(self):
        with self.assertRaises(ValueError):
            self.checked(self.parsed(records()), self.parsed(records(25, "b" * 64)))

    def test_changed_semantic_counts_are_not_comparable(self):
        old = self.parsed(records())
        new = copy.deepcopy(old)
        new["phases"]["runtime_catalog"]["counts"]["plans"] = 2230
        with self.assertRaises(ValueError):
            self.checked(old, new)

    def test_insufficient_or_unbalanced_samples_are_rejected(self):
        with self.assertRaises(ValueError):
            self.parsed(records(samples=2))
        with self.assertRaises(ValueError):
            self.checked(self.parsed(records()), self.parsed(records(25, samples=4)))

    def test_inconsistent_input_or_output_within_one_mode_is_rejected(self):
        changed_input = records() + records(digest="b" * 64)
        with self.assertRaises(ValueError):
            self.parsed(changed_input)
        changed_output = records()
        changed_output[-1]["plans"] = 1
        with self.assertRaises(ValueError):
            self.parsed(changed_output)

    def test_missing_digest_and_invalid_timings_are_rejected(self):
        missing = records()
        del missing[0]["catalog_sha256"]
        with self.assertRaises(ValueError):
            self.parsed(missing)
        for duration in (0, -1, 1.5, True):
            with self.subTest(duration=duration), self.assertRaises(ValueError):
                self.parsed(records(duration))


if __name__ == "__main__":
    unittest.main()
