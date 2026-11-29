# Performance build: execution and measurement contract

This source increment changes the real compiled-catalog engine. The priorities
are transaction amortization, independent graph-lock domains, bounded queued
payloads, safe terminal reconciliation, cold validation cost and warm reuse.
PostgreSQL 18+ is required; the local real-engine fixtures use PostgreSQL 19.
The review's PostgreSQL 16 mock-query measurements remain a separate experiment.

## Run the paths that changed

```sh
cargo build --locked --release --features fleet

# accounts.json contains the account identity or identities to inventory.
./target/release/aws-inventory fleet plan \
  --accounts accounts.json --home-region us-east-1 \
  --role-name InventoryReadOnly \
  --budget deploy/fleet-budget-single-account.json > single-account.json

./target/release/aws-inventory fleet validate --plan single-account.json

# Set INVENTORY_DATABASE_URL through the deployment's secret/environment mechanism.
./target/release/aws-inventory fleet run \
  --plan single-account.json \
  --writer-options deploy/fleet-writer-options.json > fleet-report.json
```

The single-account budget admits one account and 512 page jobs. It uses an 18 GiB
response reservation model so the complete 512-slot window fits, including the
64 KiB per-slot allowance. The fleet starting budget remains separately defined
in `deploy/fleet-budget-16c128g.json`. Change a generated plan deliberately when
switching between these workload shapes.

`fleet validate` reports actual prepared root counts by account, home-region and
regional scope. Expansion is `account + home_region + regional * enabled_regions`.
This excludes bootstrap requests, pagination, retries and parent-derived work;
those cannot be counted from an account list alone.

The executed full-catalog validation for this build reports 1,577 prepared root
stages: 133 account, 10 home-region and 1,434 regional. Across 17 enabled Regions
that is **24,521 root scopes**. The exact output, catalog digest and single-account
plan are recorded in `docs/validation/performance/`. The review's 1,487 / 23,263
figures could not be reproduced from these pinned catalog bytes. Branch expansion
alone does not explain that difference: the current raw base-plan root count is
1,564, with 1,577 after preparation. The empty-listing database probe deliberately
retains 23,263 work rows as a controlled comparison workload.

For repeated requests, start `fleet daemon` once and use `fleet submit`. The
worker keeps the catalog/index, TLS pools, bounded credential providers, quota
contexts and group-commit actors alive. Its queue is for whole operator jobs.
It does not insert one control-queue message per resource. The complete command
and recovery contract is in [fleet-warm-worker.md](fleet-warm-worker.md).

## Write path

The producer reserves a page slot before claiming durable work. It fetches and
decodes a bounded AWS response and builds a typed `PageCommit`. The buffered
store reserves separate payload capacity before placing that page on one of the
writer lanes. An enqueued page retains that capacity independently of its
caller's cancellation. The engine commits a batch atomically and returns the
ordered per-page outcomes after COMMIT.

| Boundary | Default | Hard bound or behavior |
|---|---:|---|
| Writer lanes | 2 | 1–4, account ID modulo lane count |
| Gather size | 32 pages | 256 independently leased pages |
| Gather delay | 1 ms | Configurable, bounded |
| Logical payload per batch | 64 MiB | 64 MiB plus separate count bounds |
| Pending logical payload | 256 MiB | Configurable up to 1 GiB |
| Queue per lane | 128 commands | Configurable up to 4,096 |
| Acknowledgement | After COMMIT | No success on a lost/uncertain reply |
| Stale/invalid member | Atomic rejection | Valid siblings can be isolated after definite rollback |
| SQL/transport error | Conservative failure | No automatic page replay |

Logical payload accounting is not a total RSS bound. It excludes allocator
capacity, transaction staging, driver memory, retained catalog/limiter state and
PostgreSQL buffers. The existing response reservation model and the writer's
separate reservations both matter during cancellation and backlog.

The batch API validates every lease before page effects. Pages cannot share the
same `(sweep, scope)` within a batch. It locks the union of affected graph groups,
rechecks dependencies after lock waits, advances each cursor and flushes the
outbox once. COPY staging is consumed between pages inside the transaction.
The final sweep reconciliation runs once for each sweep made empty by the batch.

Multi-page lease validation uses one bounded array query, with row locks in the
prepared canonical order. A batch composed entirely of terminal pages with no
observations, references, tags or children retains each page's pure authority
validation and advances its queue rows/outcomes in one statement. Those two
phases replace two statements per page with two statements per eligible batch.
Incoming pagination history and incomplete-prefix authority remain unchanged.
The ordinary per-page persistence/advance order remains for mixed and nonterminal
batches, and final absence reconciliation still runs after queue advancement.

The exclusive database-wide compatibility gate is retained for actual sweep
drain, legacy/unsupported cases and bounded retry fallback. Routine reviewed
pages use the shared gate and narrower group locks. Terminal pages that leave
pending work do not enumerate every resource group in the account. Lifecycle
coordination and final outbox ordering still serialize specific short phases.
See the [lock contract](../crates/engine/src/inventory/postgres/CONCURRENCY.md).

`--direct-page-commits` provides a controlled single-page comparison. It uses the
current engine and locks; it is not a substitute for a pinned historical binary
when measuring the complete before/after change. Increasing gather size trades
latency and lock duration for transaction amortization. The default is not a
claim of a universal optimum.

A configured batch size is a maximum. Actual grouping depends on ready-page
arrival rate, caller concurrency, payload/count bounds and the gather deadline;
inspect the writer's successful-batch and page counters. Prepared-page database
benchmarks do not prove that real AWS responses arrive in full batches.
Non-page terminal outcomes still use `finish_scope` in a separate transaction
after the buffered adapter's barrier. Successful empty-page benchmarks therefore
do not establish denied, unsupported or other error-heavy sweep throughput.

## Connection and quota reuse

The AWS client has a bounded authority/scheme pool table, a shared DNS resolver,
shared TLS configuration and one global socket semaphore. A socket owns its
permit through its idle lifetime. To avoid idle sockets blocking new hosts,
socket pressure retires only a pool with no live request lease. Active HTTP/1
bodies and multiplexed HTTP/2 requests remain protected. Report fields include
`connections_opened`, `requests_sent`, `idle_pool_evictions` and
`connection_admission_wait_ns`.

The report's `requests_reused` value is the existing aggregate estimate
`requests_sent - connections_opened`, saturated at zero. Failed handshakes and
connection races mean it is not an exact count of successful requests served
by reused sockets. Inspect raw counters, timeout counts and protocol mix.

Account quota contexts retain pacing and valid cooldowns across warm jobs.
Cancellation, counters and rejected-hint ownership belong to the new job.
Quiescent entries can expire under pressure only after their actual admission
horizons, with additional retention for learned throttling. An entry cap cannot
be multiplied unchecked by 10,000 accounts. The selective-expiry behavior and
bounded 10,000-context model are documented in
[the quota evidence](validation/warm-quota/README.md).

## Reader and export

The `read` commands access native PostgreSQL through a separate read-only pool.
Header pages use keyset continuation and do not execute an exact total count,
load tags, or decode full records. Cursors bind the query and database/catalog
contract. Snapshot export holds one consistent read transaction; live export
can resume from a verified durable checkpoint and explicitly represents changing
current state.

```sh
# Set INVENTORY_READER_DATABASE_URL to the read-only role's connection URL.
./target/release/aws-inventory read page \
  --account 111111111111 --page-rows 256

./target/release/aws-inventory read export \
  --output inventory.jsonl --mode snapshot --projection records
```

Publication never replaces an existing destination. The exporter checks byte
and row bounds, writes and syncs its private partial, verifies restart prefixes
for live mode and reports SHA-256. Details and precise live/snapshot limitations
are in [inventory-read](../crates/inventory-read/README.md).

## Interpreting the 12-second and 10,000-account goals

Using the review's 23,263-request account and an assumed 100 ms of occupied call
time per request, ideal concurrency alone gives `23263 * 0.1 / 16 = 145.4 s` at
16 calls and `23263 * 0.1 / 512 = 4.54 s` at 512 calls. These are optimistic
lower bounds before quotas, serial pagination, retries, bootstrap and storage.

Using the actual prepared root count above instead gives `24521 * 0.1 / 16 =
153.3 s` and `24521 * 0.1 / 512 = 4.79 s`. The same 10,000-account calculation
then takes **13.3 hours at 512 aggregate calls**. These are workload/concurrency
calculations under an assumed call duration, not measured AWS runtimes.

The older 23,263-request comparison gives about 12.6 hours for 10,000 accounts
under the same assumptions. Both calculations exclude database time entirely.
The two-hour figure from a mock transaction rate therefore cannot describe that
whole AWS fleet configuration. More aggregate call concurrency, less work through explicit
selection/incremental collection, lower measured latency, or additional sharded
workers is required to change that bound.

Do not add the AWS and database lower bounds as though the pipeline were serial.
The steady bottleneck is the slowest stage after overlap, and dependency chains
add a separate critical path. Use measured accepted request rate, bytes decoded,
WAL/storage work, real transaction sizes and scope completion counts. Never
convert a one-row commit proxy into full-engine resource throughput.

Local gates are reproducible with `scripts/test-performance.sh`. Recorded
catalog startup, real PostgreSQL commits, reader traversal and CLI fixtures are
separate measurements. None constitutes a live-AWS or target-hardware SLA.
