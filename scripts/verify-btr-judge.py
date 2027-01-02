#!/usr/bin/env python3
"""Live BTR acceptance: ten probes, two independent local LLM judges, 10/10 required.

Probes (one point each, judged as JSON booleans):
  route       `billion-token-router --route` exits 0 and reports GPU cards
  status      `--status` exits 0 and lists at least one AA-scored deal
  metrics     `--metrics` exits 0 and carries a spend ledger
  check       `--check` exits 0 for a deal whose provider key is present;
              deals annotated `needs KEY` are skipped (optional credential),
              and at least one credentialed deal must verify
  cap         every `--metrics` plan quote is inside the cap that `--status`
              itself advertises on its header line (no hardcoded constant)
  5090 slots  `--route` reports the 5090 card with its 16-slot capacity
  3090 slots  `--route` reports the 3090 card with its 4-slot capacity
  5090        streaming completion pinned to /gpu/5090 replies READY
  3090        streaming completion pinned to /gpu/3090 replies READY
  auto        streaming completion through the default `auto` route replies READY

Exit status is 0 only when every probe is true and both judges return score 10
with an empty failed list. Evidence is written next to this script's output
directory so a failed run can be audited.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

ROUTER = os.environ.get("BTR_BIN", "billion-token-router")
ROUTER_PORT = int(os.environ.get("BTR_PORT", "11400"))
JUDGE_PORTS = [int(p) for p in os.environ.get("BTR_JUDGE_PORTS", "11000,11001").split(",") if p]
OUT = Path(os.environ.get("BTR_JUDGE_OUT", Path(__file__).resolve().parent / "btr-judge-out"))
CAPACITY = {"5090": 16, "3090": 4}
HEADER_CAP = re.compile(r"≤ \$(\d+(?:\.\d+)?) / 1M output")
DEAL = re.compile(r"^\$\S+\s+(\S+/\S+)\s+AA\b.*$", re.M)
NEEDS = re.compile(r"needs ([A-Z0-9_]+)")
RETRY_STATUS = {429, 500, 502, 503, 504}
ATTEMPTS = int(os.environ.get("BTR_ATTEMPTS", "8"))
BACKOFF = float(os.environ.get("BTR_BACKOFF", "5"))
CARD_WAIT = float(os.environ.get("BTR_CARD_WAIT", "900"))
CARD_POLL = float(os.environ.get("BTR_CARD_POLL", "15"))


def log(message: str) -> None:
    print(message, flush=True)


def cli(*args: str) -> subprocess.CompletedProcess[str]:
    result = subprocess.run(
        [ROUTER, *args], capture_output=True, text=True, timeout=300, check=False
    )
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / (args[0][2:].replace("/", "_") + ".txt")).write_text(result.stdout + result.stderr)
    return result


def api(port: int, path: str, payload: dict | None = None) -> tuple[int, object]:
    data = None if payload is None else json.dumps(payload).encode()
    request = urllib.request.Request(
        f"http://127.0.0.1:{port}{path}",
        data=data,
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(request, timeout=300) as response:
        body = response.read().decode()
        try:
            return response.status, json.loads(body)
        except ValueError:
            return response.status, body


def api_retry(port: int, path: str, payload: dict | None, what: str) -> tuple[int, object] | None:
    for attempt in range(1, ATTEMPTS + 1):
        try:
            return api(port, path, payload)
        except urllib.error.HTTPError as error:
            if error.code not in RETRY_STATUS:
                raise
            log(f"{what}: HTTP {error.code}, attempt {attempt}/{ATTEMPTS}")
        except (urllib.error.URLError, TimeoutError) as error:
            log(f"{what}: {error}, attempt {attempt}/{ATTEMPTS}")
        if attempt < ATTEMPTS:
            time.sleep(BACKOFF * attempt)
    return None


def advertised_cap(status: str) -> float | None:
    match = HEADER_CAP.search(status)
    return float(match.group(1)) if match else None


def key_present(name: str) -> bool:
    return bool(os.environ.get(name, "").strip())


def deals(status: str) -> list[tuple[str, str | None]]:
    found = []
    for line in status.splitlines():
        match = DEAL.match(line)
        if not match:
            continue
        needs = NEEDS.search(line)
        found.append((match.group(1), needs.group(1) if needs else None))
    return found


def card_free(card: str) -> bool:
    """Read the router's own card snapshot; card 0 is the 5090, card 1 the 3090."""
    index = {"5090": 0, "3090": 1}.get(card)
    if index is None:
        return True
    try:
        _, report = api(ROUTER_PORT, "/status.json")
        card_state = report["cards"][index]
    except Exception as error:  # noqa: BLE001 - reported per probe
        log(f"{card}: card snapshot unavailable: {error}")
        return False
    down = card_state.get("down_until", 0)
    busy = card_state.get("busy", 0)
    now_ms = int(time.time() * 1000)
    free = down <= now_ms and busy < CAPACITY[card]
    if not free:
        log(f"{card}: router reports busy {busy}/{CAPACITY[card]} down_until {down}; waiting")
    return free


def ready_when_free(card: str) -> bool:
    deadline = time.monotonic() + CARD_WAIT
    while time.monotonic() < deadline:
        if card_free(card):
            if stream_ready(card):
                return True
        else:
            time.sleep(CARD_POLL)
    log(f"{card}: card never became free within {CARD_WAIT}s")
    return False


def stream_ready(card: str) -> bool:
    path = ("/gpu/" + card if card != "auto" else "") + "/v1/chat/completions"
    payload = {
        "model": "local" if card != "auto" else "auto",
        "messages": [{"role": "user", "content": "Reply with the single word READY"}],
        "max_tokens": 384,
        "reasoning_effort": "none",
        "stream": True,
        "temperature": 0,
    }
    answer = api_retry(ROUTER_PORT, path, payload, card)
    if answer is None:
        log(f"{card}: no response after {ATTEMPTS} attempts")
        return False
    status, body = answer
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"{card}.json").write_text(json.dumps([status, body]))
    if not isinstance(body, str):
        log(f"{card}: expected an SSE stream, got HTTP {status}")
        return False
    chunks = [
        json.loads(line[5:])
        for line in body.splitlines()
        if line.startswith("data:") and line[5:].strip().startswith("{")
    ]
    text = "".join(
        choice.get("delta", {}).get("content") or ""
        for chunk in chunks
        for choice in chunk.get("choices", [])
    )
    log(f"{card}: HTTP {status} content={text[:60]!r}")
    return status == 200 and "READY" in text.upper()


def judge(port: int, facts: dict[str, bool]) -> dict:
    listing = api_retry(port, "/v1/models", None, f"judge {port} models")
    if listing is None:
        return {}
    _, catalog = listing
    model = catalog["data"][0]["id"]
    prompt = (
        "Judge ten independent live BTR acceptance probes. Each boolean true earns one "
        "point, false earns zero. List failed keys exactly. Return only JSON with integer "
        "score out of 10 and failed array. Evidence: " + json.dumps(facts)
    )
    answer = api_retry(
        port,
        "/v1/chat/completions",
        {
            "model": model,
            "messages": [{"role": "user", "content": prompt}],
            "temperature": 0,
            "max_tokens": 300,
            "stream": False,
            "chat_template_kwargs": {"enable_thinking": False},
        },
        f"judge {port}",
    )
    if answer is None:
        return {}
    _, body = answer
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"judge-{port}.json").write_text(json.dumps(body))
    content = body["choices"][0]["message"]["content"]
    log(f"judge {port} ({model}): {content[:200]}")
    try:
        verdict = json.loads(content)
    except ValueError:
        start, end = content.find("{"), content.rfind("}")
        verdict = json.loads(content[start : end + 1]) if start >= 0 and end > start else {}
    return verdict


def main() -> int:
    route = cli("--route")
    status = cli("--status")
    metrics = cli("--metrics")
    report = json.loads(metrics.stdout)
    cap = advertised_cap(status.stdout)
    listed = deals(status.stdout)
    if cap is None:
        log("status: no advertised cap on the header line")
    if not listed:
        log("status: no AA-scored deals listed")

    check_ok = False
    checked = []
    for selector, needed in listed:
        if needed and not key_present(needed):
            log(f"check: skipping {selector}, optional {needed} is not set")
            continue
        result = subprocess.run(
            [ROUTER, "--check", selector],
            capture_output=True,
            text=True,
            timeout=300,
            check=False,
        )
        log(f"check {selector}: exit {result.returncode} {result.stderr.strip()[-120:]}")
        (OUT / ("check-" + selector.replace("/", "_") + ".txt")).write_text(
            result.stdout + result.stderr
        )
        checked.append(selector)
        check_ok = check_ok or result.returncode == 0
    if not checked:
        log("check: no credentialed deal available to verify")

    plan = report.get("plan") or []
    cap_ok = cap is not None and bool(plan) and all(
        quote["output"] <= round(cap * 1_000_000) for quote in plan
    )
    for quote in plan:
        log(f"cap: {quote['model']} output {quote['output']} <= {round(cap * 1_000_000) if cap else '?'}")

    facts = {
        "route": route.returncode == 0 and "RTX" in route.stdout,
        "status": status.returncode == 0 and bool(listed),
        "metrics": metrics.returncode == 0 and "ledger" in report,
        "check": check_ok,
        "cap": cap_ok,
    }
    for card, slots in CAPACITY.items():
        facts[f"{card} slots"] = bool(
            re.search(rf"RTX {card}: [0-9]+/{slots} busy", route.stdout)
        )
    for card in ["3090", "5090", "auto"]:
        facts[card] = ready_when_free(card)

    log("facts: " + json.dumps(facts))
    (OUT / "facts.json").write_text(json.dumps(facts, indent=1))

    verdicts = [judge(port, facts) for port in JUDGE_PORTS]
    direct = sum(1 for value in facts.values() if value)
    log(f"direct evidence {direct} of {len(facts)}")
    scores = [v.get("score") for v in verdicts]
    log(f"judge scores: {scores}")
    clean = all(
        v.get("score") == len(facts) and not v.get("failed") for v in verdicts
    )
    return 0 if direct == len(facts) and len(verdicts) == len(JUDGE_PORTS) and clean else 1


if __name__ == "__main__":
    sys.exit(main())
