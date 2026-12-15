# `aws-inventory-uring` Performance Report

Measured release microbenchmark report for the `aws-wire` and `sdk-services-fastpath` hot paths, structured using the Reporting Template from `latency-throughput-playbook.md` and aligned with `nasa-jpl-standards.md`, `zero-cost-abstractions.md`, and `runtime-performance-architecture.md`.

## Environment & Measurement Harness

- **Hardware**: Intel(R) Xeon(R) Platinum 8481C (x86_64, KVM VM, 2 vCPUs, L1d 48 KiB, L1i 32 KiB, L2 2 MiB, L3 105 MiB, AVX-512 / SHA-NI flags present in CPUID; default portable release target without `-C target-cpu=native`)
- **Compiler**: `rustc 1.97.0-nightly (ca9a134e0 2026-04-26)`
- **Release Profile**: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"` (`[profile.release]`)
- **Benchmark Binary**: `crates/sdk-services-fastpath/benches/hot_path.rs` (`harness = false`, zero extra dependencies, `#![forbid(unsafe_code)]`, `std::time::Instant` + `std::hint::black_box` + sorted p50/p95/p99)
- **Exact Command Executed**:
  ```bash
  CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path
  ```
- **Static Quality Gate Executed**:
  ```bash
  rustfmt --check crates/sdk-services-fastpath/benches/hot_path.rs
  CARGO_TARGET_DIR=/tmp/uring-target cargo clippy --no-deps -p sdk-services-fastpath --bench hot_path -- -D warnings
  ```

## Summary of Measured Hot-Path Results

| Subsystem | Baseline | Optimized | p50 | p95 | p99 | Throughput / Wire Impact | Delta (p50) |
|---|---|---|---:|---:|---:|---|---:|
| SigV4 (empty GET, warm key) | `sign_request` (alloc) | `sign_request_into` (`SigV4Scratch`) | 10,960.3 ns -> 10,052.4 ns | 19,822.6 ns -> 13,564.4 ns | 20,596.5 ns -> 15,467.2 ns | 91,238 -> 99,478 ops/s | **-8.3%** (1.09x) |
| SigV4 (4 KiB POST, warm key) | `sign_request` (alloc) | `sign_request_into` (`SigV4Scratch`) | 27,281.8 ns -> 26,950.8 ns | 28,925.1 ns -> 28,028.5 ns | 29,510.1 ns -> 28,524.2 ns | 36,655 -> 37,105 ops/s | **-1.2%** (1.01x) |
| SigV4 (cold key -> warm scratch) | `sign_request` (cold key) | `sign_request_into` (warm) | 14,363.2 ns -> 10,052.4 ns | 15,495.5 ns -> 13,564.4 ns | 16,174.0 ns -> 15,467.2 ns | 69,622 -> 99,478 ops/s | **-30.0%** (1.43x) |
| Endpoint Resolution (local) | `EndpointResolver::resolve` | `EndpointCache::resolve_cached` | 144.1 ns -> 58.5 ns | 148.7 ns -> 60.7 ns | 213.1 ns -> 61.6 ns | 6.94M -> 17.10M ops/s | **-59.4%** (2.46x) |
| Endpoint Resolution (shared) | `EndpointResolver::resolve` | `SharedEndpointCache::resolve_cached` | 144.1 ns -> 71.6 ns | 148.7 ns -> 74.4 ns | 213.1 ns -> 75.2 ns | 6.94M -> 13.97M ops/s | **-50.3%** (2.01x) |
| Credentials (1,140 B token) | `CredentialProvider::get` | `CredentialProvider::get_arc` | 121.2 ns -> 55.4 ns | 123.7 ns -> 55.5 ns | 190.0 ns -> 55.5 ns | 8.25M -> 18.04M ops/s | **-54.3%** (2.19x) |
| Dispatch Lookup (2,417 ops) | — | `generated_dispatch::lookup` (sweep) | 288.9 ns | 294.0 ns | 295.9 ns | 3.46M ops/s (56 B `PackedOp`) | — |
| Dispatch Lookup (packed ref) | `lookup` (16-op batch) | `lookup_packed` (16-op batch) | 292.5 ns -> 246.4 ns | 301.2 ns -> 257.6 ns | 318.6 ns -> 274.1 ns | 3.42M -> 4.06M ops/s | **-15.8%** (1.19x) |
| HPACK `x-amz-security-token` | Req 1 / `compress=false` | Req 2..100 / `compress=true` | 787.3 ns (warm encode) | 819.8 ns | 967.1 ns | **1,617 B -> 410 B/req** (-1,207 B/req) | **-74.64%** steady / **-73.19%** 100-req |
| `XmlCursor<false>` | — | EC2 `DescribeInstances` (46,659 B) | 46.35 us | 51.97 us | 53.19 us | **1,006.6 MB/s** (960.0 MiB/s) | — |
| `xml::scan_presence` | — | EC2 `DescribeInstances` (46,659 B) | 49.47 us | 51.12 us | 52.07 us | **943.3 MB/s** (899.6 MiB/s) | — |
| `JsonCursor<false>` | — | Lambda `ListFunctions` (44,873 B) | 30.64 us | 31.98 us | 33.61 us | **1,464.7 MB/s** (1,396.8 MiB/s) | — |
| `json::scan_presence` | — | Lambda `ListFunctions` (44,873 B) | 34.01 us | 35.37 us | 35.87 us | **1,319.6 MB/s** (1,258.4 MiB/s) | — |
| `CborDecoder::root_map_to_jsonb` | — | CloudWatch `ListMetrics` (45,660 B) | 163.84 us | 175.96 us | 181.10 us | **278.7 MB/s** (265.8 MiB/s) | — |
| `CborDecoder::decode_root_fields` | — | CloudWatch `ListMetrics` (45,660 B) | 172.92 us | 180.26 us | 182.33 us | **264.1 MB/s** (251.8 MiB/s) | — |

---

## Detailed Reports (Playbook Reporting Template)

### 1. SigV4 Request Signing (`SigV4Signer::sign_request` vs `sign_request_into`)

```text
Workload: Single-threaded SigV4 signing of AWS EC2 GET (empty payload, query params, 1,140-byte STS session token) and DynamoDB POST (4 KiB payload) across 1,000 samples x 16 ops (empty) and 1,000 samples x 8 ops (4 KiB) on Xeon Platinum 8481C.
Target: latency | tail stability | memory
Baseline command: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path
Baseline result:
  - sign_request (warm key, empty): p50 10,960.3 ns, p95 19,822.6 ns, p99 20,596.5 ns, 91,238 ops/s
  - sign_request (warm key, 4 KiB): p50 27,281.8 ns, p95 28,925.1 ns, p99 29,510.1 ns, 36,655 ops/s
  - sign_request (cold key, empty): p50 14,363.2 ns, p95 15,495.5 ns, p99 16,174.0 ns, 69,622 ops/s
Profiler evidence: Microbenchmark timing split (cold vs warm key cache, empty vs 4 KiB payload, allocating vs reusable scratch). No hardware PMU/DHAT run in this container.
Bottleneck: (1) Per-request heap allocations for canonical request, string-to-sign, header sorting, query encoding, and SignedHeaders output strings; (2) dominant residual cost (~10 us empty, ~27 us 4 KiB) is software SHA-256 / HMAC-SHA256 compression in portable release mode (without -C target-cpu=native / SHA-NI).
Reference files used: latency-throughput-playbook.md, zero-cost-abstractions.md, nasa-jpl-standards.md
Storage placement decision: Caller-owned reusable heap scratch buffers (`SigV4Scratch`) retained across calls via `.clear()` — eliminates steady-state per-request allocation and drops empty-payload p99 from 20.6 us to 15.5 us while keeping stack frames small.
Change made: Added `SigV4Scratch` and `SigV4Signer::sign_request_into` (zero-allocation warm path) plus signing-key cache reuse.
Correctness gate: cargo clippy --no-deps -p sdk-services-fastpath --bench hot_path -- -D warnings passed; unit tests in aws-wire::sigv4 verify byte-exact equality between sign_request and sign_request_into and zero warm reallocation.
Performance gate: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path (pass)
New result:
  - sign_request_into (warm key, empty): p50 10,052.4 ns, p95 13,564.4 ns, p99 15,467.2 ns, 99,478 ops/s
  - sign_request_into (warm key, 4 KiB): p50 26,950.8 ns, p95 28,028.5 ns, p99 28,524.2 ns, 37,105 ops/s
Delta:
  - Empty payload (alloc -> scratch): p50 -8.3% (1.09x), p99 -24.9% (-5,129.3 ns)
  - 4 KiB payload (alloc -> scratch): p50 -1.2% (1.01x), p99 -3.3% (-985.9 ns)
  - Cold key -> warm scratch (empty): p50 -30.0% (1.43x)
Regression threshold: Fail if warm empty-payload sign_request_into p50 > 12,000 ns or p99 > 18,000 ns on equivalent hardware.
Residual risk: Remaining ~10 us is pure-Rust SHA-256/HMAC throughput; enabling hardware SHA-NI via controlled target-cpu builds (not portable default) would reduce hashing time further. No DHAT allocation trace executed in this environment.
```

### 2. Endpoint Resolution (`EndpointResolver::resolve` vs `EndpointCache::resolve_cached`)

```text
Workload: 12-service / multi-region rotation (ec2, s3, iam, sts, dynamodb, lambda, rds, eks, kms, sqs, cloudformation, cloudtrail across 9 regions), 2,000 samples x 64 ops = 128,000 resolutions per variant. Also measured S3 virtual-host resolution (`resolve_s3`).
Target: latency | tail stability | memory
Baseline command: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path
Baseline result:
  - EndpointResolver::resolve (allocating): p50 144.1 ns, p95 148.7 ns, p99 213.1 ns, 6,939,174 ops/s
  - EndpointResolver::resolve_s3 (vhost bucket): p50 299.1 ns, p95 363.5 ns, p99 410.8 ns, 3,343,259 ops/s
Profiler evidence: Batched release microbenchmark comparing uncached string-formatting resolution vs memoized local and shared caches.
Bottleneck: Per-request region validation, partition lookup, and heap allocation of `host` / `signing_region` / `authority` strings for repeated `(service, region)` pairs.
Reference files used: latency-throughput-playbook.md, zero-cost-abstractions.md, runtime-performance-architecture.md
Storage placement decision: Bounded `EndpointCache` (and `SharedEndpointCache` with `RwLock`) storing `Arc<CachedEndpoint>` with preformatted `host_header` and `authority` — amortizes string allocation to once per `(service, region)` while capping memory growth.
Change made: Memoized `(service, region)` lookup via `EndpointCache::resolve_cached` and `SharedEndpointCache::resolve_cached`.
Correctness gate: cargo clippy --no-deps -p sdk-services-fastpath --bench hot_path -- -D warnings passed; unit tests verify bounded eviction and override fidelity.
Performance gate: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path (pass)
New result:
  - EndpointCache::resolve_cached (local): p50 58.5 ns, p95 60.7 ns, p99 61.6 ns, 17,098,584 ops/s
  - SharedEndpointCache::resolve_cached (RwLock): p50 71.6 ns, p95 74.4 ns, p99 75.2 ns, 13,967,700 ops/s
Delta:
  - Local cache: p50 -59.4% (2.46x), p99 -71.1% (213.1 ns -> 61.6 ns)
  - Shared cache: p50 -50.3% (2.01x), p99 -64.7% (213.1 ns -> 75.2 ns)
Regression threshold: Fail if local EndpointCache p50 > 75 ns or p99 > 90 ns.
Residual risk: Multi-threaded read contention on `SharedEndpointCache` was not measured under multi-core concurrency; thread-per-core workers should prefer thread-local `EndpointCache`.
```

### 3. Credential Provider (`CredentialProvider::get` vs `CredentialProvider::get_arc`)

```text
Workload: Steady-state credential fetch for STS credentials carrying a realistic 1,140-byte `session_token` (`ASIA...` access key + 40-byte secret + 1,140-byte token), 2,000 samples x 64 ops = 128,000 calls per variant.
Target: latency | tail stability | memory
Baseline command: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path
Baseline result:
  - CredentialProvider::get (clone 1,140 B token): p50 121.2 ns, p95 123.7 ns, p99 190.0 ns, 8,247,423 ops/s
Profiler evidence: Batched release microbenchmark isolating `Arc::clone` vs deep `Credentials::clone` (3 heap allocations totaling ~1.2 KiB per call).
Bottleneck: Cloning `access_key_id`, `secret_access_key`, and the 1,140-byte `session_token` `String` on every single outbound AWS API request.
Reference files used: latency-throughput-playbook.md, zero-cost-abstractions.md
Storage placement decision: Immutable heap `Arc<Credentials>` stored in provider cache and returned via `get_arc()` — replaces 3 heap allocations + 1.2 KiB memcpy per request with a single atomic refcount increment.
Change made: Added `CredentialProvider::get_arc` returning `Arc<Credentials>` directly from the cached entry.
Correctness gate: cargo clippy --no-deps -p sdk-services-fastpath --bench hot_path -- -D warnings passed; unit tests verify pointer equality of returned Arcs across warm calls.
Performance gate: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path (pass)
New result:
  - CredentialProvider::get_arc (Arc refcount): p50 55.4 ns, p95 55.5 ns, p99 55.5 ns, 18,043,417 ops/s
Delta: p50 -54.3% (2.19x speedup), p99 -70.8% (190.0 ns -> 55.5 ns; virtually flat tail)
Regression threshold: Fail if get_arc p50 > 70 ns or p99 > 85 ns.
Residual risk: Under high cross-core contention, `Arc` atomic refcount bouncing and `RwLock` read-lock traffic can add cache-line ping-pong; thread-local credential snapshots are recommended if worker count scales high.
```

### 4. Generated Dispatch Lookup (`generated_dispatch::lookup` across all 2,417 operations)

```text
Workload: Exhaustive lookup across all 2,417 operations spanning 344 AWS services in deterministic pseudo-random order (LCG Fisher-Yates shuffle to defeat sequential prefetching): (a) 500 full 2,417-op sweeps (1,208,500 lookups), (b) 4,000 x 16-op batches for `lookup` and `lookup_packed`.
Target: latency | memory | binary size / cache footprint
Baseline command: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path
Baseline result:
  - generated_dispatch::lookup (2,417-op randomized sweep): p50 288.9 ns/op, p95 294.0 ns/op, p99 295.9 ns/op, 3,461,119 ops/s
  - generated_dispatch::lookup (16-op batches): p50 292.5 ns/op, p95 301.2 ns/op, p99 318.6 ns/op, 3,418,803 ops/s
Profiler evidence: Verified `size_of::<PackedOp>() == 56` bytes (total table = 135,352 B, fits in L2 cache), `STR_TABLE == 72,991` B, zero `.data.rel.ro` pointer relocations.
Bottleneck: O(log2 2,417) ~= 12 binary-search comparisons with string indirection into `STR_TABLE` plus materialization of `GeneratedOp` fat pointers when calling `lookup()` instead of `lookup_packed()`.
Reference files used: runtime-performance-architecture.md, latency-throughput-playbook.md
Storage placement decision: Static `.rodata` dense packed array (`[PackedOp; 2417]` + deduplicated `STR_TABLE`) — zero startup relocation cost, zero heap allocation, ~208 KiB total L2-resident footprint.
Change made: Dense packed string-table IR (`PackedOp` + `lookup_packed` + `lookup`) benchmarked across all 2,417 verified operations.
Correctness gate: Every one of the 2,417 `(service, operation)` pairs verified to return `Some(...)` before timing begins.
Performance gate: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path (pass)
New result:
  - generated_dispatch::lookup_packed (16-op batches): p50 246.4 ns/op, p95 257.6 ns/op, p99 274.1 ns/op, 4,057,824 ops/s
Delta: `lookup_packed` vs `lookup` (16-op batch): p50 -15.8% (1.19x), p99 -14.0% (318.6 ns -> 274.1 ns)
Regression threshold: Fail if `lookup` randomized sweep p50 > 330 ns/op or `size_of::<PackedOp>() > 64` bytes.
Residual risk: Binary search over `(service, operation)` strings performs ~12 string comparisons per lookup; if dispatch ever becomes a hot-path bottleneck (currently <0.3 us vs >10 us SigV4 + ms network RTT), a compile-time PHF or two-level service-then-op index could reduce comparisons further.
```

### 5. HPACK Dynamic `x-amz-security-token` Compression (`HpackEncoder`)

```text
Workload: 100 consecutive HTTP/2 GET requests to `ec2.us-east-1.amazonaws.com` carrying a 1,140-byte `x-amz-security-token`, SigV4 `authorization`, `x-amz-date`, `x-amz-content-sha256`, `accept`, plus stripped `amz-sdk-invocation-id` and `amz-sdk-request` headers, using 4,096-byte HPACK dynamic table. CPU latency measured over 2,000 samples x 32 warm encodes.
Target: throughput | wire bandwidth | latency
Baseline command: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path
Baseline result:
  - compress=false (literal never-indexed token): Req 1 = 1,617 B, Req 2..100 = 1,574 B/req, 100-req cumulative = 157,443 B
  - compress=true Req 1 (cold dynamic table): 1,617 B
Profiler evidence: Exact wire-byte accounting across 100 consecutive header blocks plus warm encode latency timing.
Bottleneck: Re-transmitting the 1,140-byte STS session token on every HTTP/2 request wastes ~1.2 KiB of uplink bandwidth and TLS record encryption per request.
Reference files used: latency-throughput-playbook.md, zero-cost-abstractions.md
Storage placement decision: Caller-owned reusable `Vec<u8>` output buffer (`buf.clear()` per request) + bounded 4,096-byte HPACK dynamic table inside `HpackEncoder`.
Change made: Dynamic-table indexing of `x-amz-security-token` (`HpackEncoder::with_compress_session_token(4096, true)`) + automatic stripping of redundant `amz-sdk-*` headers.
Correctness gate: cargo clippy --no-deps -p sdk-services-fastpath --bench hot_path -- -D warnings passed; exact byte lengths verified on all 100 requests.
Performance gate: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path (pass)
New result:
  - compress=true Req 2..100: 410 B/req (40,590 B across 99 requests); 100-req cumulative = 42,207 B
  - HpackEncoder::encode_request_headers (warm CPU): p50 787.3 ns, p95 819.8 ns, p99 967.1 ns, 1,270,093 ops/s
Delta:
  - Steady-state per-request wire bytes (Req 1 -> Req 2..100): **-74.64%** (1,617 B -> 410 B, -1,207 B/req)
  - 100-request cumulative wire bytes (`compress=false` -> `compress=true`): **-73.19%** (157,443 B -> 42,207 B, -115,236 B)
Regression threshold: Fail if steady-state header block > 450 B/req or warm encode p50 > 1,000 ns.
Residual risk: Dynamic-table indexing of `x-amz-security-token` must remain opt-in/policy-controlled where CRIME/BREACH-style compression side channels apply; AWS inventory requests use dedicated TLS connections without attacker-controlled reflection.
```

### 6. Wire Parsers Throughput (`XmlCursor`, `JsonCursor`, `CborDecoder`)

```text
Workload: Single-threaded parsing of realistic ~45 KiB AWS inventory responses:
  - XML: 46,659 B EC2 DescribeInstancesResponse (50 reservations/instances, nested tags & XML entities) — 500 samples x 4 ops
  - JSON: 44,873 B Lambda ListFunctions response (80 function objects) — 500 samples x 4 ops
  - CBOR: 45,660 B CloudWatch ListMetrics rpcV2Cbor response (260 metric maps with nested dimensions) — 400 samples x 2 ops
Target: throughput | latency | memory
Baseline command: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path
Baseline result (and measured steady-state throughput with SIMD=false under #![forbid(unsafe_code)]):
  - XmlCursor<false> (EC2 DescribeInstances, 46,659 B): p50 46.35 us, p95 51.97 us, p99 53.19 us -> **1,006.6 MB/s** (960.0 MiB/s)
  - xml::scan_presence (46,659 B): p50 49.47 us, p95 51.12 us, p99 52.07 us -> **943.3 MB/s** (899.6 MiB/s)
  - JsonCursor<false> (Lambda ListFunctions, 44,873 B): p50 30.64 us, p95 31.98 us, p99 33.61 us -> **1,464.7 MB/s** (1,396.8 MiB/s)
  - json::scan_presence (44,873 B): p50 34.01 us, p95 35.37 us, p99 35.87 us -> **1,319.6 MB/s** (1,258.4 MiB/s)
  - CborDecoder::root_map_to_jsonb (CW Metrics, 45,660 B): p50 163.84 us, p95 175.96 us, p99 181.10 us -> **278.7 MB/s** (265.8 MiB/s)
  - CborDecoder::decode_root_fields (CW Metrics, 45,660 B): p50 172.92 us, p95 180.26 us, p99 182.33 us -> **264.1 MB/s** (251.8 MiB/s)
Profiler evidence: Single-pass zero-copy cursor timing over borrowed `&[u8]` slices with caller-owned reusable output buffers (`scratch` / `jsonb_out`).
Bottleneck: (1) `aws_wire` enforces `#![forbid(unsafe_code)]`, so `simd_supported()` returns `false` on x86_64 without nightly `portable_simd` or an unsafe waiver; (2) `CborDecoder::root_map_to_jsonb` transcodes compact binary CBOR into expanded JSONB text (output ~2x input) with per-string sanitization, yielding ~279 MB/s vs >1.0–1.46 GB/s for zero-copy XML/JSON span scanning.
Reference files used: latency-throughput-playbook.md, zero-cost-abstractions.md, simd-patterns.md
Storage placement decision: Borrowed `&[u8]` input slices + zero-copy `Span` offsets for XML/JSON and caller-owned reusable `Vec<u8>` output buffer for CBOR->JSONB transcoding — avoids DOM tree allocation (`serde_json::Value`) in hot loops.
Change made: Established reproducible multi-KB release throughput benchmarks for all three AWS wire codecs.
Correctness gate: Every parse call verifies non-error completion and expected element/field count (`50` reservations, `80` functions, `2` root CBOR keys).
Performance gate: CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path (pass)
New result: See measured MB/s figures above (XmlCursor 1,006.6 MB/s, JsonCursor 1,464.7 MB/s, CborDecoder 278.7 MB/s).
Delta: Baseline established for regression tracking (first measured release benchmark of all three parsers on ~45 KiB AWS payloads).
Regression threshold: Fail if XmlCursor < 850 MB/s, JsonCursor < 1,200 MB/s, or CborDecoder::root_map_to_jsonb < 230 MB/s on equivalent hardware.
Residual risk: Safe `portable_simd` (`std::simd`) is not yet enabled for `XmlCursor<true>` / `JsonCursor<true>` on x86_64 (`SIMD=false`). No `perf stat` IPC/branch-miss counters were collected in this VM.
```

---

## Verbatim Raw Benchmark Output

```text
$ CARGO_TARGET_DIR=/tmp/uring-target cargo bench --bench hot_path
aws-inventory-uring hot_path release microbenchmarks
====================================================

=== 1. SigV4 Signing: sign_request (alloc) vs sign_request_into (SigV4Scratch) ===
SigV4Signer::sign_request (warm key, empty)        | p50:   10960.3 ns | p95:   19822.6 ns | p99:   20596.5 ns | mean:   13276.4 ns |      91238 ops/s (n=1000x16)
SigV4Signer::sign_request_into (warm, empty)       | p50:   10052.4 ns | p95:   13564.4 ns | p99:   15467.2 ns | mean:   10185.9 ns |      99478 ops/s (n=1000x16)
  => SigV4 empty payload (alloc -> scratch): p50 -8.3% (1.09x speedup, 10960.3 ns -> 10052.4 ns; p99 20596.5 ns -> 15467.2 ns)
SigV4Signer::sign_request (warm key, 4KiB)         | p50:   27281.8 ns | p95:   28925.1 ns | p99:   29510.1 ns | mean:   26786.1 ns |      36655 ops/s (n=1000x8)
SigV4Signer::sign_request_into (warm, 4KiB)        | p50:   26950.8 ns | p95:   28028.5 ns | p99:   28524.2 ns | mean:   25884.1 ns |      37105 ops/s (n=1000x8)
  => SigV4 4KiB payload (alloc -> scratch): p50 -1.2% (1.01x speedup, 27281.8 ns -> 26950.8 ns; p99 29510.1 ns -> 28524.2 ns)
SigV4Signer::sign_request (cold key, empty)        | p50:   14363.2 ns | p95:   15495.5 ns | p99:   16174.0 ns | mean:   13881.6 ns |      69622 ops/s (n=400x4)
  => SigV4 cold key -> warm scratch: p50 -30.0% (1.43x speedup, 14363.2 ns -> 10052.4 ns; p99 16174.0 ns -> 15467.2 ns)

=== 2. Endpoint Resolution: EndpointResolver::resolve vs EndpointCache::resolve_cached ===
EndpointResolver::resolve (allocating)             | p50:     144.1 ns | p95:     148.7 ns | p99:     213.1 ns | mean:     142.3 ns |    6939174 ops/s (n=2000x64)
EndpointCache::resolve_cached (local)              | p50:      58.5 ns | p95:      60.7 ns | p99:      61.6 ns | mean:      59.1 ns |   17098584 ops/s (n=2000x64)
  => Endpoint (alloc -> EndpointCache): p50 -59.4% (2.46x speedup, 144.1 ns -> 58.5 ns; p99 213.1 ns -> 61.6 ns)
SharedEndpointCache::resolve_cached (RwLock)       | p50:      71.6 ns | p95:      74.4 ns | p99:      75.2 ns | mean:      72.4 ns |   13967700 ops/s (n=2000x64)
  => Endpoint (alloc -> SharedEndpointCache): p50 -50.3% (2.01x speedup, 144.1 ns -> 71.6 ns; p99 213.1 ns -> 75.2 ns)
EndpointResolver::resolve_s3 (vhost bucket)        | p50:     299.1 ns | p95:     363.5 ns | p99:     410.8 ns | mean:     304.7 ns |    3343259 ops/s (n=2000x64)

=== 3. Credential Provider: get (clone 1,140-byte token) vs get_arc (Arc) ===
CredentialProvider::get (clone 1,140B token)       | p50:     121.2 ns | p95:     123.7 ns | p99:     190.0 ns | mean:     122.5 ns |    8247423 ops/s (n=2000x64)
CredentialProvider::get_arc (Arc refcount)         | p50:      55.4 ns | p95:      55.5 ns | p99:      55.5 ns | mean:      56.0 ns |   18043417 ops/s (n=2000x64)
  => Credentials (get clone -> get_arc): p50 -54.3% (2.19x speedup, 121.2 ns -> 55.4 ns; p99 190.0 ns -> 55.5 ns)
  session_token_len = 1140 bytes

=== 4. Generated Dispatch Lookup (all 2417 operations, PackedOp=56B, STR_TABLE=72991B) ===
generated_dispatch::lookup (2,417-op sweep)        | p50:     288.9 ns | p95:     294.0 ns | p99:     295.9 ns | mean:     274.5 ns |    3461119 ops/s (n=500x2417)
generated_dispatch::lookup (16-op batches)         | p50:     292.5 ns | p95:     301.2 ns | p99:     318.6 ns | mean:     294.4 ns |    3418803 ops/s (n=4000x16)
generated_dispatch::lookup_packed (16-op)          | p50:     246.4 ns | p95:     257.6 ns | p99:     274.1 ns | mean:     249.2 ns |    4057824 ops/s (n=4000x16)

=== 5. HPACK Dynamic x-amz-security-token Wire Bytes (100 requests) ===
  compress=true  | req 1: 1617 B | req 2..100:  410 B/req ( 40590 B for 99 reqs) | 100-req total:  42207 B
  compress=false | req 1: 1617 B | req 2..100: 1574 B/req | 100-req total: 157443 B
  steady-state per-request wire reduction (req 1 -> req 2..100): 74.64% (1617 B -> 410 B, -1207 B/req)
  100-request cumulative wire reduction (compress=false -> true): 73.19% (157443 B -> 42207 B, -115236 B)
HpackEncoder::encode_request_headers (warm)        | p50:     787.3 ns | p95:     819.8 ns | p99:     967.1 ns | mean:     789.6 ns |    1270093 ops/s (n=2000x32)

=== 6. Wire Parsers Throughput (XmlCursor / JsonCursor / CborDecoder, SIMD=false) ===
XmlCursor<false> (EC2 DescribeInstances)           |  46659 B | p50:    46.35 us | p95:    51.97 us | p99:    53.19 us |   1006.6 MB/s (  960.0 MiB/s)
xml::scan_presence (EC2 DescribeInstances)         |  46659 B | p50:    49.47 us | p95:    51.12 us | p99:    52.07 us |    943.3 MB/s (  899.6 MiB/s)
JsonCursor<false> (Lambda ListFunctions)           |  44873 B | p50:    30.64 us | p95:    31.98 us | p99:    33.61 us |   1464.7 MB/s ( 1396.8 MiB/s)
json::scan_presence (Lambda ListFunctions)         |  44873 B | p50:    34.01 us | p95:    35.37 us | p99:    35.87 us |   1319.6 MB/s ( 1258.4 MiB/s)
CborDecoder::root_map_to_jsonb (CW Metrics)        |  45660 B | p50:   163.84 us | p95:   175.96 us | p99:   181.10 us |    278.7 MB/s (  265.8 MiB/s)
CborDecoder::decode_root_fields (CW Metrics)       |  45660 B | p50:   172.92 us | p95:   180.26 us | p99:   182.33 us |    264.1 MB/s (  251.8 MiB/s)
```
