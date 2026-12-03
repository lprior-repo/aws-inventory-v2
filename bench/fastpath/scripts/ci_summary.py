#!/usr/bin/env python3
"""Turn the CI benchmark JSON lines into markdown tables (best of rounds)."""
import collections, json, os, sys

def rows(path):
    return [json.loads(l) for l in open(path)] if os.path.exists(path) else []

out = []
plat = rows("platform.jsonl")
if plat:
    out += ["", "**Decode, same machine: SIMD backend vs portable scanner** (µs per page, best of 7)", "",
            "| operation | page | SIMD backend | SIMD | portable | SIMD speedup | SIMD GB/s |", "|---|---|---|---|---|---|---|"]
    for r in plat:
        if "simd_us" in r:
            out.append(f"| {r['op']} ×{r['items']} | {r['page_bytes']/1024:.0f} KB | {r['simd']} | {r['simd_us']:.1f} | {r['portable_us']:.1f} | **{r['simd_speedup']:.2f}×** | {r['simd_gbps']:.2f} |")
    for r in plat:
        if r.get("op") == "encode+sign+frame":
            out += ["", f"Request encode + SigV4 + framing: **{r['ns']/1000:.2f} µs**"]

cpu = collections.defaultdict(list)
for r in rows("cpu.jsonl"):
    cpu[(r["op"], r["items"], r["client"])].append(r["ns_per_req"])
if cpu:
    out += ["", "**Client CPU per request, in-process, generated vs official SDK** (best of 3)", "",
            "| case | generated | SDK | speedup |", "|---|---|---|---|"]
    for (op, n) in sorted({(k[0], k[1]) for k in cpu}):
        f, s = min(cpu[(op, n, "fast")]), min(cpu[(op, n, "sdk")])
        out.append(f"| {op} ×{n} | {f/1000:.2f} µs | {s/1000:.1f} µs | **{s/f:.0f}×** |")

e2e = collections.defaultdict(list)
for r in rows("e2e.jsonl"):
    io = "io_uring" if r.get("io") == "uring" else "tokio"
    e2e[(r["tls"], r["op"], r["items"], r["client"], io)].append(r)
if e2e:
    out += ["", "**End-to-end loopback, 16 connections, client + mock server on this machine** (best of 3)", "",
            "| transport | case | client | req/s | client CPU µs/req (user+sys) | p50 | p99 |", "|---|---|---|---|---|---|---|"]
    for k in sorted(e2e, key=lambda k: (k[0], k[1], k[2], k[3] != "fast", k[4])):
        b = max(e2e[k], key=lambda r: r["req_per_s"])
        name = "generated" if k[3] == "fast" else "SDK"
        out.append(f"| {'HTTPS' if k[0] else 'HTTP'} | {k[1]} ×{k[2]} | {name} ({k[4]}) | {b['req_per_s']:,.0f} | {b['cpu_us_per_req']:.1f} ({b['user_us_per_req']:.1f}+{b['sys_us_per_req']:.1f}) | {b['p50_us']:.0f} µs | {b['p99_us']:.0f} µs |")
print("\n".join(out))
