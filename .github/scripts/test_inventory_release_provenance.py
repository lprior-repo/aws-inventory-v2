import datetime as dt
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import inventory_release_provenance as verifier

NOW = dt.datetime(2026, 12, 7, tzinfo=dt.timezone.utc)
SHA = "a" * 40
RUN = {
    "id": 10,
    "head_branch": "main",
    "head_sha": SHA,
    "event": "push",
    "repository": {"full_name": verifier.REPO},
    "head_repository": {"full_name": verifier.REPO},
    "status": "completed",
    "conclusion": "success",
}
JOBS = [
    {"name": verifier.PARITY, "status": "completed", "conclusion": "success",
     "completed_at": "2026-12-06T18:00:00Z"}
]
OLD_JOBS = [dict(JOBS[0], completed_at="2026-12-05T18:00:00Z")]
ARTIFACTS = [
    {"name": f"{prefix}-{platform}-{SHA}", "size_in_bytes": 42,
     "digest": "sha256:" + "b" * 64, "expired": False,
     "expires_at": "2099-01-01T00:00:00Z"}
    for platform in sorted(verifier.PLATFORMS)
    for prefix in ("aws-inventory", "inventory-receipt")
]


class ProvenanceTests(unittest.TestCase):
    def fake(self, runs, jobs, artifacts):
        def get(path):
            if path.startswith("actions/workflows/"):
                self.assertIn("event=push", path)
                self.assertIn(f"head_sha={SHA}", path)
                return {"workflow_runs": runs}
            if path.startswith("actions/runs/10/jobs"):
                return {"jobs": jobs}
            if path.startswith("actions/runs/10/artifacts"):
                return {"artifacts": artifacts}
            self.fail(f"unexpected API request: {path}")
        return get

    def test_metadata_decisions(self):
        cases = [
            ("verified", [RUN], JOBS, ARTIFACTS, "verified"),
            ("failed", [dict(RUN, conclusion="failure")], JOBS, ARTIFACTS, "unresolved"),
            ("pending", [dict(RUN, status="in_progress")], JOBS, ARTIFACTS, "pending"),
            ("wrong sha", [dict(RUN, head_sha="c" * 40)], JOBS, ARTIFACTS, "unresolved"),
            ("fork", [dict(RUN, head_repository={"full_name": "fork/aws"})], JOBS, ARTIFACTS, "unresolved"),
            ("manual build", [dict(RUN, event="workflow_dispatch")], JOBS, ARTIFACTS, "unresolved"),
            ("missing", [RUN], JOBS, ARTIFACTS[:-1], "unresolved"),
            ("old partial", [RUN], OLD_JOBS, ARTIFACTS[:-1], "unresolved"),
            ("duplicate", [RUN], JOBS, ARTIFACTS[:-1] + ARTIFACTS[:1], "unresolved"),
            ("absent rollup", [RUN], [], ARTIFACTS, "unresolved"),
            ("expired", [RUN], JOBS, [dict(ARTIFACTS[0], expired=True)] + ARTIFACTS[1:], "artifacts_expired"),
            ("past expiry", [RUN], JOBS,
             [dict(ARTIFACTS[0], expires_at="2026-12-06T00:00:00Z")] + ARTIFACTS[1:], "artifacts_expired"),
            ("malformed digest", [RUN], OLD_JOBS, [dict(ARTIFACTS[0], digest=None)] + ARTIFACTS[1:], "unresolved"),
            ("missing new packages", [RUN], JOBS, [], "unresolved"),
            ("missing old packages", [RUN], OLD_JOBS, [], "verified_build_artifacts_unavailable"),
            ("undated rollup", [RUN], [dict(JOBS[0], completed_at=None)], [], "unresolved"),
        ]
        for label, runs, jobs, artifacts, want in cases:
            with self.subTest(label=label):
                self.assertEqual(verifier.assess(self.fake(runs, jobs, artifacts), SHA, NOW)[0], want)

    def test_entrypoint_and_head_race(self):
        for heads, want in [
            ([SHA, SHA], "verified"),
            (["c" * 40], "superseded"),
            ([SHA, "c" * 40], "superseded"),
        ]:
            with self.subTest(heads=heads), tempfile.TemporaryDirectory() as directory:
                iterator = iter(heads)

                def urlopen(req, timeout):
                    prefix = f"https://api.github.com/repos/{verifier.REPO}/"
                    self.assertTrue(req.full_url.startswith(prefix))
                    path = req.full_url.removeprefix(prefix)
                    data = (
                        {"object": {"sha": next(iterator)}} if path == "git/ref/heads/main"
                        else self.fake([RUN], JOBS, ARTIFACTS)(path)
                    )
                    return io.BytesIO(json.dumps(data).encode())

                env = dict(
                    GITHUB_SHA=SHA, GITHUB_REPOSITORY=verifier.REPO, GITHUB_REF="refs/heads/main",
                    GH_TOKEN="mock-not-a-secret", GITHUB_OUTPUT=directory + "/out",
                    GITHUB_STEP_SUMMARY=directory + "/summary",
                )
                with patch.dict(os.environ, env), patch.object(verifier.urllib.request, "urlopen", urlopen):
                    verifier.main()
                self.assertEqual(Path(env["GITHUB_OUTPUT"]).read_text(), f"state={want}\n")
                self.assertIn(f"provenance: {want}", Path(env["GITHUB_STEP_SUMMARY"]).read_text())


if __name__ == "__main__":
    unittest.main()
