# fastpath: generated AWS decoders that write PGCOPY directly

A prototype of the "generate per-operation decoders from the Smithy models and
write PostgreSQL binary COPY tuples straight from the response bytes" path for
JSON **and** XML AWS protocols, with tokio and io_uring transports, benchmarked
head-to-head against the official Rust SDK.

```
Smithy JSON AST ──codegen (build.rs)──▶ per-operation Rust:
   encode_body()  request bytes (JSON or form-encoded query) into a reused buffer
   decode_page()  response bytes ──single pass──▶ PGCOPY tuples (+ next token)
   COLUMNS / create_table()
```

Operations generated today (from the pinned `aws/api-models-aws` models):
Resource Explorer `ListViews`, `ListResources` (restJson1), IAM `ListRoles`
(awsQuery), EC2 `DescribeInstances` (ec2Query). Adding an operation is one line
in `fastpath/build.rs`.

## What is in here

| crate | role |
|---|---|
| `codegen` | Smithy JSON AST → Rust for restJson1, awsJson1.0/1.1, awsQuery and ec2Query paginated list operations. Scalars map to native PG types. Nested JSON is stored as `jsonb` by slicing raw response bytes; nested XML is transcoded to JSON in the same pass by generated per-shape functions (60 for EC2 `DescribeInstances`). |
| `fastpath` | Runtime the generated code calls: JSON cursor (AVX2 64-byte block scanner with simdjson's escape/in-string masks), XML cursor (AVX2 `<`/`&` windows, known-length close-tag jumps), speculative member matching (learned element order, one fixed-width compare per member), wild-copy PGCOPY writer, SigV4 with cached key and pre-hashed constant prefixes, keep-alive HTTP/1.1 over TCP or rustls/aws-lc-rs, and an io_uring driver (`uring.rs`). Every SIMD path is runtime-dispatched with a portable fallback. |
| `fixtures`, `mockserver` | Deterministic paginated responses (JSON and pretty-printed XML: escapes, entities, empty elements, missing members, nested lists, surrogate pairs; EC2 instances are ~9 KB of XML each, like real ones) served over HTTP and HTTPS. |
| `bench` | JSON head-to-head (generated vs SDK), correctness dump, tokio and io_uring runners. |
| `sdkxml` | XML head-to-head against `aws-sdk-iam` and `aws-sdk-ec2`, in one binary so both clients share build settings. |

## Correctness

* `bench sigv4`: signatures are byte-identical to the official `aws-sigv4` crate.
* `scripts/verify.sh` (28 cases, all passing): both clients follow every continuation token over HTTP and HTTPS.
  * JSON: ListViews COPY streams are byte-identical; ListViews and ListResources rows at 1/16/100/1000 items per page load into PostgreSQL and `EXCEPT ALL` in both directions returns 0 rows (jsonb compares semantically).
  * XML: every role and every EC2 instance is projected from the generated `jsonb` with SQL — scalars, entity-decoded text, empty elements, timestamps, tags, security groups, all private IPs across NICs, EBS volume ids, NIC attachment times, product codes — and compared with `EXCEPT ALL` against the same values read from the SDK's typed structs: 0 differences.
* Unit tests cover JSON and XML scanning at every 64-byte alignment (AVX2 and portable must agree), entities, comments, attributes, timestamps and the request writers.

## Results

2 vCPU Firecracker VM (Xeon @ 2.1 GHz, AVX-512, SHA-NI). Client pinned to core
0, mock server to core 1. Reproduce: `FASTPATH_MODELS=<api-models-aws>/models ./scripts/verify.sh && ./scripts/bench.sh`.

The SDK baseline gets a **free pass on nested XML data**: it pays for full typed
deserialization (its real cost) but writes only scalar columns, leaving nested
columns NULL, so the XML speedups below understate the gap.

### Client CPU per request, in-process (no network), best of rounds

| case | protocol | generated | official SDK | speedup | generated throughput |
|---|---|---|---|---|---|
| ListViews ×1 | restJson1 | 0.96 µs | 29.2 µs | **30×** | 1,042,753 req/s/core |
| ListViews ×16 | restJson1 | 1.18 µs | 33.3 µs | **28×** | 850,340 req/s/core |
| ListResources ×1 | restJson1 | 1.18 µs | 33.9 µs | **29×** | 844,595 req/s/core |
| ListResources ×16 | restJson1 | 3.40 µs | 85.0 µs | **25×** | 294,031 req/s/core |
| ListResources ×100 | restJson1 | 15.36 µs | 326.4 µs | **21×** | 65,096 req/s/core |
| ListRoles ×16 | awsQuery (XML) | 7.76 µs | 159.7 µs | **21×** | 128,833 req/s/core (2.2 GB/s) |
| ListRoles ×100 | awsQuery (XML) | 44.05 µs | 772.6 µs | **18×** | 22,703 req/s/core (2.3 GB/s) |
| DescribeInstances ×16 | ec2Query (XML) | 87.61 µs | 1998.2 µs | **23×** | 11,414 req/s/core (2.6 GB/s) |

### End-to-end loopback HTTP, concurrency 16, one client core (best of rounds)

| case | client | req/s | CPU µs/req (user+sys) | p50 | p99 | timed requests |
|---|---|---|---|---|---|---|
| ListViews ×16 | generated, tokio | 142,086 | 7.0 (2.6+4.4) | 114 µs | 210 µs | 120,000 |
| ListViews ×16 | generated, io_uring | 146,131 | 6.6 (2.0+4.5) | 105 µs | 216 µs | 120,000 |
| ListViews ×16 | SDK | 11,718 | 85.2 (67.7+17.4) | 1382 µs | 2196 µs | 15,000 |
| ListResources ×16 | generated, tokio | 58,989 | 16.5 (6.7+9.8) | 292 µs | 499 µs | 120,000 |
| ListResources ×16 | generated, io_uring | 94,500 | 10.5 (3.5+7.0) | 163 µs | 247 µs | 120,000 |
| ListResources ×16 | SDK | 6,444 | 154.6 (140.2+14.4) | 2568 µs | 3662 µs | 15,000 |
| ListResources ×100 | generated, tokio | 23,296 | 42.7 (25.3+17.4) | 702 µs | 1159 µs | 120,000 |
| ListResources ×100 | generated, io_uring | 34,503 | 28.4 (17.6+10.8) | 442 µs | 853 µs | 120,000 |
| ListResources ×100 | SDK | 2,083 | 475.8 (438.4+37.4) | 7806 µs | 15694 µs | 15,000 |
| ListRoles ×16 | generated, tokio | 35,576 | 27.6 (14.8+12.8) | 456 µs | 703 µs | 60,000 |
| ListRoles ×16 | generated, io_uring | 59,185 | 16.8 (11.0+5.8) | 267 µs | 354 µs | 60,000 |
| ListRoles ×16 | SDK | 4,558 | 218.7 (207.0+11.8) | 3683 µs | 4298 µs | 6,000 |
| DescribeInstances ×16 | generated, tokio | 6,375 | 156.2 (110.3+45.9) | 2617 µs | 3375 µs | 12,000 |
| DescribeInstances ×16 | generated, io_uring | 6,260 | 158.6 (126.5+32.2) | 2571 µs | 3033 µs | 12,000 |
| DescribeInstances ×16 | SDK | 419 | 2314.9 (2219.4+95.5) | 39302 µs | 57951 µs | 1,500 |

### End-to-end loopback HTTPS (rustls/aws-lc-rs), concurrency 16, one client core (best of rounds)

| case | client | req/s | CPU µs/req (user+sys) | p50 | p99 | timed requests |
|---|---|---|---|---|---|---|
| ListViews ×16 | generated, tokio | 103,680 | 9.2 (4.1+5.2) | 145 µs | 355 µs | 120,000 |
| ListViews ×16 | generated, io_uring | 106,800 | 8.3 (3.2+5.1) | 131 µs | 428 µs | 120,000 |
| ListViews ×16 | SDK | 12,177 | 82.1 (70.1+12.0) | 1351 µs | 1892 µs | 15,000 |
| ListResources ×16 | generated, tokio | 58,507 | 17.0 (8.5+8.6) | 271 µs | 440 µs | 120,000 |
| ListResources ×16 | generated, io_uring | 79,992 | 12.3 (6.4+5.9) | 192 µs | 312 µs | 120,000 |
| ListResources ×16 | SDK | 5,966 | 164.6 (143.3+21.3) | 2692 µs | 4533 µs | 15,000 |
| ListResources ×100 | generated, tokio | 16,841 | 57.9 (36.7+21.2) | 939 µs | 1848 µs | 120,000 |
| ListResources ×100 | generated, io_uring | 21,250 | 45.9 (33.4+12.5) | 655 µs | 1363 µs | 120,000 |
| ListResources ×100 | SDK | 1,980 | 501.5 (472.0+29.5) | 8286 µs | 13095 µs | 15,000 |
| ListRoles ×16 | generated, tokio | 29,917 | 33.0 (17.8+15.2) | 580 µs | 761 µs | 60,000 |
| ListRoles ×16 | generated, io_uring | 48,376 | 20.5 (15.0+5.5) | 322 µs | 482 µs | 60,000 |
| ListRoles ×16 | SDK | 4,274 | 233.8 (217.8+16.0) | 3918 µs | 4661 µs | 6,000 |
| DescribeInstances ×16 | generated, tokio | 4,967 | 200.9 (146.8+54.0) | 3363 µs | 4251 µs | 12,000 |
| DescribeInstances ×16 | generated, io_uring | 5,416 | 183.9 (148.9+35.0) | 2856 µs | 3902 µs | 12,000 |
| DescribeInstances ×16 | SDK | 444 | 2252.6 (2196.8+55.8) | 38144 µs | 40959 µs | 1,500 |

## Platforms (measured on real hardware)

`.github/workflows/fastpath-platforms.yml` builds and runs everything on GitHub
runners and posts the full tables to the PR. SIMD backends: AVX2 on x86_64
(runtime-detected), NEON on aarch64; `FASTPATH_SIMD=0` forces the portable
scanner. On every machine `tests/equivalence.rs` confirms SIMD and portable
output are byte-identical on all 64 fixture pages (JSON + XML).

| | Linux x86_64 (AMD EPYC 9V74, 4 vCPU) | Linux arm64 (Neoverse-N2, 4 vCPU) | macOS arm64 (Apple M1 virtual, 3 vCPU) |
|---|---|---|---|
| SIMD backend | AVX2 | NEON | NEON |
| Decode ListResources ×1000 (JSON) | 2.70 GB/s (2.46× portable) | 1.58 GB/s (1.37×) | 2.14 GB/s (1.98×) |
| Decode DescribeInstances ×16 (XML) | 2.82 GB/s (2.89×) | 2.57 GB/s (2.49×) | 2.60 GB/s (1.92×) |
| Encode + SigV4 + framing | 0.93 µs | 0.71 µs | 0.64 µs |
| Client CPU, ListViews ×16, generated vs SDK | 1.29 vs 32.6 µs (25×) | 1.12 vs 30.3 µs (27×) | 0.96 vs 23.6 µs (25×) |
| E2E ListViews ×16 HTTPS, generated | 76k req/s tokio, 87k io_uring | 105k tokio, 120k io_uring | 130k tokio (no io_uring on macOS) |
| E2E ListViews ×16 HTTPS, SDK | 10.5k req/s | 9.2k req/s | 23.4k req/s |

Shared-tenant CI VMs with different CPUs, client and mock server on the same
machine and unpinned: compare ratios within a column more than across columns.
The NEON JSON path is the weakest spot (1.4–2.0× over portable vs 2.4× for
AVX2): building four 64-bit masks per block costs more on NEON, which has no
movemask instruction.

## Where the time goes now (generated path)

* JSON decode: ~150–165 ns/row on ListResources (≈2.7–3.0 GB/s in, PGCOPY out); structural scan ~10 GB/s.
* XML decode: ≈2.2–2.5 GB/s including the XML→JSON transcode of every nested member (EC2 `DescribeInstances`, 225 KB page with 24 instances, ≈95–100 µs).
* Request: encode ≈45 ns, encode+SigV4+framing ≈1.0 µs (about ten mandatory SHA-256 blocks at SHA-NI speed).
* tokio transport: one `writev` + one `recvfrom` per request. io_uring: ≈0.13–0.2 `io_uring_enter` per request (≈5–8 requests per syscall), registered file descriptors.
* The SDK spends ~60% of its CPU in `aws-sigv4` (re-deriving the signing key on every request, RustCrypto SHA-256).

## Findings worth knowing

* **Build flags change the SDK by 4–5×.** With any `-C target-feature`/`target-cpu=native` flag, `sha2` 0.11 (used by `aws-sigv4`) got 4–5× slower here (SDK in-process 43 µs → 190–245 µs). Everything is built with default flags; the fast path picks AVX2 at runtime.
* **Intrinsics only inline inside `#[target_feature]` functions.** The first XML version spent 73% of its time calling `_mm256_cmpeq_epi8` & co. as real functions because the transcoders were ordinary functions. The generator now emits two copies of every transcoder (portable, and AVX2 under `#[target_feature]`) and dispatches once per page: EC2 decode went 250 µs → ~100 µs.
* **io_uring + TLS pays one extra copy.** With rustls' buffered API, ciphertext received by io_uring must be copied into rustls (`read_tls`), whereas tokio-rustls reads the socket straight into rustls' buffer. On 225 KB EC2 pages that copy roughly cancels the syscall savings (one single run lost by ~9%, the best-of-3 matrix above won by ~8%: within this VM's noise). rustls 0.23's unbuffered API does not help: `next_record` still copies plaintext into an internal queue (upstream TODO). kTLS removes the copy entirely.
* `aws-sdk-ec2` needs more than 7 GB of RAM to compile at `opt-level=3`; the `sdk` Cargo profile (thin LTO, 16 codegen units) plus a temporary swap file was needed here.

## Not done, and why

* **kTLS** (kernel decrypts into the io_uring receive buffer, zero user-space crypto copies): this VM's kernel has no `tls` ULP (`/proc/sys/net/ipv4/tcp_available_ulp` lists only `mptcp`), so it cannot be tested here. On a stock distro kernel: rustls handshake, `dangerous_extract_secrets`, `setsockopt(TCP_ULP, "tls")` + `TLS_TX`/`TLS_RX` (e.g. via the `ktls` crate), then the plain-HTTP io_uring path.
* **HTTP/2**: no documentation found that the EC2/IAM API endpoints negotiate h2 (the SDK uses HTTP/1.1 for them), and io_uring already amortizes ~5–8 requests per syscall, which is most of what multiplexing would save locally.
* **restXml** (S3, Route 53, CloudFront) and nested pagination paths are not generated yet.
* Responses must carry `Content-Length` (chunked is rejected, not mishandled).
* Loopback mock, not live AWS. Against real endpoints each request costs 50–300 ms of round trip, so per-request CPU is not what limits a single-account sweep; it sets how many requests one core can keep in flight.
