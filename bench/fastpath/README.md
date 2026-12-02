# fastpath: generated AWS list decoders that write PGCOPY directly

A prototype of the "generate per-operation decoders from the Smithy models and
write PostgreSQL binary COPY tuples straight from the response bytes" path,
benchmarked head-to-head against the official Rust SDK.

```
Smithy JSON AST ──codegen (build.rs)──▶ per-operation Rust:
   encode_body()  request bytes into a reused buffer
   decode_page()  response bytes ──single pass──▶ PGCOPY tuples (+ next token)
   COLUMNS / create_table()
```

## What is in here

| crate | role |
|---|---|
| `codegen` | Smithy JSON AST → Rust. JSON protocols (restJson1, awsJson1.0/1.1), paginated list operations. Scalars map to native PG types; nested data (structures, lists, documents) becomes `jsonb` by slicing raw response bytes. |
| `fastpath` | Runtime the generated code calls: JSON cursor (AVX2 64-byte block scanner with simdjson's escape/in-string masks, runtime-dispatched, SWAR fallback), PGCOPY writer, SigV4, keep-alive HTTP/1.1 over TCP or rustls/aws-lc-rs TLS. |
| `fixtures`, `mockserver` | Deterministic paginated Resource Explorer responses (escapes, missing members, empty lists, nested documents, surrogate pairs) served over HTTP and HTTPS. |
| `bench` | Official SDK client + adapter to identical rows; correctness check; benchmarks. |

## Correctness

* `bench sigv4`: signatures are byte-identical to the official `aws-sigv4` crate.
* `scripts/verify.sh`: both clients follow every continuation token for
  ListViews and ListResources at 1/16/100/1000 items per page, over HTTP and
  HTTPS. ListViews COPY streams are byte-identical; all rows are loaded into
  PostgreSQL and `EXCEPT ALL` in both directions returns 0 differing rows
  (jsonb compares semantically; the SDK re-serializes documents in a different key order).
* Unit tests cover unescaping, block-boundary escapes at every alignment
  (AVX2 vs portable must agree), timestamps, and the request string writer.

## Results

2 vCPU Firecracker VM (Xeon @ 2.1 GHz, AVX-512, SHA-NI). Client pinned to core
0, mock server to core 1. Default rustflags for both clients (see note below).
Reproduce with `FASTPATH_MODELS=<api-models-aws>/models ./scripts/bench.sh`.

### Client CPU per request, in-process (no network), best of rounds

| case | generated | official SDK | speedup | generated req/s/core |
|---|---|---|---|---|
| ListViews ×1 | 1.10 µs | 34.5 µs | **31×** | 912,409 |
| ListViews ×16 | 1.35 µs | 39.0 µs | **29×** | 739,098 |
| ListResources ×1 | 1.37 µs | 40.9 µs | **30×** | 730,994 |
| ListResources ×16 | 3.90 µs | 104.4 µs | **27×** | 256,279 |
| ListResources ×100 | 17.50 µs | 382.9 µs | **22×** | 57,149 |

### End-to-end loopback HTTP, concurrency 16, 1 client core (best of rounds)

| case | client | req/s | CPU µs/req (user+sys) | p50 | p99 | timed requests |
|---|---|---|---|---|---|---|
| ListViews ×16 | generated | 137,167 | 7.1 (3.0+4.1) | 114 µs | 232 µs | 120,000 |
| ListViews ×16 | SDK | 11,990 | 83.0 (69.5+13.6) | 1379 µs | 2047 µs | 15,000 |
| ListResources ×16 | generated | 56,909 | 17.2 (7.8+9.4) | 302 µs | 431 µs | 120,000 |
| ListResources ×16 | SDK | 5,815 | 169.1 (144.2+24.9) | 2786 µs | 4356 µs | 15,000 |
| ListResources ×100 | generated | 24,186 | 41.1 (24.9+16.2) | 683 µs | 1047 µs | 120,000 |
| ListResources ×100 | SDK | 1,897 | 525.2 (502.7+22.4) | 8601 µs | 14747 µs | 15,000 |

### End-to-end loopback HTTPS (rustls/aws-lc-rs), concurrency 16, 1 client core (best of rounds)

| case | client | req/s | CPU µs/req (user+sys) | p50 | p99 | timed requests |
|---|---|---|---|---|---|---|
| ListViews ×16 | generated | 110,348 | 8.9 (3.6+5.2) | 148 µs | 221 µs | 120,000 |
| ListViews ×16 | SDK | 11,677 | 85.2 (64.5+20.7) | 1420 µs | 1950 µs | 15,000 |
| ListResources ×16 | generated | 46,410 | 21.0 (11.5+9.5) | 369 µs | 567 µs | 120,000 |
| ListResources ×16 | SDK | 5,732 | 171.8 (158.4+13.4) | 2845 µs | 4241 µs | 15,000 |
| ListResources ×100 | generated | 18,429 | 53.6 (38.0+15.7) | 893 µs | 1322 µs | 120,000 |
| ListResources ×100 | SDK | 1,753 | 566.4 (538.9+27.6) | 9297 µs | 14888 µs | 15,000 |

## Where the time goes now (generated path)

* Decode: ~150–165 ns/row on ListResources (≈2.7–3.0 GB/s of JSON in, PGCOPY out), structural scan ~10 GB/s.
* Request: encode 45 ns, encode+SigV4+framing ~1.0 µs (about ten mandatory SHA-256 blocks at SHA-NI speed; constant canonical/string-to-sign prefixes are pre-hashed).
* Per request on loopback: exactly one `writev` + one `recvfrom`; `epoll_wait` is amortized across connections. For small pages, kernel TCP time is now the largest cost.
* The SDK spends ~60% of its CPU in `aws-sigv4` (re-deriving the signing key every request, RustCrypto SHA-256).

## Notes and limits

* **Build flags matter for the SDK:** with any `-C target-feature`/`target-cpu=native`
  flag, `sha2` 0.11 (used by `aws-sigv4`) got 4–5× slower here (SDK in-process 43 µs → 190–245 µs).
  All numbers above use default flags; the fast path selects AVX2 at runtime instead.
* Only JSON-protocol services are generated so far. XML protocols (EC2, IAM, S3, RDS,
  CloudFormation, …) need an XML scanner in the same style.
* Responses must carry `Content-Length` (chunked is rejected, not mishandled).
* Loopback mock, not live AWS. Against real endpoints a request costs 50–300 ms of
  round trip, so per-request CPU is not what limits a single-account sweep; it sets the
  ceiling for how many requests one core can keep in flight.

## Further headroom (not done)

* rustls unbuffered API to decrypt in place into the read buffer (removes a memmove + per-record frees, ~10% on large pages).
* io_uring with batched submission across connections; kTLS.
* HTTP/2 multiplexing where AWS endpoints support it.
