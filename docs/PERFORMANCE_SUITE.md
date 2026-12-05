# Inventory performance suite

`cmdb-bench suite` runs a reproducible matrix against the production inventory
libraries. The matrix contains thousands of distinct workloads, selected by
family, profile, substring and deterministic shard. A repetition of one workload
is a sample, not another scenario; assertions are counted separately again.

The runner and fixtures are Rust. Existing `cmdb-bench` commands remain
available. The lightweight build avoids the desktop UI and the complete set of
AWS service dispatch crates, while using the actual core, transport, PostgreSQL
store, writer, reader and exporter.

## Build once

Run these commands from the repository root. Fetch LFS **before compiling** the
bootstrap: several catalog inputs are embedded into its executable.

```sh
git lfs install --local
git lfs pull
git submodule update --init --depth 1 -- .local/aws-models
cargo +1.100.0 run --locked --release -p inventory-harness --no-default-features --bin inventory-catalog-bootstrap -- --root .
cargo +1.100.0 build --locked --release -p cmdb-bench --no-default-features
```

Use release builds for performance measurement. The report records compiler,
profile, optimization level, debug settings, profile environment overrides,
target, CPU features and Rust flags. Use the same build command and Cargo
configuration for paired measurements: these fields do not reconstruct the
complete transitive feature graph or every `--config` override. The existing default build retains
the collector and desktop commands; `--no-default-features` is the smaller build
for this suite. `--features collector` enables the existing end-to-end collector
benchmark; `--features desktop` also enables UI layout cases.

## Start with the complete catalog and smoke run

```sh
target/release/cmdb-bench suite list --profile full --family all --out target/perf-catalog
target/release/cmdb-bench suite run --profile smoke --family cpu,network --samples 5 --warmup 1 --out target/perf-smoke-001
```

`list` prints a machine-readable manifest and writes `manifest.json`. It does
not execute benchmark cases. Its `catalogued`, `selected`, and `family_counts`
fields are the authoritative case counts for the selected build.

The lightweight build currently enumerates the following distinct scenarios:

| Profile | CPU | Network | PostgreSQL | Total |
|---|---:|---:|---:|---:|
| Smoke | 31 | 10 | 11 | 52 |
| Standard | 252 | 210 | 242 | 704 |
| Full | 1,096 | 974 | 966 | 3,036 |
| Soak | 1,452 | 974 | 1,456 | 3,882 |

These are registered workloads, not a claim that every workload has been run on
every platform. Enabling `desktop` adds the corresponding hierarchy-layout cases.

The runner refuses to overwrite a previous run. Give each run a new directory.
By default it selects CPU and network cases, so ordinary local smoke runs need
neither AWS credentials nor a database. Requesting the database family requires
an available administrative PostgreSQL capability; a missing requirement fails
explicitly before benchmark execution.

## What the families measure

| Family | Production paths | Important dimensions and oracles |
|---|---|---|
| CPU | Internal record encoding, borrowed validation, materialization, hashing, filtered hashing, field lookup and `RecordBuilder` | Field count, value width, nested/mixed/text shape, lookup position, malformed/truncated input; exact decoded values and independent hash/key expectations |
| CPU | Resource identity, tag normalization, IAM trust parsing | Identifier length, tag order, Unicode, statement/principal count, encoded/raw trust documents; exact normalized output |
| CPU | Runtime catalog decoding, execution-index construction, name lookup and dependency consumers | Real compiled catalog; existing and missing names; indexed and named consumers; matching topology and deterministic work counters |
| CPU | Graph query construction, optional desktop hierarchy layout | Node/edge counts, identifier lengths and escaping; query content and structure; optional layout checks |
| Network | `inventory_sdk_runtime::shared_http_client` | Actual HTTP/1.1, TLS 1.3 + HTTP/1.1, and TLS 1.3 + HTTP/2 over loopback; exact status, protocol, request identity and complete body |
| Network | Production connection admission and pools | Warm/cold pools, new clients, reconnects, 1/4/16 origins, concurrency 1/8/32/64/128, socket-cap pressure; accepted connections and actual TLS full/resumed handshakes |
| Network | Response consumption and error handling | Empty/1 KiB/64 KiB bodies, 0/5/25 ms server response delay, deterministic 429/503 patterns; exact successful/error request counts |
| Database | `PgStore` singleton and atomic batch commits, bounded `inventory-writer` | Page size/depth, scopes, concurrent producers, writer lanes/batches, flush interval, pool size, COPY threshold; inserted/changed/replayed content and durable acknowledgements |
| Database | `inventory-read` keyset queries | First/deep/all pages, account/tag/name filters, page width; exact membership, ordering, uniqueness, hashes and tags |
| Database | Exporter and readiness | Header/record exports, snapshot/live reads; fully consumed output and byte/content oracles; schema/index creation through ingestion, `ANALYZE` and first consumed query in the readiness case |
| Database | Lifecycle and reader/writer overlap | Empty completion, failed/truncated terminal outcomes, second-miss retirement and projection tombstones; stable pre-update snapshots and exact post-update state |

The dimensions are specific to each family. A connection setting does not create
additional CPU scenarios. COPY variants apply to work that can actually take a
different write path. A first-page read identical to the complete read is not
counted a second time.

## Profiles and sharding

| Profile | Purpose |
|---|---|
| `smoke` | Small representative set across the implemented operations and transport modes |
| `standard` | Wider routine matrix suitable for repeated development and CI runs |
| `full` | Thousands of parameter combinations; use independent shards for large sweeps |
| `soak` | Larger datasets and 8,192 network requests per scenario; filter and shard deliberately |

All cases are finite and validate their sizes before allocating fixtures or
starting I/O. The suite has an upper bound of 50,000 registered scenarios,
100 measured samples, 10 warmups and 128 runtime worker threads. The default is
five samples, one warmup and four Tokio workers. A worker handles one scenario
at a time; scenarios are never run concurrently in the same suite process.

Before starting workers, the runner budgets retained observations and the report.
It allows at most one million raw operation latencies per case across measured
samples, four million per run, and a conservative 240 MiB report estimate.
An oversized selection fails before execution with guidance to reduce samples,
filter cases or add shards. The full profile with five samples fits these bounds.
Network soak with five samples needs sharding; sixteen shards fit. The largest
database soak cases allow at most 31 measured samples even when sharded; the
usual five samples fit the per-case limit.
Warmup observations are checked and discarded rather than retained in the report.

```sh
target/release/cmdb-bench suite run --profile full --family cpu --shard-index 0 --shard-count 8 --samples 5 --out target/cpu-shard-0
target/release/cmdb-bench suite run --profile standard --family network --workers 8 --samples 10 --out target/network-8-workers
target/release/cmdb-bench suite run --profile soak --family network --filter reconnect --samples 3 --warmup 0 --timeout-secs 3600 --out target/network-reconnect-soak
```

Shards are zero-based. The shard hash depends on the stable scenario ID, so a
fixed shard count partitions the entire selection without duplicates. The seed
controls fixture generation and execution order. Identical seeds reproduce the
order; the shuffled order reduces a fixed ordering bias but does not eliminate
thermal or system noise.

The ordinary deadline is 300 seconds for the entire scenario process, including
setup, warmups, measurements and normal worker cleanup. Soak defaults to 3,600
seconds. After that deadline the parent allows up to 15 seconds to reap the
worker and 60 seconds for registered database cleanup. A
25 ms delayed response with 8,192 requests and concurrency one necessarily takes
at least 204.8 seconds per sample. Configure the whole-case deadline for the
complete sample count, not a single request.

Do not run performance shards simultaneously on the same host when comparing
latency or throughput. Shards are for separate machines or sequential runs.

## PostgreSQL: fresh databases and durable work

The production workspace requires PostgreSQL 18 or later. The suite validates
the actual version and requires `fsync`, `synchronous_commit` and
`full_page_writes` to be enabled. Its database fixture uses the real catalog and
typed schema; setup can be a substantial fraction of the total suite duration.

On Unix, put PostgreSQL 18+ `initdb` and `pg_ctl` on `PATH`, then use the existing
native fixture through the lightweight benchmark binary:

```sh
target/release/cmdb-bench suite postgres-fixture -- target/release/cmdb-bench suite run --profile smoke --family database --samples 3 --warmup 0 --out target/database-smoke-001
```

The native fixture starts a private loopback server with verified TLS, configures
the schema-lock budget, passes its administrative URL to the child and stops
the server when that command exits. Run it as a non-root user.

Alternatively, supply `INVENTORY_POSTGRES_URL` for a disposable PostgreSQL server
and run `suite run --family database`. The role needs permission to create and
drop the suite's temporary databases. This works with an externally provisioned
server on Windows too. The URL is passed through the environment and is not a
report field or command-line argument.

Each sample creates its own database. Its generated name is durably recorded as
`pending` before database creation starts and changed to `owned` only after the
server confirms CREATE succeeded. Normal completion drains writers, closes readers
and drops that owned database. A duplicate or otherwise ambiguous CREATE remains
pending and is never guessed to be ours. If the worker times out, the parent kills
and reaps it. Confirmed-owned databases are settled and dropped from that worker's
durable ledger after validating the PID and creation window; pending ambiguous
creates have only their exact registered creation session terminated before the
parent checks whether their database exists. A remaining pending database is
preserved, identified in an explicit incomplete-cleanup error, and never inferred
to be ours or automatically dropped. This includes a worker killed after CREATE
succeeds but before its ownership confirmation becomes durable. Cleanup failures
fail the case. Cancellation stops further intake, reaps the current child,
completes confirmed database cleanup and retains the run report.

The data-plane fixture uses the existing deterministic DynamoDB ListTables resource
shape with the complete catalog schema installed. It covers typed records, claims,
tags, reads, exports and retirement; it does not exercise every resource kind or
edge/facet fanout. `overlap_window_ns` measures overlapping writer and reader
phases, not proof that an individual SQL commit and page fetch ran simultaneously.

The loaded/analyzed/vacuumed read states are distinct. Controlled read fixtures
disable autovacuum on the measured resource tables; write/readiness/lifecycle
cases retain server defaults. `ANALYZE` or `VACUUM (ANALYZE)` is explicit for the
corresponding case. A fresh database is not a claim that the OS page cache or
physical disk is cold.

## Timing boundaries and output

Each manifest entry includes a description, work unit and exact timing boundary.
Fixture generation is outside component measurements. CPU cases measure bounded
batches and use `black_box`; intermediate output destruction remains in the
timed batch. Network cases exclude peer/certificate setup and optional warm
preflight, while their cold-client mode explicitly includes client construction.
Write timing continues through the acknowledged commit. Read timing continues
through consumption of the returned data. The readiness case includes schema
and index construction, ingestion, `ANALYZE`, and the first verified query.

Files in a run directory:

| File | Contents |
|---|---|
| `manifest.json` | Complete selected workload definitions and measurement contracts |
| `results.jsonl` | One flushed result per finished scenario, retained if a later scenario fails |
| `report.json` | Environment, provenance, exact counts, raw samples, summaries and limitations |
| `summary.md` | Human-readable scenario results |
| `workers/<n>/` | Worker request/result, stdout/stderr diagnostics and temporary database ledger |

Reports distinguish catalogued, selected, executed, passed, failed, timed-out,
skipped and cancelled cases. A case cannot pass with zero elapsed time, zero
completed work, no correctness checks, a missing sample, a different amount of
work between repetitions, or a summary that disagrees with its raw observations.

The batch wall-time distribution describes complete samples. The separate
`operation_latency` distribution contains actual per-operation observations supplied by the
workload, including individual HTTP requests and database operations. No
per-request p99 is fabricated from batch averages. Nearest-rank empirical p95
requires at least 20 observations; p99 requires at least 100. Smaller datasets
report those fields as unavailable. The report preserves the raw values so a
separate statistical analysis can use an appropriate model.

Linux worker resources include process-lifetime peak RSS and kernel I/O/context
switch counters. That scope includes setup and warmup and excludes the separate
PostgreSQL server. Unsupported resource measurements are unavailable, not zero.
The binary digest, lockfile digest, catalog digest, observed Git revision and
worktree state are recorded. The binary digest is the exact executable identity;
the observed checkout revision alone is not proof of an executable's source.

## Baseline comparison

Run the baseline and candidate sequentially on the same controlled host, with
the same catalog, lockfile, worker count, seed, warmup policy and build settings.
Alternate their order on subsequent repeats if thermal drift is a concern.

```sh
target/release/cmdb-bench suite compare --baseline target/before/report.json --candidate target/after/report.json --max-regression-percent 10 --min-absolute-ns 10000 --min-samples 5 --out target/comparison
```

The comparison refuses incomplete reports, duplicate/missing scenarios,
incompatible schema, different workloads or timing boundaries, changed
completed work, invalid summaries, and mismatched environment/configuration.
It also refuses changed compiler, profile, features, machine identity,
database settings, catalog or lockfile. Dependency-update experiments therefore
need a deliberately reviewed measurement protocol; they are not silently
accepted as the same baseline.

A regression requires **both** a median increase above the relative limit and
an increase above the absolute floor. This is a deterministic threshold guard,
not a statistical significance test. The comparison also reports observed p99
and RSS values for inspection; it does not silently apply the timing threshold
to different units. With thousands of cases, rerun suspected regressions on the
controlled host before attributing them to code.

Exit codes: zero means the configured thresholds passed; one means a threshold
was exceeded; two means the reports could not be compared. `--advisory` keeps
threshold results visible but returns zero for regressions. It never overrides
an incompatible or invalid report. `CMDB_BENCH_MACHINE_ID` can supply an explicit
machine identity for paired runs on systems without a discoverable host ID.
Use the same value only for the same controlled execution environment.

## CI and Moon

`.github/workflows/performance-suite.yml` supplies a correctness job plus release
smoke runs on Linux x86-64, Linux ARM64, macOS and Windows. Manual dispatch runs
the standard or full matrix in eight shards per family. PostgreSQL shards run
inside the owned TLS fixture. Jobs upload raw reports and diagnostics even when
a case fails. Hosted timing results are advisory; correctness and completion
failures still fail the job.

```sh
moon run aws-inventory:perf-check
moon run aws-inventory:perf-test
moon run aws-inventory:perf-list
moon run aws-inventory:perf-smoke
```

The Moon tasks use the same Rust commands and do not cache benchmark results.
Use a new output path for repeated smoke measurements through the direct CLI.

## Coverage boundaries and existing companion lanes

This matrix establishes component behavior and measurements. It does not prove
an account finishes within a specific time, exhaustively test every AWS
operation, compare Tokio against io_uring runtimes, isolate AWS-LC against other
TLS implementations, or measure AWS rate-limit behavior.

The loopback peer shares CPU with its client. Its response delay is a server
delay, not a WAN RTT simulation. The network driver is a finite closed-loop
workload: raw request latency starts at admission, and total job wall time
captures completion. It does not claim an open-loop arrival-rate SLO. Raw
429/503 response scenarios verify transport behavior, not SDK retry policy.

Use the existing lanes for the rest of the system:

| Concern | Existing lane |
|---|---|
| Full collector, emulator, graph projection and account readiness | `cmdb-bench sweep`, plus [fleet end-to-end verification](FLEET_E2E.md) |
| Official SDK versus generated JSON/XML decoding, request encoding and signing | [fastpath workspace](../bench/fastpath/README.md) and its existing platform workflow |
| Scheduler completion/claim behavior | `cargo test --release -p inventory-sweep benchmark_ready_completion_claims -- --ignored --nocapture` |
| Real account endpoints, permissions, service-specific behavior and quotas | [disposable AWS verification](DISPOSABLE_AWS_E2E.md) and the live-account runbook |
| Native graph server plans and traversal | Existing opt-in `inventory-graph` Falkor integration tests |
| Allocation counts, CPU instructions, cache misses and flamegraphs | An external allocator/hardware profiler on a controlled worker; these are not reported as collected by this suite |

The existing full-sweep lane remains available with its current arguments:

```sh
cargo build --locked --release -p cmdb-bench --no-default-features --features collector
target/release/cmdb-bench sweep --collector target/release/aws-inventory --profile full --runs 5 --out target/full-sweep.tsv
```

That lane has its own emulator, graph, administrative PostgreSQL and collector
requirements. Its output must accompany a whole-account performance claim;
component throughput alone is insufficient.

## Methodology references

- [Criterion timing-loop documentation](https://bheisler.github.io/criterion.rs/book/user_guide/timing_loops.html): setup/destruction boundaries and explicit measurements.
- [Criterion FAQ](https://bheisler.github.io/criterion.rs/book/faq.html): hosted-runner noise, repeated comparisons and false detections in large suites.
- [PostgreSQL EXPLAIN documentation](https://www.postgresql.org/docs/18/using-explain.html): diagnostic execution plans are distinct from client-observed latency.
- [HdrHistogram](https://github.com/HdrHistogram/HdrHistogram): latency samples and coordinated-omission assumptions.

Implementation references read from the Holzman Rust skill:
`latency-throughput-playbook.md`, `runtime-performance-architecture.md`,
`zero-cost-abstractions.md`, and `nasa-jpl-standards.md`. Async review references:
`benchmark-patterns.md`, `structural-correctness.md`, and
`cancellation-safety.md`. These guide the bounded, safe Rust harness; they are
not a claim that an entire repository-wide assurance/tooling gate has run.
