# Fleet collection through durable SQL and snapshot exports

`aws-inventory fleet e2e` runs the existing fleet collector, settles its owned
database writer, closes the write pool, refreshes selected planner statistics,
verifies a native SQL read for every account selected by the plan and shard,
and exports those accounts into checksummed snapshot files. The command writes
a durable report that separates these phases.

The collector, credential providers, SigV4 transport, pagination, quotas,
account fences, native PostgreSQL store, and record exporter are the same
implementations used by `fleet run`, the warm daemon, and `read export`.

## Build and reproduce the local end-to-end run

Build with the pinned Rust 1.100 toolchain. The native read/export contract
requires PostgreSQL 18 or newer; this continuation was exercised on PostgreSQL
19.0. The old PostgreSQL 16 mock-query measurements are a separate experiment.
Cargo uses the checked-in lockfile and normal dependency downloads.

```sh
cargo build --locked --release --features fleet --bin aws-inventory
```

The functional suite launches the actual executable with isolated synthetic
credential profiles, a bounded local TLS AWS-protocol peer, and real PostgreSQL.
With PostgreSQL client/server programs, OpenSSL, and Python 3 on `PATH`, run:

```sh
scripts/with-postgres-tls-fixture.sh \
  cargo test --locked --release -j3 -p aws-inventory --features fleet \
  --test fleet_e2e -- \
  --ignored --skip fleet_throughput_probe --test-threads=1 --nocapture
```

The wrapper creates a fresh cluster, uses certificate-verified TLS, enables
`fsync`, full-page writes, and synchronous commit, binds only loopback, and stops
its owned server when the child exits. It deletes successful temporary fixtures
and retains diagnostics when the child fails. Run it as an unprivileged OS user;
`initdb` does not run as root. `INVENTORY_TEST_PG_PORT` selects a different unused
port; its default is 55432. The fixture's local trust-authenticated role is for
synthetic integration testing.

With an existing dedicated test PostgreSQL server, set
`INVENTORY_POSTGRES_URL` to an administrative URL with `CREATEDB`, then run the
same Cargo command directly. The harness creates and drops its own databases.
`scripts/test-fleet.sh` also includes the new functional cases.

These fixtures prove the executable's local end-to-end behavior, including
injected retries and failures. They do not make calls to a live AWS account.
The target 16-core / 128-GB machine is a separate performance validation target.

## Run against a configured AWS account

Start with an existing **read-only** AWS profile for the intended account and
one enabled Region with a known EC2 instance, if available. The smoke test
uses `DescribeInstances`, `DescribeRegions` and `GetCallerIdentity`. The
collector does not provision AWS resources or change IAM. A cross-account run
needs an already configured role; see [fleet credentials](fleet-execution.md#build-and-run).

From the repository root, build the CLI as above. If `catalog/aws-api.catalog`
is missing, follow the [catalog bootstrap instructions](../README.md#build).
Run the blocks below in the same shell. Set `AWS_INVENTORY_PROFILE`,
`TARGET_ACCOUNT_ID` and `AWS_INVENTORY_HOME_REGION` to your test values first.
If the profile uses SSO, sign in with `aws sso login --profile
"$AWS_INVENTORY_PROFILE"` first. Stop if the identity check fails.

```sh
actual_account="$(aws sts get-caller-identity --profile "$AWS_INVENTORY_PROFILE" \
  --region "$AWS_INVENTORY_HOME_REGION" --query Account --output text)" &&
  test "$actual_account" = "$TARGET_ACCOUNT_ID"
```

Create a private workspace for the plan, reports and exports:

```sh
umask 077
mkdir -p .local/runs
work="$(mktemp -d "$PWD/.local/runs/live.XXXXXXXX")"
bin=./target/release/aws-inventory
printf '["%s"]\n' "$TARGET_ACCOUNT_ID" > "$work/accounts.json"
printf '{"max_rps_milli":10000}\n' > "$work/budget.json"
```

### PostgreSQL on this machine

Use a dedicated database on PostgreSQL 18 or newer. On a remote server, set
`INVENTORY_DATABASE_URL` to a dedicated database owner's URL with
`sslmode=verify-full` and the correct CA; keep credentials out of shell
history and process arguments. Skip the block below if using that server.

For a private local server on Linux, run the following as a non-root user with
`initdb`, `pg_ctl` and `createdb` on `PATH`. Trust authentication is confined
to the owner-only Unix socket directory; there is no TCP listener. The database
and its log stay under `$work` for inspection.

```sh
socket_dir="$(mktemp -d /tmp/awsinv.XXXXXXXX)"
initdb -D "$work/pgdata" -U inventory \
  --auth-local=trust --auth-host=reject --encoding=UTF8 --locale=C
pg_ctl -D "$work/pgdata" -l "$work/postgres.log" \
  -o "-c listen_addresses='' -c unix_socket_directories=$socket_dir" -w start
createdb -h "$socket_dir" -U inventory inventory_smoke
export INVENTORY_DATABASE_URL="postgresql://inventory@localhost/inventory_smoke?host=$socket_dir&sslmode=disable"
```

### One-Region smoke test

```sh
"$bin" fleet plan --accounts "$work/accounts.json" \
  --home-region "$AWS_INVENTORY_HOME_REGION" --region "$AWS_INVENTORY_HOME_REGION" \
  --source-profile "$AWS_INVENTORY_PROFILE" --service ec2:DescribeInstances \
  --budget "$work/budget.json" > "$work/smoke-plan.json"
"$bin" fleet validate --plan "$work/smoke-plan.json"
"$bin" fleet e2e --plan "$work/smoke-plan.json" --output-dir "$work/smoke-001"
```

The output directory must not already exist. Inspect the final report and
verify checksums before expanding the test. If collection is partial (exit 2),
SQL and exports can still be usable; inspect `fleet.json` for account outcomes.
SQL readiness alone does not prove that a known instance was collected.

```sh
(cd "$work/smoke-001" && sha256sum --check checksums.sha256)
cat "$work/smoke-001/e2e.json"
"$bin" read page --database-env INVENTORY_DATABASE_URL \
  --account "$TARGET_ACCOUNT_ID" --region "$AWS_INVENTORY_HOME_REGION" --page-rows 10
```

### Broad single-account test

Once the smoke test returns exit 0 and the expected records are present, point
`INVENTORY_DATABASE_URL` at a **different empty database** for the broad run.
This keeps smoke observations and resume state out of the broad test. If using
the local server, switch databases with:

```sh
createdb -h "$socket_dir" -U inventory inventory_full
export INVENTORY_DATABASE_URL="postgresql://inventory@localhost/inventory_full?host=$socket_dir&sslmode=disable"
```

```sh
"$bin" fleet plan --accounts "$work/accounts.json" \
  --home-region "$AWS_INVENTORY_HOME_REGION" --source-profile "$AWS_INVENTORY_PROFILE" \
  --budget "$work/budget.json" > "$work/full-plan.json"
"$bin" fleet validate --plan "$work/full-plan.json"
"$bin" fleet e2e --plan "$work/full-plan.json" --output-dir "$work/full-001"
```

Verify `full-001/checksums.sha256` and inspect `full-001/e2e.json` using the
same checks as for `smoke-001`.

Omitting `--service` selects all reviewed callable operations; omitting
`--region` selects all enabled Regions for regional work. This is not a claim
of every AWS API or resource type. The role must cover the selected operations;
see the [read-only policy guidance](../README.md#deploy-the-read-only-role)
before interpreting permission failures. Both examples use the default
16-call account window and cap admission at 10 requests/second per quota
bucket, not across all AWS services combined. Tune only after checking
permissions, coverage and actual quotas.

For a retry, use the same plan, database and catalog with a new output
directory. `--resume if-present` is the default; it resumes eligible remaining
work or starts the next sweep when appropriate. `--resume fresh` requests a
new sweep under the store's active-work rules.

When finished inspecting the local database, stop the server with
`pg_ctl -D "$work/pgdata" -m fast -w stop` and remove the now-empty socket
directory with `rmdir "$socket_dir"`. Keep the live data private.

The optional `fleet-writer-options-200.json` sets a 200-item ceiling with two
writer lanes, 64 MiB per batch, a 256 MiB pending-payload limit, and a 1-ms
flush timer. `max_batch_pages` and `queue_pages_per_lane` count terminal scope
finishes as well as pages; byte and row bounds can force smaller batches.

## Output contract

| Artifact | Meaning |
| --- | --- |
| `invocation.json` | Initial run identity with `status: running`; its presence alone is not completion. |
| `fleet.json` | The existing collector's account outcomes, transport counters, quota state, writer statistics, and graph-projection backlog snapshot. |
| `exports/ACCOUNT.jsonl` | Default full-record native export for one selected account, with its own repeatable-read snapshot. |
| `checksums.sha256` | SHA256 entries for the final report, fleet report, and successfully published exports. |
| `e2e.json` | Final phase/outcome report, published after checksum publication. |

Each metadata file is written to a new temporary file, synchronized, and
published without replacing an existing destination. The native exporter has
its own bounded streaming and publication protocol. Export lock files can
remain beside completed exports; they are not resource data.

Verify published outputs from inside the directory:

```sh
cd run-001
sha256sum --check checksums.sha256
```

The report exposes independent facts:

| Field | Interpretation |
| --- | --- |
| `collection_complete` | Every selected account completed according to the collector's coverage/work outcome contract. |
| `sql_ready` | Every selected account passed a bounded, account-filtered native SQL probe with the expected catalog digest. An empty account can pass. |
| `export_requested` | Whether exports were enabled for this invocation. |
| `export_complete` | Every requested account export finished and returned a durable publication receipt. |
| `status` | Overall completion, partial collection, cancellation, or failure. |
| `failed_phase` | Stable phase label if a failure interrupted the pipeline; connection strings and arbitrary error text are excluded. |

A denied continuation can leave a useful SQL-readable inventory and valid
exports while `collection_complete` remains false. Those exports include
previously committed observations preserved by the store's absence rules.
SQL readability is not evidence of complete AWS coverage.

Every export is filtered by one account from the selected shard. The command
does not export unrelated accounts already present in the database. Each
account snapshot is independently consistent; the collection is not a single
fleet-wide point-in-time snapshot. Concurrent later sweeps may be visible in
snapshots opened after those sweeps commit.

Graph projection delivery is separate. A nonzero `global_projection.pending`
in `fleet.json` does not prevent native SQL reads or exports, and this command
does not claim to have delivered that backlog into an external graph store.

### Exit status

| Code | Meaning |
| --- | --- |
| 0 | Collection and requested postprocessing completed. |
| 2 | Collection was partial; requested SQL verification and exports completed. |
| 130 | Cancellation was observed. Inspect the drain/close confirmations and unfinished phase; this code alone does not confirm cleanup or rollback. |
| 1 | Initialization, collection infrastructure, SQL verification, export, cleanup, or artifact publication failed. |

Initialization failures after destination reservation produce a failed final
receipt when the filesystem remains writable. Failures before destination
reservation, process crashes, and failures publishing the final receipt may
leave no `e2e.json`; do not infer success from `invocation.json` or export files.
A cleanup timeout is reported conservatively and must not be treated as a
confirmed rollback or permission to blindly replay ambiguous transactions.
`phases.writer_drain_complete` and `phases.store_close_complete` record whether
the owned drain and write-pool closure returned successfully. They do not turn
an ambiguous transaction result into a confirmed commit; inspect the writer
and account outcome counters in the fleet report as well.

## Timing and performance interpretation

`phases` separates plan/catalog preparation, store initialization, collection,
writer drain, write-pool close, `ANALYZE`, native read probes, and exports.
`durable_collection_elapsed_ms` is elapsed command-body time after collection,
writer drain, and write-pool closure. `time_until_sql_ready_ms` additionally
includes statistics refresh and every selected account's SQL probe.

The internal clock starts at `fleet e2e` command entry, before preflight. It
does not include process loading, argument parsing, or runtime startup.
`total_ms` ends after read-pool cleanup, before final report publication.
The integration fixture also records an external clock starting before
process spawn, ending after process exit and independent verification of SQL
and exported records. These clocks must not be presented interchangeably.

Default `ANALYZE` targets exactly `inventory.resources` and `inventory.tags`.
PostgreSQL uses these statistics for query planning; refreshing them after a
substantial load is recommended in its [bulk-load documentation][pg-populate].
This is not an exhaustive analysis of every generated kind table or a promise
that every possible downstream SQL query is fast. Measure the application's
actual query plans separately.

At 10,000 accounts, the dominant bound can change with observed work. Measure
actual requested pages, request attempts/retries/throttles, connection reuse,
writer transaction counts and sizes, database I/O, and total phase time.
Do not extrapolate an empty-scope or synthetic local-peer benchmark into a
live fleet completion-time guarantee.

AWS [EC2 throttling][ec2-throttling] is scoped by account and Region with
per-API token buckets; burst capacity and refill rate are distinct. The
[STS quota documentation][sts-quotas] lists a default 600 requests/second per
account per Region shared by operations including `AssumeRole` and
`GetCallerIdentity`; cross-account role assumption consumes the caller's quota.
Use the applied service/account/Region quotas and observed throttling for the
actual deployment, not one universal request rate.

Concurrency limits and request pacing are separate. The original deployment
budgets leave `max_rps_milli` unset and start adaptive admission at 10
requests/second per account/bucket. The optional `initial_rps` setting now
changes that starting rate, while `per_bucket_concurrency` changes the former
eight-call bucket window. `account_execution_workers` permits several CPU
workers to share one account's existing page budget. Omitted settings retain
the previous defaults. A fresh one-shot process starts fresh admission state.
One paginated listing still awaits each durable page acknowledgement before
requesting its continuation.

The new `deploy/fleet-budget-single-account-throughput.json` profile requests
four account workers, 512 account/global calls, 64 calls per bucket, a 50-RPS
adaptive start, and a 100-RPS ceiling per bucket. Its response-memory budget is
18 GiB. Use it only with sufficient host memory and a service selection and
applied quotas appropriate to the deployment. It keeps up to 64 idle connections
per host for 30 seconds after a concurrent response burst. These are tuning
choices, not a universal AWS rate or measured completion time. To opt in,
select it with `fleet plan --budget`; the resulting plan remains usable by
`fleet run`, `fleet e2e` and the daemon. `fleet validate` and each runtime
report expose the effective admission configuration.

For a fleet on the intended 16-core / 128-GiB host,
`deploy/fleet-budget-16c128g-throughput.json` is a separate opt-in starting
configuration: eight process workers, 64 active accounts, 64 page slots per
account, 1,500 global page slots, and a 48-GiB response-memory budget. Each account
uses one collection worker; fleet parallelism comes from independent accounts.
It requests a 32-call bucket window, the same 50/100-RPS start/ceiling, and up to
64 idle connections per host for 30 seconds. The global page limit includes
claims, network, decode, and commit, so it is not a promise of 1,500 simultaneous
HTTP requests. PostgreSQL, catalog, driver, writer queues, and OS memory are
additional to that response budget. The supplied systemd unit allows 65,536
file descriptors; the transport can lower its socket bound when the process's
descriptor limit is smaller. This profile has not been capacity-tested on the
target hardware and does not establish a 10,000-account completion time.

EC2 operations without an explicit reviewed quota group now have distinct
request buckets, following AWS's per-API request-bucket contract. Explicit
catalog groups remain authoritative. Other services retain the conservative
service-group fallback; splitting all AWS operations indiscriminately would
misrepresent services that share rate quotas.

See [request admission and account parallelism](fleet-execution.md#request-admission-and-account-parallelism)
for accepted values and retained-state behavior. The earlier
[volume evidence](validation/e2e-continuation/VOLUME_RESULTS.md) records the
original settings and measured boundary; it does not measure the new profile.
The [v4 measurement report](validation/throughput-v4/RESULTS.md) records the
final compiled comparisons, one-million-resource run, correctness gates,
profile choices, and limits. Raw measurements and build provenance accompany it.

## Bounded controls

| Option | Default | Scope |
| --- | --- | --- |
| `--database-startup-timeout-ms` | 300000 | Each store initialization/catalog validation stage; accepted page writes are not abandoned by this timeout. |
| `--read-connections` | 4 | Maximum simultaneous SQL probes/exports; allowed range 1–32. |
| `--statement-timeout-ms` | 30000 | Native statements and statistics statement budget; initialization also has a client deadline. |
| `--snapshot-max-age-ms` | 300000 | Maximum age of each account snapshot; allowed maximum one hour. |
| `--skip-analyze` | false | Reuse existing planner statistics. |
| `--skip-export` | false | End after SQL verification; `export_requested` and `export_complete` remain false. |
| `--export-options` | none | Bounded JSON overrides; snapshot mode without resume is required. |

Example export limits, retaining the full-record default:

```json
{
  "max_rows": 10000000,
  "max_bytes": 107374182400,
  "max_record_bytes": 16777216,
  "page": { "max_rows": 256, "max_bytes": 1048576 }
}
```

These are per-account output limits, not a fleet-wide disk reservation. Size
the output volume for the expected total. Metadata reports are bounded to
128 MiB. An output-limit failure preserves the failure outcome rather than
claiming that a truncated export is complete. Snapshot exports cannot resume
a lost snapshot; the separate `read export --mode live --resume` interface
has different consistency semantics.

Statistics refresh requires the database-owner entitlement or `MAINTAIN` on
both targeted tables. PostgreSQL can otherwise skip unauthorized tables, so
the command checks this permission before reporting them as analyzed. The
[ANALYZE reference][pg-analyze] describes those privileges and lock behavior.

## Repeated collection and fleet scale

For repeated production jobs, the existing `fleet daemon` keeps the catalog,
credential providers within their configured bounds, quota state, and shared
transport warm. Use `fleet submit`, `fleet status`, `fleet report`, and the
native reader interfaces for that long-lived workflow. `fleet e2e` is an owned
one-shot collection/verification/export invocation; it does not secretly start
or reconfigure a daemon.

For multiple accounts, generate the plan from a complete account list and an
explicit role name, or use a manual plan assigning appropriate profiles.
`deploy/fleet-budget-16c128g.json` supplies the existing fleet budget. Sharding
uses `--shard-index` and `--shard-count`; all workers must use the same shard
count and matching plan/catalog contracts. E2E output directories are per
invocation, and account filters follow that invocation's selected shard.

The continuation's exact environment, test receipts, source identity, and
measured terminal-batching comparisons are retained under `docs/validation/`.
Older v2 measurements remain separate rather than being relabeled as results
from the current code.

[pg-populate]: https://www.postgresql.org/docs/19/populate.html#POPULATE-ANALYZE
[pg-analyze]: https://www.postgresql.org/docs/19/sql-analyze.html
[ec2-throttling]: https://docs.aws.amazon.com/ec2/latest/devguide/ec2-api-throttling.html
[sts-quotas]: https://docs.aws.amazon.com/IAM/latest/UserGuide/reference_iam-quotas.html
