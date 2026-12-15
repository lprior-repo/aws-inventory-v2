# Inventory performance suite

`cmdb-bench suite` runs a reproducible matrix against the production inventory
libraries. The matrix contains thousands of distinct workloads, selected by
family, profile, substring and deterministic shard. A repetition of one workload
is a sample, not another scenario; assertions are counted separately again.

The runner and fixtures are Rust. Existing `cmdb-bench` commands remain
available. The lightweight build avoids the desktop UI and the complete set of
AWS service dispatch crates, while using the actual core, transport, PostgreSQL
store, writer, reader and exporter.

## Single-account cold sweep

The target is 12 seconds from launching the process to the final durable
PostgreSQL write. Include catalog and credential loading, schema setup, region
discovery, retries and writer drain. Record the external launch-to-exit clock
alongside the internal commit clock. A run that skips coverage, times out or
leaves pending work cannot establish the target.

### Live PostgreSQL timing on Linux

Use an authenticated, read-only AWS profile. This **contacts real AWS
services** across the account's enabled regions. Run on a quiet system with
CPU IDs 0–3 available, a systemd user manager, PostgreSQL 18 tools and
contrib modules, iproute2, GNU time and util-linux. Use a short, private
directory path without spaces and a new label for each run.

```sh
scripts/bench-cold-linux.sh target/release/aws-inventory .local/live-runs run1 "$AWS_PROFILE"
scripts/bench-cleanup.sh .local/live-runs
```

The runner creates a fresh Unix-socket-only PostgreSQL cluster. PostgreSQL
and the collector share four CPUs and a 16 GiB memory limit with swap off.
It does not flush the host DNS cache. Set `INVENTORY_DIAL_RATE` to pin new
connections per second, not requests per second. Set `INVENTORY_URING=1`
to exercise the Linux io_uring transport.

Compare the final row versions committed by 12 seconds, last resource and
scope commit timestamps, exit status and failures in `summary.txt`. The
sampled row count can stabilize before an update commits. Compare counts
and identity hashes in `kinds.txt` before comparing speed. A matching count
after a read-only restart demonstrates persistence, not coverage.

The cleanup command previews eligible data directories. After saving any
database evidence you need, `scripts/bench-cleanup.sh --apply .local/live-runs`
removes only stopped benchmark clusters with matching restart counts. It
leaves logs and reports, skips incomplete runs and refuses a busy root.
Keep all outputs private.

### Resource model

* CPU work uses the configured account workers, defaulting to available
  parallelism. Eight cores supply at most 96 core-seconds over 12 seconds,
  including kernel work and PostgreSQL if they share those cores.
* The standalone sweep creates no connection semaphore and sets no
  descriptor, local-port or memory-based admission ceiling. New connections
  are paced using measured setup latency. Pooled requests do not wait for a
  new connection slot. The kernel can still reject a connect or exhaust file
  descriptors. The idle pool retains reusable connections per origin.
* Standalone workers request up to 256 leases per database transaction and
  continue claiming as long as work is visible. Many batches can be active
  concurrently. Continuation staging can overlap the previous commit.
  A successor cannot commit before its predecessor.
* Fleet workers still share their configured page slots. Network fixture
  tests may opt into a finite socket budget explicitly. The production
  HTTP default is `None`. AWS retry policies, response-size validation,
  deadlines and the PostgreSQL pool remain active.

### What would have to fit

With 24,511 attempts and two seconds spent outside collection, the remaining
ten seconds require 2,451.1 attempts per second. Each serial token chain
also needs to finish inside the remaining time. Increasing concurrency
can raise contention, timeouts and throttling. Count every failure and
compare the stored resource identities before interpreting a shorter run.

In the two higher-coverage 17-region reference runs, 220 of 23,893 scopes
recorded 555 continuation digests. The longest chain had 14 digests. The
last recorded scope in both runs was EC2 DescribeReplaceRootVolumeTasks
with three digests. Scope timestamps do not isolate network time, queueing
or database time. The standalone scheduler gives that operation and roots
with downstream consumers earlier access on cold sweeps. This is a hypothesis
to check against other accounts. The priority applies only to roots without
completion history. Established timestamps retain oldest-first ordering.

The first open of a database created before this change adds a default-false
`work_queue.early_start` column and replaces the pending-work index in the
same transaction. It preserves queued work. Run that upgrade while the queue
is idle. The migration requests an exclusive table lock with `NOWAIT` and
can return PostgreSQL error 55P03 if another transaction holds a conflicting
lock. Retry after that transaction finishes.

To check the pagination hypothesis on a retained sweep, compare terminal
observation times with persisted continuation counts. Bind the sweep ID as
the psql variable `sweep_id`. Results exclude unclaimed roots. Only accepted
token digests are counted, so the counts do not capture every attempted call.

```sql
WITH chains AS (
    SELECT sweep_id, scope_key, count(*) AS tokens
    FROM inventory.work_tokens
    WHERE sweep_id = :'sweep_id'
    GROUP BY sweep_id, scope_key
), outcomes AS (
    SELECT coalesce(tokens, 0) AS tokens, observed_at
    FROM inventory.scope_outcomes
    JOIN inventory.work_queue USING (sweep_id, scope_key)
    LEFT JOIN chains USING (sweep_id, scope_key)
    WHERE sweep_id = :'sweep_id' AND generation > 0
)
SELECT tokens, count(*) AS scopes,
       max(max(observed_at)) OVER () - max(observed_at) AS ms_before_last
FROM outcomes
GROUP BY tokens
ORDER BY tokens;
```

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

## Local verification with Moon

Run correctness and smoke checks on the machine doing the verification. The
repository does not configure hosted GitHub Actions. For performance comparisons,
keep before/after runs on the same controlled machine and record its platform.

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

### Claim selection under concurrent leases

Use a disposable PostgreSQL server with `INVENTORY_POSTGRES_URL` set.
The generated queues include pending, active, expired and terminal rows.
A second connection locks selected keys. Compare the claimed keys against
the first eligible, unlocked rows in priority order. The dense plan checks
also cover mixed states and equal-priority keys.

```sh
PROPTEST_CASES=1024 cargo test --locked -p inventory-engine --lib -- \
  claim_plans --include-ignored --test-threads=1
cargo test --locked -p inventory-engine --test it -- \
  postgres_work:: postgres_claim_index:: postgres_claim_probe:: --include-ignored --test-threads=1
scripts/verify-tla.sh specs/tla/work_queue_lease
```

### Projection acknowledgement and replay checks

Use a disposable PostgreSQL 18 server with `INVENTORY_POSTGRES_URL` set.
The first diagnostic seeds 1,000 resources and times two groups of 500
acknowledgements, first individually and then as one transaction. It reports
database time only. The second check needs a fresh, empty FalkorDB on
loopback with persistence disabled. It injects a failed SQL commit and a
failed snapshot read in a disposable database, then checks replay against
the actual graph. Stop the disposable servers after testing.

```sh
cargo test --locked -p inventory-engine --test it \
  compare_single_and_grouped_projection_acknowledgements -- --ignored --nocapture
INVENTORY_TEST_FALKORDB_PORT=16379 cargo test --locked -p inventory-engine --test it \
  failed_batch_commit_replays_all_delivered_nodes_without_duplicates -- --ignored
cargo test --locked -p inventory-engine --test it projection_ack_batch -- --ignored
scripts/verify-tla.sh specs/tla/projection_outbox
```

The runner sends graph operations in order. A single transaction removes up
to 1,000 successfully delivered entries whose key and revision still match.
A failed commit leaves the entire group queued. A failed graph write or
snapshot read leaves that entry and all later entries queued. Full rebuilds
use a separate transaction that records the destination with the marker.

On the initial load, up to 64 resource keys can take one graph write. The
store verifies in one snapshot that every resource exists, has a valid
content hash and has no tags, incoming edges or outgoing edges. The graph
checks for existing keys before creating the group. Existing nodes and mixed
groups use normal reconciliation. A receipt must name each submitted key
exactly once. The failed-commit test above also verifies 1,000 isolated
resources through durable acknowledgment and reads the resulting graph.

### Check emulator regional isolation

With the AWS CLI, jq and `INVENTORY_EMULATOR_BINARY` installed locally, run
`scripts/check-emulator-regions.sh`. The script starts its own authenticated
loopback emulator and uses only its temporary credentials and CA. It creates
an ECS cluster in us-east-1 and lists clusters in two signing regions.
The us-east-1 listing must include the cluster and us-west-2 must omit it.
Version 1.0.348 returned the same ARN in both listings. This is a diagnostic
for the emulator. Keep the all-region benchmark and ARN checks enabled even
when this diagnostic fails.

### Strict native emulator seeded sweep gate

This opt-in ignored integration test seeds the native inventory test fixtures plus the Control Tower landing zone into the pinned AWS emulator, then
runs one full catalog sweep in `us-east-1`. It times from collector process
launch through process exit. After timing, the test verifies seeded resources,
edges and stored scope outcomes against the emulator probe report. Database
creation, emulator startup, and fixture seeding are outside the timed interval.
The gate requires collector exit zero and a time strictly below 12 seconds.
An exit with unsupported, failed or inaccessible scopes cannot pass even when
the stored outcomes agree with known emulator limitations. It prints one JSON line
with elapsed time and checked fixture/oracle/scope counts. This measures the
repository's finite seeded emulator workload, not an arbitrary real account or
all AWS resources.

Build `aws-inventory` with fleet support and set `INVENTORY_POSTGRES_URL` to a
PostgreSQL 18+ administrative URL with `CREATEDB` permission. Then run:

```sh
INVENTORY_EMULATOR_BINARY="$HOME/.local/share/aws-inventory-runtimes/emulator/unpacked/opt/aws-emulator/bin/aws-emulator" \
INVENTORY_COLLECTOR_BINARY="$PWD/target/release/aws-inventory" \
cargo test --locked --release -p inventory-harness --features native-emulator-tests \
  --test integration seed_inventory::given_all_native_seed_oracles_when_benchmark_gate_runs_then_full_sweep_finishes_under_budget \
  -- --ignored --exact --nocapture
```

The ordinary correctness integration remains separately available as
`seed_inventory::given_all_native_seed_oracles_when_collector_sweeps_then_postgres_contains_every_exact_key_and_edge`.
The benchmark emits schema `aws-inventory.emulator-sweep-benchmark.v1`; preserve
that JSON output with machine, emulator, and commit metadata when comparing runs.
Repeated independent runs on the same host are needed for a stable performance
claim; the strict gate itself is a single-run acceptance check.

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
target/release/cmdb-bench sweep --collector target/release/aws-inventory --profile full --runs 5 --require-under-ms 12000 --out target/full-sweep.tsv
```

The optional `--require-under-ms` gate requires the full profile without
service filters or a proxy. It removes the usual `us-east-1` collection filter
for baseline, cold and warm runs so the collector discovers every enabled
emulator region. Fixtures are still seeded in `us-east-1`. The TSV records
`sweep.regions` and comparison rejects mismatched region selections by default.
By default, every cold and warm collector process must exit
successfully and take strictly less than the requested time. The benchmark
also requires seed parity and rejects zero-duration samples. The TSV records
`sweep.strict_budget_ms` and `sweep.budget_passed`. Capture standard output
for diagnosis. The runner only writes `--out` when both collector processes
succeed. An incomplete latest sweep fails parity even when a previous sweep
finished successfully. After each cold and warm process, the verifier checks
the seeded identities and relationships before another sweep can update the
observation markers. Each endpoint's kind and ID must resolve to exactly one
account and region in the oracle. Both endpoints must have been observed in
that sweep, and the stored relationship must match their full identities,
direction and relation. This checks the current relationship snapshot.
Unchanged edges can survive from a previous sweep. The database does not
record which invocation wrote each edge. Publication eligibility is
evaluated separately.

### Cold command to durable inventory

Use `--database-only` with `--require-under-ms 12000` to measure how long
a newly launched collector takes to populate an empty PostgreSQL database.
On Linux the following launcher runs PostgreSQL, the emulator, and the
collector together on eight physical cores with a 64 GiB memory limit and
swap disabled. It requires an unprivileged user with a systemd user manager,
PostgreSQL 18 tools, and the installed local emulator and graph runtimes.

```sh
cargo build --locked --release -p aws-inventory --features fleet --bin aws-inventory
cargo build --locked --release -p inventory-harness --bin inventory-harness
cargo build --locked --release -p cmdb-bench --no-default-features --features collector
scripts/bench-full-linux.sh --smoke
scripts/bench-full-linux.sh target/release/aws-inventory target/cold-account --runs 3 --database-only
```

Use a fresh output directory on native disk for each invocation. Read
`P1.cold_wall_ms` and `sweep.budget_passed` together. The clock starts just
before spawning each collector and stops at process exit. This includes
catalog loading, authentication, schema setup, discovery, all inventory
writes, the durable projection outbox, finalization, reporting and shutdown.
Exit time gives an upper bound on time to the final commit. Each cold run
gets a fresh database. The server and seeded emulator are already running.
The launcher does not evict the kernel page cache or time fixture setup.

The collector receives no graph endpoint in this mode. Queued projections
can remain. Every cold run must finish in less than 12,000 ms with fsync
and synchronous commits enabled. Cold and warm runs must both succeed and
pass the inventory checks. Warm timing is diagnostic. The default mode
also times graph delivery and checks the warm time against the budget.
The `sweep.target` header distinguishes the two measurements.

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
