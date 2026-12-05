import json
import os
import statistics
import subprocess
import tempfile
import time
from pathlib import Path


BASE, HEAD, MOCK, MODELS = map(Path, os.sys.argv[1:])


def accepted(endpoint, cert):
    return json.loads(
        subprocess.check_output(["curl", "-fsS", "--cacert", cert, f"https://{endpoint}/__stats"])
    )["connections"]


def sweep(binary, path, endpoint, cert, cap, reuse=False):
    env = os.environ.copy()
    env.update(AWS_ACCESS_KEY_ID="AKIDEXAMPLE", AWS_SECRET_ACCESS_KEY="local-fixture-not-real")
    for key in ("AWS_SESSION_TOKEN", "AWS_PROFILE", "AWS_DEFAULT_PROFILE"):
        env.pop(key, None)
    before = accepted(endpoint, cert)
    report = path.with_suffix(".json")
    memory = path.with_suffix(".rss")
    reuse_args = ["--reuse-connections"] if reuse else []
    with path.open("wb") as output:
        start = time.perf_counter()
        process = subprocess.run(
            [
                "/usr/bin/time", "-f", "%M", "-o", memory,
                binary, "--no-db", "--endpoint-override", f"https://{endpoint}",
                "--ca-file", cert, "--json-report", report, "--regions",
                "us-east-1,us-east-2,us-west-1,us-west-2", "--services", "ec2",
                "--max-connections", str(cap), "--deadline-secs", "100", *reuse_args,
            ],
            stdout=output,
            stderr=subprocess.STDOUT,
            env=env,
            timeout=110,
        )
        wall = (time.perf_counter() - start) * 1000
    assert process.returncode == 0, path.read_text()
    after = accepted(endpoint, cert)
    receipt = json.loads(report.read_text())
    totals = receipt["totals"]
    assert receipt["status"] == "complete" and totals["failed"] == totals["retries"] == 0, receipt
    return (
        wall, after - before - 1, int(memory.read_text().strip()),
        (totals["requests"], totals["rows"]),
    )


def main():
    for accept_ms in (0, 35):
        with tempfile.TemporaryDirectory(prefix="paired-sweep.") as path:
            root = Path(path)
            cert = root / "mock.pem"
            with subprocess.Popen(
                [
                    MOCK, "synth", "--models", MODELS, "--listen", "127.0.0.1:0",
                    "--cert-out", cert, "--resources", "10000", "--seed", "22",
                    "--regions-count", "4", "--accept-delay-ms", str(accept_ms),
                    "--latency-ms", "10", "--jitter-ms", "0", "--warm",
                ],
                stdout=subprocess.PIPE,
                text=True,
            ) as mock:
                try:
                    endpoint = mock.stdout.readline().strip().removeprefix("listening ")
                    assert endpoint.startswith("127.0.0.1:"), endpoint
                    for cap in (4, 16, 256):
                        pairs = {"base": [], "head": []}
                        for count in range(7):
                            order = ("base", "head") if count % 2 == 0 else ("head", "base")
                            for arm in order:
                                pairs[arm].append(
                                    sweep(
                                        BASE if arm == "base" else HEAD,
                                        root / f"{cap}-{count}-{arm}.txt", endpoint, cert, cap,
                                        reuse=arm == "head",
                                    )
                                )
                        assert len({x[3] for arm in pairs.values() for x in arm}) == 1
                        for i, name in enumerate(("wall ms", "accepted sockets", "peak RSS KiB")):
                            before, after = ([round(x[i], 2) for x in pairs[arm]] for arm in ("base", "head"))
                            print(
                                f"accept delay {accept_ms} ms cap {cap} {name}: "
                                f"{before} -> {after}; medians {statistics.median(before)} -> {statistics.median(after)}",
                                flush=True,
                            )
                        if accept_ms == 35 and cap == 4:
                            off = sweep(HEAD, root / "default-off.txt", endpoint, cert, cap)
                            assert off[1] == statistics.median([run[1] for run in pairs["base"]])
                            assert off[3] == pairs["base"][0][3]
                            print(f"Disabled flag accepts {off[1]} sockets, matching the baseline.", flush=True)
                finally:
                    mock.terminate()
                    mock.wait(timeout=10)


if __name__ == "__main__":
    main()
