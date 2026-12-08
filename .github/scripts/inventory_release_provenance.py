"""Inspect a trusted exact-main push; no artifact download or rebuild."""
import datetime as dt
import json
import os
import re
import urllib.parse
import urllib.request

REPO = "lprior-repo/aws-inventory-v2"
WORKFLOW = "windows-inventory.yml"
PARITY = "Verify native release receipts"
PLATFORMS = {"linux-x64", "macos-arm64", "windows-x64"}
ACTIVE = {"queued", "requested", "pending", "waiting", "in_progress"}
PACKAGE_RETENTION = dt.timedelta(days=1)


def assess(get, sha, now):
    query = urllib.parse.urlencode(
        {"event": "push", "branch": "main", "head_sha": sha, "per_page": 100}
    )
    runs = get(f"actions/workflows/{WORKFLOW}/runs?{query}")["workflow_runs"]
    expected = {
        f"{prefix}-{platform}-{sha}"
        for platform in PLATFORMS
        for prefix in ("aws-inventory", "inventory-receipt")
    }
    active = False
    unavailable = None
    invalid_artifacts = False
    reason = "No trusted native push run exists for this SHA."
    for run in runs:
        run_id = run.get("id")
        if (
            type(run_id) is not int or run_id <= 0
            or run.get("event") != "push" or run.get("head_branch") != "main"
            or run.get("head_sha") != sha
            or run.get("repository", {}).get("full_name") != REPO
            or run.get("head_repository", {}).get("full_name") != REPO
        ):
            continue
        if run.get("status") in ACTIVE:
            active = True
            continue
        if run.get("status") != "completed" or run.get("conclusion") != "success":
            reason = "A native push ended without passing."
            continue
        jobs = get(f"actions/runs/{run_id}/jobs?filter=latest&per_page=100")["jobs"]
        parity = [j for j in jobs if j.get("name") == PARITY]
        if (
            len(parity) != 1
            or parity[0].get("status") != "completed"
            or parity[0].get("conclusion") != "success"
        ):
            reason = "The native push has no successful three-platform receipt rollup."
            continue
        artifacts = get(f"actions/runs/{run_id}/artifacts?per_page=100")["artifacts"]
        selected = [a for a in artifacts if a.get("name") in expected]
        if len(selected) == len(expected) and {a["name"] for a in selected} == expected:
            states = {artifact_state(a, now) for a in selected}
            if states == {"current"}:
                return "verified", f"Trusted push run {run_id} passed; all six unexpired release artifacts are present."
            if "malformed" not in states:
                unavailable = (
                    "artifacts_expired",
                    f"Trusted push run {run_id} passed, but its package set has expired. No current package provenance was attested.",
                )
                continue
        completed = timestamp(parity[0].get("completed_at"))
        if not selected and completed is not None and now >= completed + PACKAGE_RETENTION:
            unavailable = (
                "verified_build_artifacts_unavailable",
                f"Trusted push run {run_id} passed, but no package metadata remains after the one-day retention window. No current package provenance was attested.",
            )
            continue
        invalid_artifacts = True
        reason = "The trusted push lacks six valid, unexpired package and receipt artifacts."
    if active:
        return "pending", "The exact-main native push is still running. Release provenance remains unresolved."
    if unavailable is not None and not invalid_artifacts:
        return unavailable
    return "unresolved", reason


def timestamp(value):
    try:
        parsed = dt.datetime.fromisoformat(value)
    except (ValueError, TypeError):
        return None
    return parsed if parsed.tzinfo is not None else None


def artifact_state(artifact, now):
    digest = artifact.get("digest")
    size = artifact.get("size_in_bytes")
    expired = artifact.get("expired")
    expiry = timestamp(artifact.get("expires_at"))
    if (
        type(expired) is not bool or type(size) is not int or size <= 0
        or not isinstance(digest, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", digest)
        or expiry is None
    ):
        return "malformed"
    if expired or expiry <= now:
        return "expired"
    return "current"


def main():
    sha = os.environ["GITHUB_SHA"]
    if (
        os.environ["GITHUB_REPOSITORY"] != REPO
        or os.environ["GITHUB_REF"] != "refs/heads/main"
        or not re.fullmatch(r"[0-9a-f]{40}", sha)
    ):
        raise SystemExit("Expected an exact commit of the owner repository's main branch.")
    token = os.environ["GH_TOKEN"]

    def get(path):
        url = f"https://api.github.com/repos/{REPO}/{path}"
        headers = {
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": "2022-11-28",
        }
        with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=15) as result:
            return json.load(result)

    current = get("git/ref/heads/main")["object"]["sha"]
    if current != sha:
        state, detail = "superseded", "Main advanced after this check was scheduled. No release provenance was attested."
    else:
        state, detail = assess(get, sha, dt.datetime.now(dt.timezone.utc))
        if get("git/ref/heads/main")["object"]["sha"] != sha:
            state, detail = "superseded", "Main advanced during the check. No release provenance was attested."
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
        summary.write(f"## Hourly release provenance: {state}\n\nCommit: `{sha}`\n\n{detail}\n\n")
        summary.write("This checks existing GitHub provenance, not a fresh native build or artifact byte verification.\n")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        output.write(f"state={state}\n")
    print(detail)


if __name__ == "__main__":
    main()
