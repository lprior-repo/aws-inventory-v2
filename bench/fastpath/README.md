# fastpath: generated AWS decoders that write PGCOPY directly

A prototype of the "generate per-operation decoders from the Smithy models and
write PostgreSQL binary COPY tuples straight from the response bytes" path for
JSON **and** XML AWS protocols, over a tokio transport, benchmarked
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
| `fastpath` | Runtime the generated code calls: JSON cursor (AVX2 64-byte block scanner with simdjson's escape/in-string masks), XML cursor (AVX2 `<`/`&` windows, known-length close-tag jumps), speculative member matching (learned element order, one fixed-width compare per member), wild-copy PGCOPY writer, SigV4 with cached key and pre-hashed constant prefixes, and keep-alive HTTP/1.1 on tokio over TCP or rustls/aws-lc-rs, with a time limit on every connect and round trip, size limits on head and body, and a reconnect when the server announces `Connection: close`. Every SIMD path is runtime-dispatched with a portable fallback. |
| `fixtures`, `mockserver` | Deterministic paginated responses (JSON and pretty-printed XML: escapes, entities, empty elements, missing members, nested lists, surrogate pairs; EC2 instances are ~9 KB of XML each, like real ones) served over HTTP and HTTPS. |
| `bench` | JSON head-to-head (generated vs SDK), correctness dump, and `bench live` against real AWS. |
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
| ListViews ×16 | SDK | 11,718 | 85.2 (67.7+17.4) | 1382 µs | 2196 µs | 15,000 |
| ListResources ×16 | generated, tokio | 58,989 | 16.5 (6.7+9.8) | 292 µs | 499 µs | 120,000 |
| ListResources ×16 | SDK | 6,444 | 154.6 (140.2+14.4) | 2568 µs | 3662 µs | 15,000 |
| ListResources ×100 | generated, tokio | 23,296 | 42.7 (25.3+17.4) | 702 µs | 1159 µs | 120,000 |
| ListResources ×100 | SDK | 2,083 | 475.8 (438.4+37.4) | 7806 µs | 15694 µs | 15,000 |
| ListRoles ×16 | generated, tokio | 35,576 | 27.6 (14.8+12.8) | 456 µs | 703 µs | 60,000 |
| ListRoles ×16 | SDK | 4,558 | 218.7 (207.0+11.8) | 3683 µs | 4298 µs | 6,000 |
| DescribeInstances ×16 | generated, tokio | 6,375 | 156.2 (110.3+45.9) | 2617 µs | 3375 µs | 12,000 |
| DescribeInstances ×16 | SDK | 419 | 2314.9 (2219.4+95.5) | 39302 µs | 57951 µs | 1,500 |

### End-to-end loopback HTTPS (rustls/aws-lc-rs), concurrency 16, one client core (best of rounds)

| case | client | req/s | CPU µs/req (user+sys) | p50 | p99 | timed requests |
|---|---|---|---|---|---|---|
| ListViews ×16 | generated, tokio | 103,680 | 9.2 (4.1+5.2) | 145 µs | 355 µs | 120,000 |
| ListViews ×16 | SDK | 12,177 | 82.1 (70.1+12.0) | 1351 µs | 1892 µs | 15,000 |
| ListResources ×16 | generated, tokio | 58,507 | 17.0 (8.5+8.6) | 271 µs | 440 µs | 120,000 |
| ListResources ×16 | SDK | 5,966 | 164.6 (143.3+21.3) | 2692 µs | 4533 µs | 15,000 |
| ListResources ×100 | generated, tokio | 16,841 | 57.9 (36.7+21.2) | 939 µs | 1848 µs | 120,000 |
| ListResources ×100 | SDK | 1,980 | 501.5 (472.0+29.5) | 8286 µs | 13095 µs | 15,000 |
| ListRoles ×16 | generated, tokio | 29,917 | 33.0 (17.8+15.2) | 580 µs | 761 µs | 60,000 |
| ListRoles ×16 | SDK | 4,274 | 233.8 (217.8+16.0) | 3918 µs | 4661 µs | 6,000 |
| DescribeInstances ×16 | generated, tokio | 4,967 | 200.9 (146.8+54.0) | 3363 µs | 4251 µs | 12,000 |
| DescribeInstances ×16 | SDK | 444 | 2252.6 (2196.8+55.8) | 38144 µs | 40959 µs | 1,500 |

## Real AWS (`bench live`)

```
bench live <views|resources|identity> <items> <connections> <pages-per-connection> [requests-per-second] [region]
```

Runs the generated path against real endpoints: real DNS, the system trust
store, SigV4 with the caller's credentials (`AWS_ACCESS_KEY_ID`,
`AWS_SECRET_ACCESS_KEY`, optional `AWS_SESSION_TOKEN`), read-only calls only.
Measured from one desktop against one account in us-east-1. No run below had a
transport error.

This command samples a fixed number of successful responses per connection.
If a paginated response has no continuation and samples remain, the next
request starts the listing again. The JSON report labels this as
`sampling_mode: fixed_responses` and `unique_coverage_verified: false`.
`rows` counts returned rows, including repeats. `first_page_attempts`
counts paginated requests prepared without a continuation, including starts,
restarts and retries. Neither the row count nor the digest proves coverage.

STS `GetCallerIdentity`, unpaced:

| connections | req/s | p50 | p99 | client CPU per request |
|---|---|---|---|---|
| 1 | 22–26 | 39–45 ms | | |
| 4 | 84–96 | | | |
| 8 | 176–179 | 43 ms | 52 ms | 15.5–16.3 µs |
| 16 | 334–380 | 42–45 ms | | |
| 32 | 710 | 43 ms | 54 ms | 9.0 µs |
| 64 | 1,418 | 42 ms | 55 ms | 11.9 µs |

The 32- and 64-connection rows are one run of 50 requests per connection each; the others are ranges over repeated runs.

Resource Explorer, historical paced samples on one connection (not complete listings):

| call | responses | returned rows, including repeats | p50 |
|---|---|---|---|
| ListViews | | | 54–57 ms |
| ListResources, 100 per page | 20 | 1,958 | 126–137 ms |
| ListResources, 1000 per page | 5 | 2,930 | 155–186 ms |

* **The round trip is the cost.** A request takes about 43 ms of waiting and 9–16 µs of client CPU, so throughput is connections ÷ round trip. It grew linearly up to 64 connections, the most measured here, with the round trip unchanged.
* AWS documents [5 requests/s for Search and 3 requests/s for non-Search Resource Explorer operations](https://docs.aws.amazon.com/resource-explorer/latest/userguide/quotas.html). These samples are ListViews and ListResources, not Search. The observed 429s at 4 requests/s were one workload observation, not a measured general limit.
* [ListResources does not return a continuation at `MaxResults=1000`](https://docs.aws.amazon.com/resource-explorer/latest/apireference/API_ListResources.html). Those five responses can repeat the same first page. Do not use the returned-row comparison as unique resources per second. A coverage benchmark must stop at the first terminal response and compare the same independently verified distinct ARN set, view, and filters.
* **STS closes every connection after 300 requests** (`Connection: close` on the 300th response). The transport reconnects: about 0.09 s per 300 requests, under 1% of the time.
* An io_uring transport was measured against the same endpoint (8 connections: 174–179 req/s, against 176–179 for tokio, at about 5% more CPU per request) and removed. Its last commit is `b0d597fa2`.
* Not measured: more than 64 connections, more than one account, or a run long enough to see idle connections dropped.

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
| E2E ListViews ×16 HTTPS, generated | 76k req/s | 105k req/s | 130k req/s |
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
* tokio transport: one `writev` + one `recvfrom` per request.
* The SDK spends ~60% of its CPU in `aws-sigv4` (re-deriving the signing key on every request, RustCrypto SHA-256).

## Findings worth knowing

* **Build flags change the SDK by 4–5×.** With any `-C target-feature`/`target-cpu=native` flag, `sha2` 0.11 (used by `aws-sigv4`) got 4–5× slower here (SDK in-process 43 µs → 190–245 µs). Everything is built with default flags; the fast path picks AVX2 at runtime.
* **Intrinsics only inline inside `#[target_feature]` functions.** The first XML version spent 73% of its time calling `_mm256_cmpeq_epi8` & co. as real functions because the transcoders were ordinary functions. The generator now emits two copies of every transcoder (portable, and AVX2 under `#[target_feature]`) and dispatches once per page: EC2 decode went 250 µs → ~100 µs.
* `aws-sdk-ec2` needs more than 7 GB of RAM to compile at `opt-level=3`; the `sdk` Cargo profile (thin LTO, 16 codegen units) plus a temporary swap file was needed here.

## Not done, and why

* **kTLS** (kernel decrypts, zero user-space crypto copies): this VM's kernel has no `tls` ULP (`/proc/sys/net/ipv4/tcp_available_ulp` lists only `mptcp`), so it cannot be tested here.
* **HTTP/2**: no documentation found that the EC2/IAM API endpoints negotiate h2 (the SDK uses HTTP/1.1 for them).
* **restXml** (S3, Route 53, CloudFront) and nested pagination paths are not generated yet.
* Responses must carry `Content-Length` (chunked is rejected, not mishandled).
* The tables under Results are from a loopback mock. Against real endpoints each request costs 40–200 ms of round trip (see Real AWS), so per-request CPU is not what limits a single-account sweep; it sets how many requests one core can keep in flight.
* A connection that dies before its response arrives fails that request; the caller retries. Retrying once on a fresh connection inside the transport is the next step.

## fastsweep: one account, all regions

`fastsweep` inventories one AWS account in every enabled region and loads each
resource into PostgreSQL in one transaction (`sweep/`, binary `fastsweep`). This
section measures it against the synth-driven mock (`mockserver synth`).

**What the numbers do and do not prove.** The mock is loopback. Its latency is
simulated: each response sleeps 50 ms +/- 20 ms uniformly, and no real network
or AWS throttling is involved. It serves synthesized bodies, so decode and
commit work are realistic, but the data is not a real account. The sweep, the
mock and PostgreSQL share two vCPUs. The mock is pinned to CPU 1; the sweep and
PostgreSQL are not pinned. The CPU column is the sweep's own CPU (getrusage).
The mock CPU column is the mock's utime plus stime from `/proc/<pid>/stat`, read
before and after each sweep. Wall time includes CPU contention that a real AWS
run would not have. The benchmark checks the pipeline end to end, not AWS-side
limits, quotas, or the latency of a real account.

### Mock: the transport a real AWS sends

The mock frames and encodes responses the way the services do, so the client is
tested against that, not against a simplified form:

- `--chunked all|real|none` (default `real`): ec2 and s3 responses use
  `Transfer-Encoding: chunked`, with chunk sizes drawn from the seed (about a
  quarter of them 1 to 8 bytes, a quarter 1 to 64, the rest up to 16 KiB). The
  same page always gets the same framing.
- `Content-Encoding: gzip` when the client sends `Accept-Encoding: gzip`
  (default on, `--no-gzip` to turn off).
- Encoded forms are memoized beside the plain pages, so a request is a cache hit
  whatever framing it asks for. `--warm` builds the framings each endpoint can use.
- restJson1 errors (Lambda, EKS) carry the code only in `x-amzn-ErrorType`, as
  `Code:http://internal.amazon.com/...`, with a body of `{"message": ...}`.
  awsJson errors keep `__type` in the body, and every other one has the namespace
  (`com.amazonaws.<service>#Code`), as some real services do.
- `--throttle` on restJson1 hosts is a 429 with `Retry-After: 1`
  (`TooManyRequestsException`). Other protocols keep their own throttling codes.
- A denied restJson1 operation (`--deny lambda:ListFunctions`) is
  `AccessDeniedException`.
- The GetCallerIdentity and DescribeRegions bodies are written whole, with
  Account, UserId and Arn always present.
- Not modelled: a service that is not offered in one region, which the client
  sees as a DNS NXDOMAIN. The mock cannot fake DNS, so a unit test in
  `sweep/src/chain.rs` covers that path: the chain is recorded `unavailable`.

`/__stats` reports `framing.chunked` and `framing.gzip` (responses sent that way),
and the cache counters.

### Accept queue

The mock listens with a backlog of 4096 (`listen(4096)` on a `TcpSocket`, with
`SO_REUSEADDR`). A sweep opens about 670 connections at once, and with the default
backlog the accept queue overflowed: the kernel dropped SYNs, and the clients waited
for the 1 s SYN retransmit. The coordinator measured this, and it accounts for the
fixed cost per chain that an earlier version of this section reported as an
unexplained ~1 s. The benchmark script now
counts `TcpExt ListenOverflows` around each sweep (`listen_overflows.tsv`). With the
deep backlog, every sweep below records 0 overflows.

### Mock response cache

The mock memoizes each page it serves (`mockserver/src/cache.rs`). The key is the
operation, the region or global scope, the page index, the page's item count and
the page count; the stored reply is the status, headers and body. The first
request builds the reply and later requests get the same bytes. Before this
change the mock synthesized every response on every request, which cost about
1.0 CPU-second per sweep in the earlier profile (not re-measured here).

- Faults are decided per request, before the cache: throttling, denial and
  disabled regions behave as before. Errors are never stored.
- `--warm` builds every page of the configured scale in parallel before the
  listener opens and prints `warm: N responses, M MiB, in T ms` to stderr. It
  covers the model's maximum page size (or the default, for operations without
  one). Other sizes are built on first use. The shutdown stats and `/__stats`
  report hits and misses; in these runs every miss came from warm-up.

### Deep pagination: `--page-cap N`

`--page-cap N` caps every page at N items, so a request for a bigger page gets N
items. A smaller request keeps its size. With the cap, `/__expected` also
reports `__page_cap` and `__pages` (table, region, pages at the model's maximum
page size, capped). Row totals do not change; only page counts do.

The deep scenario uses 5 regions, not 17. Resources are spread over
(operation, region) chains by fixed weights, so the region count sets how deep
the chains are. Counted from `/__expected` with 100,000 resources and a cap of
100:

| regions | chains | pages | deepest chain | chains of 20+ pages |
|---|---|---|---|---|
| 17 | 673 | 1522 | 17 | 0 |
| 5 | 205 | 1211 | 59 | 28 |

### Host

- CPU: Intel(R) Xeon(R) Processor @ 2.30GHz, 2 vCPU (`nproc` 2)
- RAM: 8023 MiB, kernel Linux 6.18.44-fc-v1252
- PostgreSQL 16.15, private cluster on a unix socket, `sslmode=disable`
- Release build (LTO, one codegen unit). The sweep and fastpath sources are the
  committed ones (commit `8133a2f7`); the mock includes this change.

### Results against the loopback mock: default (10,000 resources, 17 regions, simulated 50 +/- 20 ms, TLS)

Five full sweeps that commit to PostgreSQL, `SCENARIO=default RUNS=5 scripts/sweep_bench.sh`:

| run | status | wall ms | collection ms | commit ms | requests | pages | retries | rows | CPU s | mock CPU s | slowest chain |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | complete | 925 | 882 | 31 | 695 | 695 | 0 | 10018 | 0.42 | 0.16 | ssm.DescribeParameters in ap-northeast-1, 2 pages, 765 ms |
| 2 | complete | 639 | 614 | 19 | 695 | 695 | 0 | 10018 | 0.44 | 0.15 | cloudwatch_logs.DescribeLogGroups in eu-west-2, 2 pages, 460 ms |
| 3 | complete | 650 | 596 | 49 | 695 | 695 | 0 | 10018 | 0.41 | 0.16 | cloudwatch_logs.DescribeLogGroups in us-east-2, 2 pages, 459 ms |
| 4 | complete | 620 | 566 | 49 | 695 | 695 | 0 | 10018 | 0.41 | 0.14 | ec2.DescribeNatGateways in eu-west-2, 1 pages, 464 ms |
| 5 | complete | 633 | 575 | 53 | 695 | 695 | 0 | 10018 | 0.41 | 0.15 | cloudwatch_logs.DescribeLogGroups in ap-southeast-2, 2 pages, 466 ms |
| **median** | | **639** | **596** | **49** | **695** | **695** | **0** | **10018** | **0.41** | **0.15** | |

Warm-up: 727 responses, 15 MiB, 854 ms. ListenOverflows: 0 in every sweep. The
`--no-db` run: wall 418 ms, CPU 0.37 s, mock CPU 0.15 s.

Interpretation. The mock uses about 0.15 s of CPU per sweep and the sweep about
0.41 s, so the run is nowhere near CPU-bound on two cores. The wall time is now
about two simulated round trips for the slowest chains (1 or 2 pages, 460 to 470
ms). The earlier 1.1 to 1.3 s is the accept-queue overflow described above (the
coordinator's measurement), not per-chain work. Earlier README numbers (median wall 1492 ms, sweep CPU 0.43 s)
came from another session and are not an A/B comparison.

### Results against the loopback mock: deep (100,000 resources, 5 regions, every page capped at 100, simulated 50 +/- 20 ms, TLS)

Three full sweeps, `SCENARIO=deep RUNS=3 scripts/sweep_bench.sh`:

| run | status | wall ms | collection ms | commit ms | requests | pages | retries | rows | CPU s | mock CPU s | slowest chain |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | complete | 3507 | 3488 | 7 | 1211 | 1211 | 0 | 100006 | 0.86 | 0.14 | cloudwatch_logs.DescribeLogGroups in us-west-1, 59 pages, 3345 ms |
| 2 | complete | 3432 | 3419 | 9 | 1211 | 1211 | 0 | 100006 | 0.79 | 0.14 | cloudwatch_logs.DescribeLogGroups in us-west-1, 59 pages, 3331 ms |
| 3 | complete | 3443 | 3288 | 149 | 1211 | 1211 | 0 | 100006 | 0.82 | 0.13 | cloudwatch_logs.DescribeLogGroups in us-west-1, 59 pages, 3170 ms |
| **median** | | **3443** | **3419** | **9** | **1211** | **1211** | **0** | **100006** | **0.82** | **0.14** | |

Warm-up: 1219 responses, 154 MiB, 7786 ms, before the listener opens. The `--no-db`
run: wall 3308 ms, CPU 0.72 s. The client's page count matches the mock's
`__pages` total (1211). ListenOverflows: 0.

Model check. For a deep chain, the critical path should be about
pages x (latency + transfer). The slowest chain, 59 pages, predicts 59 x 50 ms =
2.95 s of simulated latency. It took 3.17 to 3.35 s, so the remaining 0.2 to 0.4 s
is connection setup, transfer and scheduling. Transfer is 162 MB over 1211 pages,
about 134 KB a page, not timed on its own. The gap is about 4 to 7 ms a page,
against 50 ms of latency. The collection ends with the deepest chain.

Row totals include `resource_explorer_2_list_resources`, the opt-in operation,
because the script passes `--include list_resources`. Without that flag the deep
sweep loads 99136 rows (870 fewer); the mock's expected total is 100006.

### Reproduce

```sh
cd bench/fastpath
FASTPATH_MODELS=/path/to/api-models-aws/models ./scripts/sweep_bench.sh
FASTPATH_MODELS=/path/to/api-models-aws/models SCENARIO=deep ./scripts/sweep_bench.sh
# knobs: SCENARIO=default|deep RUNS RESOURCES REGIONS PAGE_CAP LATENCY_MS JITTER_MS
#        MOCK_CPU=1 OUT=dir BENCH_TMP=/tmp MOCK_PORT PG_PORT CARGO_TARGET_DIR
```

The script builds `sweep` and `mockserver` in release, starts a private
PostgreSQL 16 on a unix socket (as `nobody` when run as root), starts the mock
with TLS, `--stats`, `--warm` and, for deep, `--page-cap`, runs the database
sweeps and one `--no-db` sweep, and prints the tables. JSON reports go to
`$OUT/run<N>.json` and `$OUT/nodb.json`; mock CPU ticks to `$OUT/mock_ticks.tsv`,
accept-queue overflows to `$OUT/listen_overflows.tsv`.

The end-to-end check runs on the same machinery. It covers, on a 2,000-resource
account: a clean sweep (every table, region and outcome against the mock's
promise, and chunked and gzipped responses actually sent); a throttled sweep, where
restJson1 (lambda, eks) throttling must retry to success; a denied ec2 operation
and a denied restJson1 `lambda:ListFunctions`, whose code must classify as
`AccessDeniedException` from the header; and a disabled region. Run it with:

```sh
FASTPATH_MODELS=/path/to/models cargo test -p sweep --test e2e -- --ignored
```

The test starts the mock with `curl` available (it reads `/__stats` over TLS).

### Running against a real AWS account

Build the release binary. The decoders are generated from the Smithy models at
build time, so `FASTPATH_MODELS` must name the models directory (see Reproduce).
On a 7 GB machine, build with one job:

```sh
cd bench/fastpath
FASTPATH_MODELS=/path/to/api-models-aws/models CARGO_BUILD_JOBS=1 cargo build --release -p sweep
```

Leave out `--endpoint-override` and `--ca-file`; those send traffic to the mock.
An example run, using a profile and a database URL from the environment:

```sh
export FASTSWEEP_DATABASE_URL='postgres://sweep@db.example.internal:5432/inventory?sslmode=verify-full'
./target/release/fastsweep --profile inventory --home-region us-east-1 --json-report sweep.json
```

**Credentials.** `fastsweep` loads credentials once, in this order (`sweep/src/creds.rs`):

1. `--profile NAME`, when given. Only that profile is tried, with no fallback.
2. `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`, with an optional `AWS_SESSION_TOKEN`.
   Setting only one of the two is an error.
3. Web identity from `AWS_WEB_IDENTITY_TOKEN_FILE` and `AWS_ROLE_ARN`, when both are set.
   Partial configuration is an error.
4. The profile named by `AWS_PROFILE`, or the `default` profile when the shared files give it
   something to sign with: an access key ID, `credential_process`, `web_identity_token_file`,
   `role_arn`, `source_profile`, or any `sso_*` setting. A `default` profile that holds only
   a region does not count, so an EC2 or ECS host falls through to steps 5 and 6. An explicit
   `--profile` or `AWS_PROFILE` must resolve, or the sweep fails.
5. Container credentials: ECS task roles (`AWS_CONTAINER_CREDENTIALS_RELATIVE_URI`) and
   EKS Pod Identity (`AWS_CONTAINER_CREDENTIALS_FULL_URI`), with an optional
   `AWS_CONTAINER_AUTHORIZATION_TOKEN` or `..._TOKEN_FILE`. Only plain HTTP to a
   link-local or loopback address is accepted.
6. EC2 instance profiles through IMDSv2. `AWS_EC2_METADATA_SERVICE_ENDPOINT` changes the
   endpoint, and `AWS_EC2_METADATA_DISABLED=true` skips this step.

Profiles come from `AWS_SHARED_CREDENTIALS_FILE` and `AWS_CONFIG_FILE`, defaulting to
`~/.aws/credentials` and `~/.aws/config`. A profile can hold static keys,
`credential_process`, web identity, or an assume-role configuration. Keys in the
credentials file win over the config file.

Assume-role profiles and web identity profiles use STS. SSO profiles need a
`credential_process`; log in first with `aws sso login`:

```ini
[profile inventory]
credential_process = aws configure export-credentials --profile inventory --format process
```

Credentials that expire within 60 seconds of loading are refused. Expiring credentials
refresh in the background; each new generation must pass `GetCallerIdentity` for the
account established at sweep start before it can be used. Static credentials do not expire
and have no refresher.

**Database URL.** Set it with `FASTSWEEP_DATABASE_URL` (preferred) or `--database-url`,
which shows the URL in the process list. The URL must carry an `sslmode`:

- `disable`: plaintext.
- `require`: encrypted, but the server certificate is not verified. A warning is printed.
- `verify-full`: encrypted and verified, against `--pg-ca-file` or the system roots.

Other values, such as `prefer`, are refused. Every PostgreSQL connection enables TCP
keepalives, starting after 30 s idle, so a silent network path is noticed within a few
probes. With no `sslmode`, a Unix socket or a loopback
host means `disable`, and any other host is an error. Use a direct connection or
session-mode pooling only: the sweep holds a session advisory lock for its whole run, so
a transaction-mode pooler (such as pgbouncer in transaction mode) breaks it. Only one
sweep runs against a database at a time.

**Other settings.** `--regions a,b,c` skips discovery. `--services ec2,iam` limits the
modules, and `--include list_resources` adds the opt-in operation.

**Sharding.** With a database, scopes that met `--shard-pages` in their latest successful
history can be split across chains. `--shard-pages 0` disables sharding. EC2 splits by
resource-ID ranges. CloudWatch Logs and SSM split by name. Their leaves are name prefixes that
cover every name over the service's modeled alphabet, and a heavy prefix is replaced by one
child per character while the `--name-shards` budget allows. Each expanded prefix also gets an
exact-name shard. Logs lists one prefix per request, and SSM packs up to 50 prefixes per
request. If the full alphabet does not fit the budget, the scope uses one unsharded chain.

Each name shard checks its rows by bytes. A Logs shard's names must ascend, and every row
must match the prefix or value that listed it. A detected duplicate name fails its shard
with `ShardDuplicate`. Order and matching failures report `ShardOrderViolation` and
`ShardMismatch`. In each case the scope keeps its previous rows. When the sweep-wide hash
allowance runs out, the collector logs that duplicate checks are incomplete for that scope.
Byte matching, order checks, and exact-name probes continue. On every
`--shard-reconcile-every` successful observation of a selected name scope, that scope runs
unsharded and can discover names outside the shard plan. Filtered runs only advance the scopes
they publish. Existing scope counters start at zero when the schema gains this column.
The outcome `shard_kind` records
`reconcile` for those chains, and the kind of every other shard (`prefix`, `begins`,
`exact`, `equals`, `filter`).

**Timeouts and budgets.**

- `--deadline-secs` (default 300, at most 86400) bounds the whole run, credentials included.
  Chains still running at the deadline are recorded as `timeout`, and the sweep is `partial`.
- `--chain-budget-secs` (1 to 3600) bounds one chain: one operation in one region, retries
  included. A chain past its budget is recorded as `timeout` with code `ChainBudget`. Time
  spent waiting for a writer or for the memory budget (`--max-buffer-mb`) is not charged to
  the chain. When not given it is `min(240, max(10, deadline - 10))` seconds. An explicit
  value at or above `--deadline-secs` is a usage error naming both values.
- `--request-timeout-secs` (default 15, 1 to 600) bounds each send and each wait for bytes
  on a connection. An exchange as a whole is capped at 5 times that value. TCP and TLS
  connects have their own fixed 5 s cap. Connect and read timeouts are each retried at most
  twice per page.
- `--max-buffer-mb` (default 512) bounds COPY row batches in flight. Chains reserve memory in
  256 KiB steps before decoding a page. HTTP response bodies have separate per-connection
  caps of 64 MiB on the wire and after decompression; this temporary memory is outside the
  row-batch budget. Name-shard hash storage has a separate allowance of one eighth of this
  budget across the sweep, charging 256 bytes per kept name for collection and table capacity.
- `--name-shards` (default 1024) caps the requests of each name-split scope: its leaves plus
  its exact-name shards. SSM's `Equals` and packed `BeginsWith` requests never add more than
  that. Scopes whose alphabet exceeds the cap fall back to one chain. By default Logs and SSM
  use only their complete root lanes; `--adaptive-name-shards` explicitly opts into recursive
  expansion of heavy prefixes, with exact-name probes.
- `--shard-reconcile-every N` (default 10, 0 is off) runs each selected name-split scope
  unsharded on every Nth successful observation of that scope.
- `--writers N` (default 4, 1 to 64) sets the connections that load batches into PostgreSQL.

**Retries.** Throttling, 5xx and connection errors are retried with exponential backoff
and jitter: 8 attempts per page, a 50 ms base and a 5 s cap. A `Retry-After` header is
honored. Other errors end the chain at once.

**Exit status.** 0 for a `complete` sweep. 3 for `partial`: some scope ended with an error,
timeout or abort, and that scope keeps the previous sweep's rows. A scope whose service is
`unavailable` does not make the sweep partial. 1 when the sweep fails outright (nothing is
committed). 2 for a bad argument or configuration.

**Report.** Without `--json-report` the report goes to stdout. The file has the fields
`status`, `sweep_id`, `account`, `credentials_source`, `regions`, `timeline_ms`
(credentials, setup, identity, discovery, collection, commit, total), `totals`
(requests, retries, rows, failed, timed_out, unavailable), `cpu_ms`, `operations`,
`failures`, `critical_path`, `slowest`, `stale_scopes` (the number of scopes of this
account whose current sweep is older than the third most recent completed sweep of the
account, so they have not been refreshed for two sweeps), and `unavailable_by_service` (a
count of `unavailable` chains per service). The output below is from the synth mock, not a
real account. It is `--no-db` against 2,000 resources, run without `--warm`, so its wall
time is not a benchmark:

```text
fastsweep: complete
account 123456789012  credentials environment
regions 17: ap-northeast-1, ap-northeast-2, ap-northeast-3, ap-south-1, ap-southeast-1, ...
wall 1873 ms = credentials 0 + setup 0 + collection 1872 + commit 0
  identity 67 ms and discovery 67 ms (within collection)
requests 673  retries 0  bytes 3.3 MiB  rows 2018  chains 673  failed 0  timed out 0
cpu user 1200 ms, system 120 ms

per operation (rows, pages, requests, retries, bytes, failed chains):
  api_gateway          GetRestApis                               16      17       17       0    6.5 KiB    0
  ...
```

### IAM permissions

The policy below is read-only. It covers the 47 operations of the default set that need
a permission; `sts:GetCallerIdentity` needs none. Add `resource-explorer-2:ListResources`
only when you pass `--include list_resources`.

```json
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Sid": "FastsweepRead",
      "Effect": "Allow",
      "Action": [
        "ec2:DescribeRegions",
        "ec2:DescribeInstances",
        "ec2:DescribeVpcs",
        "ec2:DescribeSubnets",
        "ec2:DescribeSecurityGroups",
        "ec2:DescribeVolumes",
        "ec2:DescribeNetworkInterfaces",
        "ec2:DescribeRouteTables",
        "ec2:DescribeInternetGateways",
        "ec2:DescribeNatGateways",
        "ec2:DescribeSnapshots",
        "ec2:DescribeImages",
        "ec2:DescribeKeyPairs",
        "ec2:DescribeLaunchTemplates",
        "ec2:DescribeAddresses",
        "iam:ListRoles",
        "iam:ListUsers",
        "iam:ListPolicies",
        "iam:ListGroups",
        "iam:ListInstanceProfiles",
        "s3:ListAllMyBuckets",
        "route53:ListHostedZones",
        "cloudfront:ListDistributions",
        "lambda:ListFunctions",
        "dynamodb:ListTables",
        "sqs:ListQueues",
        "sns:ListTopics",
        "sns:ListSubscriptions",
        "kms:ListKeys",
        "kms:ListAliases",
        "ecs:ListClusters",
        "eks:ListClusters",
        "logs:DescribeLogGroups",
        "cloudformation:DescribeStacks",
        "rds:DescribeDBInstances",
        "rds:DescribeDBClusters",
        "elasticloadbalancing:DescribeLoadBalancers",
        "elasticloadbalancing:DescribeTargetGroups",
        "secretsmanager:ListSecrets",
        "ssm:DescribeParameters",
        "ecr:DescribeRepositories",
        "states:ListStateMachines",
        "kinesis:ListStreams",
        "elasticache:DescribeCacheClusters",
        "elasticfilesystem:DescribeFileSystems",
        "resource-explorer-2:ListViews"
      ],
      "Resource": "*"
    },
    {
      "Sid": "FastsweepApiGatewayRead",
      "Effect": "Allow",
      "Action": "apigateway:GET",
      "Resource": "arn:aws:apigateway:*::/restapis"
    }
  ]
}
```

Notes on the names:

- `s3:ListBuckets` is authorized as `s3:ListAllMyBuckets`.
- API Gateway `GetRestApis` is `apigateway:GET` on the `/restapis` path, not a named action.
- Log groups use the `logs:` prefix, Step Functions `states:`, Load Balancer v2
  `elasticloadbalancing:`, EFS `elasticfilesystem:`, Secrets Manager `secretsmanager:`,
  and ECR `ecr:` (its endpoint is `api.ecr`, but its action prefix is `ecr`).
- `ec2:DescribeRegions` is needed unless `--regions` is given.
- `sts:GetCallerIdentity` needs no permission.
- `resource-explorer-2:ListViews` is in the default set. Without that permission its
  chains record `error` in every region, and the sweep is `partial`.
- Permissions missing from the policy, and service control policies or region
  restrictions that deny a call, show up as per-chain errors (`AccessDenied*`,
  `UnauthorizedOperation`, `AuthFailure`). The sweep continues, the sweep is `partial`,
  and the scope keeps its previous rows. By default `DescribeRegions` lists only enabled
  regions, so regions that are not enabled are not swept.

### Data model

Everything lives in schema `fastsweep`, created on the first run.

- `sweeps(id, account, started_at, finished_at, status, regions, resources, requests,
  retries, wall_ms, report)`: one row per run. `status` is `running` while the sweep
  works, then `complete` or `partial`. `failed` means a fatal error rolled it back.
  `abandoned` means a later run found it still `running`, as after a crash.
- `outcomes(sweep_id, service, operation, region, status, error_code, pages, rows, bytes,
  retries, ms)`: one row per chain (operation and region). `status` is `ok`, `error`,
  `timeout`, `aborted`, or `unavailable`. `unavailable` is a DNS NXDOMAIN for the regional
  endpoint, meaning the service is not offered there. An `unavailable` chain keeps its
  scope's previous rows and pointer, and it does not make the sweep partial. `timeout`
  covers the deadline and the per-chain budget (`ChainBudget`).
- One table per operation, named `<module>_<operation in snake case>`, for example
  `ec2_describe_volumes` or `resource_explorer_2_list_resources`. Every table starts with
  `sweep_id int8` and `region text`, then one column per top-level member of the item
  structure. Nested structures, lists and maps are `jsonb`. An operation that returns
  identifiers only has one `value` column: ECS and EKS `ListClusters`, DynamoDB
  `ListTables`, and SQS `ListQueues`.
- `scope_state` and `scope_history` track currency, described below. Each has one row per
  scope.
- `<table>_current` views show the rows of the latest complete sweep for each scope. A view
  has the table's columns, then `scope_finished_at`, the time its scope was last completed.
  When a table gains a column (a codegen or model update), the new column is appended after
  `scope_finished_at` with `CREATE OR REPLACE VIEW`, so grants and dependent objects are kept.
  A view is dropped and recreated only when a column left its table. Grants are then
  re-applied with a warning, and the sweep fails if other objects depend on the view. Query the views, not the tables. A view is not filtered by account and has no `account`
  column: when a database holds more than one account, join `fastsweep.sweeps` on `sweep_id`
  to get `account`.

**Currency is per scope.** A scope is one (account, table, region). Only a chain that ends
`ok` moves its scope to the new sweep, even when it returned no rows. A chain that ends
`error`, `timeout`, `aborted` or `unavailable` leaves its scope on the previous sweep's rows
and pointer, so `partial` does not blank the data it could not refresh. Rows are loaded during the sweep,
but they stay invisible until the final transaction moves the scope pointers. That
transaction commits every move at once. A failed or interrupted sweep leaves no visible
change.

**Retention.** `--keep N` (default 2, 1 to 1000) keeps the newest N OK sweeps per scope in
`scope_history`, and their rows. The newest 10 sweeps that are not `complete` or `partial`
(`failed`, `abandoned` or `running`) keep their sweep and outcome rows for diagnosis. Older rows are deleted after the commit, in a separate
transaction whose failure does not fail the sweep. `--forget-scopes-older-than-days D`
(off by default) also drops scopes whose last OK sweep is older than D days, with their
rows.

**Several accounts.** The scope key includes the account, so one database can hold
several accounts. The advisory lock is per database, so their sweeps still run one at a
time.

**Sensitive data.** Lambda `Environment` is never stored (`omit: ["Environment"]` in
`fastpath/build.rs`), because environment variables often hold secrets. The rest is
stored as the API returns it. That includes tags, CloudFormation stack outputs and
parameters, and IAM role trust policies. Treat the database as sensitive: restrict
access and encrypt it at rest.

### Limitations

- Partition `aws` only. GovCloud, China and other partitions are not supported.
- Regions come from `ec2 DescribeRegions` (enabled regions only) unless `--regions` is given.
- HTTP/1.1 only. The client offers only `http/1.1` in ALPN, and each chain keeps one
  connection.
- Credentials: SSO requires `credential_process`. See above for web identity, role profiles,
  and refresh behavior.
- The database URL must allow session state: a direct connection or session-mode pooling
  (advisory lock), not transaction-mode pooling.
- `resource-explorer-2 ListResources` is opt-in because it returns every resource in every
  indexed view and is slow and costly on large accounts.
- The operation set is fixed at build time (`fastpath/build.rs`): 49 operations, 48 of
  them in the default set. Adding one needs a model in `FASTPATH_MODELS` and a build.
- Each chain reads at its own time. A resource created or deleted during the sweep may
  or may not appear, so a sweep is not a single snapshot of the account.
- Validated against the synth mock, whose wire formats follow the Smithy models and
  documented AWS behavior. Not yet validated against a live account. Throttling, quota and
  latency behavior of real AWS are only simulated.
- Benchmark numbers in this section are measured against a loopback mock with simulated
  latency. They describe the pipeline, not AWS.
Connection reuse is experimental and disabled by default. The benchmark script opts in with
`--reuse-connections`; constrained local measurements cover per-host idle reuse and
cap-one matching reuse. A reused connection that is immediately stale is reconnected once without
counting a retry; normal retry classification still applies to ordinary transport failures.
