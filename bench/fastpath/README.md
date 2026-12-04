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
commit work are realistic, but the data is not a real account. The sweep and
the mock share two vCPUs with PostgreSQL. The mock is pinned to CPU 1. The sweep
and PostgreSQL are not pinned. So the CPU column is the sweep's own CPU only, and
wall time includes CPU contention that a real AWS run would not have.
The benchmark checks the pipeline end to end, not AWS-side limits, quotas, or
the latency of a real account.

### Host

- CPU: Intel(R) Xeon(R) Processor @ 2.30GHz, 2 vCPU (`nproc` 2)
- RAM: 8023 MiB, kernel Linux 6.18.44-fc-v1252
- PostgreSQL 16, private cluster on a unix socket, `sslmode=disable`

### Results (release build, 10,000 resources, 17 regions, 50 +/- 20 ms, TLS)

Median of 5 full sweeps that commit to PostgreSQL, from `scripts/sweep_bench.sh`:

| metric | median of 5 |
|---|---|
| wall | 1492 ms |
| collection | 1450 ms |
| final commit | 54 ms |
| requests | 695 |
| retries | 0 |
| rows | 10018 (10000 resources + 17 DescribeRegions + 1 identity) |
| CPU (user + system) | 0.43 s |
| slowest chain | 1.1 to 1.4 s (ec2 DescribeRouteTables, cloudwatch_logs DescribeLogGroups, rds DescribeDBInstances, ec2 DescribeVolumes among them, per run) |

Per run: wall 1480, 1492, 1315, 1605, 1567 ms; all five `complete`, no failures.

One `--no-db` run (collect and decode only): wall 1368 ms, 695 requests,
10018 rows, CPU 0.36 s.

The slowest chains take about 1.1 s although a single simulated response is
50 ms. That gap is not explained by this data. The likely cause is that all 673
chains start together on two cores, so connections and decoding queue behind
each other and behind the mock's synthesis. This was not measured separately.

Sample of the human report (run 1, abridged):

```
fastsweep: complete (sweep 1)
account 123456789012  credentials environment
regions 17: ap-northeast-1, ap-northeast-2, ... us-west-2
wall 1480 ms = credentials 0 + setup 231 + collection 1231 + commit 17
requests 695  retries 0  bytes 15.6 MiB  rows 10018  chains 673  failed 0  timed out 0
cpu user 290 ms, system 130 ms
slowest chains:
     1125 ms  ec2.DescribeRouteTables in us-west-1 (ok)
```

### Reproduce

```sh
cd bench/fastpath
FASTPATH_MODELS=/path/to/api-models-aws/models ./scripts/sweep_bench.sh
# knobs: RUNS=5 RESOURCES=10000 REGIONS=17 LATENCY_MS=50 JITTER_MS=20 MOCK_CPU=1 OUT=dir
```

The script builds `sweep` and `mockserver` in release, starts a private
PostgreSQL 16 on a unix socket (as `nobody` when run as root), starts the mock
with TLS and `--stats`, runs five database sweeps and one `--no-db` sweep, and
prints the table. JSON reports go to `$OUT/run<N>.json` and `$OUT/nodb.json`.

The end-to-end check runs on the same machinery:

```sh
FASTPATH_MODELS=/path/to/models cargo test -p sweep --test e2e -- --ignored
```

It runs four sweeps (clean, throttled, one denied operation, one disabled
region) and checks the rows, outcomes, and statuses against the mock's own
expectation.

### Against real AWS

No mock flags: leave out `--endpoint-override` and `--ca-file`.

```sh
export FASTSWEEP_DATABASE_URL='postgres://sweep@db.example.internal:5432/inventory?sslmode=verify-full'
# Static keys in the environment, or a profile:
fastsweep --profile inventory --home-region us-east-1 --json-report sweep.json
```

Credentials are read in this order: `AWS_ACCESS_KEY_ID` and
`AWS_SECRET_ACCESS_KEY` from the environment, then `--profile` (or `AWS_PROFILE`)
from `~/.aws/credentials` and `~/.aws/config`, including `credential_process`.
For SSO users, add to the profile:

```ini
[profile inventory]
credential_process = aws configure export-credentials --profile inventory --format process
```

Pass `--database-url` only if you accept it appearing in the process list;
the environment variable is preferred. Exit status is 0 for a `complete`
sweep, 3 for `partial`, and 1 when the sweep itself fails with an error.

Example of the JSON report fields the benchmark reads: `status`,
`timeline_ms` (credentials, setup, identity, discovery, collection, commit,
total), `totals` (requests, retries, rows, failed, timed_out), `cpu_ms`,
`operations`, `failures`, and `slowest` (the ten slowest chains).
