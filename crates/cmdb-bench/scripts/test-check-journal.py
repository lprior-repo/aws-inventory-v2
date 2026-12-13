"""Exercise verifier rejection of missing, torn, reordered and corrupt records."""
import hashlib
import json
from pathlib import Path
import runpy
import tempfile
import unittest

check = runpy.run_path(str(Path(__file__).with_name("check-journal.py")))["check"]


class Journal(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        cases = [{"metadata": {"id": name}} for name in ("one", "two")]
        results = [{"entry": case, "status": "passed"} for case in cases]
        self.lines = [(json.dumps(r)+"\n").encode() for r in results]
        self.receipts = [f"[{i+1}/2] Passed {name} journal_sync_ns=12 journal_sha256={hashlib.sha256(line).hexdigest()}\n"
                         for i, (line, name) in enumerate(zip(self.lines, ("one", "two")))]
        (self.root/"manifest.json").write_text(json.dumps(dict(selected=2, cases=cases)))
        self.report = self.root/"report.json"
        self.report.write_text(json.dumps(dict(counts=dict(passed=2), results=results)))
        self.log = self.root/"sync.log"
        self.log.write_text("".join(self.receipts))
        self.journal = self.root/"results.jsonl"
        self.journal.write_bytes(b"".join(self.lines))

    def test_complete_and_interrupted(self):
        self.assertTrue(check(self.root)[0]["complete"])
        self.report.unlink()
        self.log.write_text(self.receipts[0])
        self.journal.write_bytes(self.lines[0]+self.lines[1][:9])
        result, _ = check(self.root)
        self.assertEqual(result["synced"], 1)
        self.assertEqual(result["unverified_lines"], 1)
        self.assertFalse(result["complete"])

    def test_missing_reordered_and_corrupt(self):
        for data in [self.lines[0], b"".join(reversed(self.lines)),
                     b"".join(self.lines).replace(b"passed", b"failed")]:
            self.journal.write_bytes(data)
            with self.assertRaises(ValueError):
                check(self.root)

    def test_pending_ownership_is_incomplete(self):
        ledger = self.root/"workers"/"0"/"db-names"
        ledger.parent.mkdir(parents=True)
        ledger.write_text("pending\tdatabase\n")
        self.assertFalse(check(self.root)[0]["complete"])


if __name__ == "__main__":
    unittest.main()
