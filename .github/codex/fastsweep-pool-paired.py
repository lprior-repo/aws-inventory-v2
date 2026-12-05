import json
import os
import re
import statistics
import subprocess
import tempfile
import time
from pathlib import Path


BASE, HEAD, MOCK, MODELS = map(Path, os.sys.argv[1:])
SOCKET = re.compile(r"socket:\[(\d+)\]")


def sample(pid, port):
    try:
        root = Path("/proc") / str(pid)
        inodes = set()
        for fd in (root / "fd").iterdir():
            try:
                match = SOCKET.fullmatch(str(fd.readlink()))
            except FileNotFoundError:
                continue
            if match:
                inodes.add(match.group(1))
        connections = 0
        for filename in ("tcp", "tcp6"):
            for row in (root / "net" / filename).read_text().splitlines()[1:]:
                fields = row.split()
                if len(fields) > 9 and int(fields[2].rsplit(":", 1)[1], 16) == port and fields[9] in inodes:
                    connections += 1
        memory = next(
            int(line.split()[1])
            for line in (root / "status").read_text().splitlines()
            if line.startswith("VmRSS:")
        )
        return connections, memory
    except (FileNotFoundError, ProcessLookupError, StopIteration):
        return 0, 0


def accepted(endpoint, cert):
    return json.loads(
        subprocess.check_output(["curl", "-fsS", "--cacert", cert, f"https://{endpoint}/__stats"])
    )["connections"]


def sweep(binary, path, endpoint, cert, cap):
    env = os.environ.copy()
    env.update(AWS_ACCESS_KEY_ID="AKIDEXAMPLE", AWS_SECRET_ACCESS_KEY="local-fixture-not-real")
    for key in ("AWS_SESSION_TOKEN", "AWS_PROFILE", "AWS_DEFAULT_PROFILE"):
        env.pop(key, None)
    before = accepted(endpoint, cert)
    report = path.with_suffix(".json")
    port = int(endpoint.rsplit(":", 1)[1])
    with path.open("wb") as output:
        start = time.perf_counter()
        with subprocess.Popen(
            [
                binary, "--no-db", "--endpoint-override", f"https://{endpoint}",
                "--ca-file", cert, "--json-report", report, "--regions",
                "us-east-1,us-east-2,us-west-1,us-west-2", "--services", "ec2",
                "--max-connections", str(cap), "--deadline-secs", "100",
            ],
            stdout=output,
            stderr=subprocess.STDOUT,
            env=env,
        ) as process:
            peak_connections = peak_rss = 0
            while process.poll() is None:
                conns, rss = sample(process.pid, port)
                peak_connections = max(peak_connections, conns)
                peak_rss = max(peak_rss, rss)
                time.sleep(0.01)
            assert process.returncode == 0, path.read_text()
        wall = (time.perf_counter() - start) * 1000
    after = accepted(endpoint, cert)
    receipt = json.loads(report.read_text())
    totals = receipt["totals"]
    assert receipt["status"] == "complete" and totals["failed"] == totals["retries"] == 0, receipt
    assert peak_connections <= cap, (binary, cap, peak_connections)
    return (
        wall, after - before - 1, peak_connections, peak_rss,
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
                                    )
                                )
                        assert len({x[4] for arm in pairs.values() for x in arm}) == 1
                        for i, name in enumerate(("wall ms", "accepted sockets", "peak sockets", "peak RSS KiB")):
                            before, after = ([round(x[i], 2) for x in pairs[arm]] for arm in ("base", "head"))
                            print(
                                f"accept delay {accept_ms} ms cap {cap} {name}: "
                                f"{before} -> {after}; medians {statistics.median(before)} -> {statistics.median(after)}",
                                flush=True,
                            )
                finally:
                    mock.terminate()
                    mock.wait(timeout=10)


if __name__ == "__main__":
    main()
