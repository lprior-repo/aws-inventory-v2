# Fleet execution on Rust and PostgreSQL

The `fleet` path runs the existing compiled-catalog collector concurrently across
accounts. It uses the existing binary records, resource facets, authority rules,
parent-derived work, pagination, tags, references, PostgreSQL commits and graph
outbox. It does not create an alternative resource format.

For an owned invocation that continues through SQL verification and per-account
snapshot exports, use [`fleet e2e`](FLEET_E2E.md). It shares this collector and
adds durable phase receipts, scoped export checksums, and bounded postprocessing.

## Build and run

Build the native wire collector and fleet coordinator without enabling the old
handwritten adapter SDK collection path:

```sh
cargo build --locked --release --features fleet
```

The catalog and its pinned model inputs must exist first. Use the repository's
catalog bootstrap procedure if starting from a fresh checkout. This compiler
emits runtime metadata version 7; the reader also accepts versions 4 through 6.
A catalog's raw digest is part of the PostgreSQL schema registry. Existing
databases must continue using their original catalog via `--catalog` until an
explicit migration or database rebuild. This change does not migrate a database
from its version 6 digest to version 7 automatically.

Create a complete list of account IDs, or use the complete paginated output of
Organizations `list-accounts`. A nonempty continuation token is rejected.
Organizations objects select `State == ACTIVE`, falling back to the older
`Status` field only if `State` is absent.

```sh
./target/release/aws-inventory fleet plan \
  --accounts accounts.json \
  --home-region us-east-1 \
  --role-name InventoryReadOnly \
  --budget deploy/fleet-budget-16c128g.json \
  > fleet.json

./target/release/aws-inventory fleet validate --plan fleet.json

./target/release/aws-inventory fleet run \
  --plan fleet.json \
  --database-env INVENTORY_DATABASE_URL \
  > fleet-report.json
```

Set `INVENTORY_DATABASE_URL` to the PostgreSQL connection URL before running.
The command accepts the **environment variable name**, so the database password
need not appear in process arguments. Logs go to stderr and the complete JSON
report goes to stdout. `RUST_LOG=info` shows settled account outcomes.

`fleet plan` emits all reviewed callable services when no `--service` selector
is supplied. Supply repeated `--service service:Operation` selectors for a
smaller experiment; dependency closure is retained by the existing catalog.
Repeated `--region` values restrict regional work to the intersection requested
and actually enabled in the account; an unavailable requested region fails
explicitly. Omit regions to use all enabled regions. Account and home-region
roots do not require an enabled-region discovery request when no regional root
exists in the selected execution index.

## Request admission and account parallelism

Three optional budget settings expose limits that previously could not be tuned
through a fleet plan:

| Setting | Omitted/default | Explicit setting |
| --- | --- | --- |
| `initial_rps` | Adaptive start at 10 RPS, or a lower whole-RPS ceiling | Initial whole RPS per quota bucket, from 1 to 100,000; cannot exceed `max_rps_milli / 1000` when that ceiling is set |
| `per_bucket_concurrency` | The smaller of `calls_per_account` and 8 | Concurrent requests for one quota bucket, from 1 to `calls_per_account` |
| `account_execution_workers` | One collector per account | Up to the smaller of `execution_workers` and `calls_per_account`; the runner divides the process execution budget across the selected active account window |

The per-bucket policy is shared across an account's collectors. Raising an
initial rate does not remove adaptive throttle reduction, server `Retry-After`,
the configured rate ceiling, attempt limits, or the fleet's global and memory
admission bounds. RPS is a rate of request starts; concurrency is the number of
overlapping requests. A larger concurrency window only helps when latency or
independent ready work requires it. One continuation-token chain remains
sequential and waits for durable page acknowledgement.

Buckets are scoped to account and Region. EC2 operations use separate default
buckets; other services retain their shared service bucket. An explicit reviewed
catalog quota group takes precedence, including an explicit `ec2` group that
shares a bucket across EC2 operations. Group labels remain service-local, so a
`read` group in one service does not share throttle feedback with another service.

`max_rps_milli` accepts whole RPS as multiples of 1000, plus fractional values
4 through 999 for rates below 1 RPS. For example, `50000` means a 50-RPS ceiling,
`500` means a 0.5-RPS policy, and `50500` is invalid. `initial_rps` cannot be
combined with a fractional policy. A warm runner retains learned rate and
cooldown state; changing the initial rate or bucket limit requires a new runner.

[`fleet-budget-single-account-throughput.json`](../deploy/fleet-budget-single-account-throughput.json)
is an opt-in tuning profile with a 512-call account/global window, a 64-call
bucket window, adaptive start 50 and ceiling 100 RPS, up to four collectors
for one account, and 30-second/64-per-host idle connection retention.
Use it with a service selection and quota budget appropriate
to that workload; these values are tuning inputs, not measured AWS capacity or
universal AWS quotas. The existing deployment profiles retain their previous
defaults. `fleet validate` reports requested and effective account workers,
the effective bucket limit, and the configured rate settings. Runtime fleet
reports include an `admission` object with the validated budget, derived call
and worker limits, and initial adaptive rate. These are configuration values,
not measurements of sustained request rate or CPU utilization.

Create a plan using that profile with `fleet plan --budget
deploy/fleet-budget-single-account-throughput.json` and the same account,
credential, Region and service arguments used for the baseline plan. Standalone
`sweep` and `serve` expose the equivalent `--initial-rps`,
`--per-bucket-concurrency`, and `--account-execution-workers` options.

The example account IDs in `deploy/fleet-example.json` are placeholders. A role
plan uses default source credentials unless `source_profile` is set. A manual
plan can also use `{"kind":"profile","name":"account-a"}` or
`{"kind":"default"}`. Generating multiple accounts from one source requires a
role name; one ordinary source profile cannot authenticate as multiple account
identities. Every target is checked with the compiled account-identity operation
before its sweep manifest, root work or resource observations are written.

For external IDs, set `external_id_env` to an environment variable name. Plans
never embed external ID values or access keys. Role ARN account/partition,
profile names, session names, session duration and region strings are validated
before execution. This implementation supports `aws`, `aws-cn` and `aws-us-gov`.
Isolated partitions are rejected until their endpoint and credential behavior
is explicitly supported.

## Parallelism and ownership

There are five different bounds:

| Bound | What it controls |
|---|---|
| `execution_workers` | Process collection-worker budget used to allocate account workers |
| `account_execution_workers` | Requested collectors within each account; omission preserves one |
| `active_accounts` | Account futures admitted across all CPU workers |
| `calls_per_account` | Per-account page scheduler and API executor concurrency |
| Effective global page slots | Claims, calls, decoding, assembly and commit across the fleet |

Account coordinators steal the next whole account from a shared atomic cursor.
Their `buffer_unordered` windows partition the active-account limit exactly;
coordinator count is bounded by execution workers, active accounts and selected
targets. With `account_execution_workers` omitted, each account retains one
polling collector and additional execution workers serve independent accounts.

An explicit account worker count enables scoped collectors within one account.
Let `active` be the smaller of selected accounts and `active_accounts`, with a
floor of one. The runner uses the smaller of the requested account worker count
and `max(1, execution_workers / active)`, with integer division. This allocation
uses the maximum active window for the run; it does not expand when other
accounts finish. When the effective count exceeds one, the account coordinator
waits for its child collectors, so coordinator threads are additional to the
collection-worker budget. When the effective count is one, the existing
coordinator polls the account directly.

For an account with `calls_per_account = C` and `W` effective collectors, each
collector gets `C / W` page slots and the first `C % W` collectors get one more.
Every partition is positive, their sum is exactly `C`, and all collectors share
the same account executor, quota state and global page admission. Idle collectors
wait for sibling progress or collective quiescence, allowing late child work to
use the same worker pool. Additional collectors do not multiply request or
payload budgets and do not parallelize a single continuation chain.

All workers borrow the same compiled catalog and immutable `ExecutionIndex`.
Scoped Rust threads allow that lifetime relationship without unsafe code,
leaking the catalog backing buffer, or rebuilding a catalog per worker. They use
the caller's multi-thread Tokio runtime for network and timer work. All scoped
threads are joined before the runner returns. Each active fleet account owns an
independently polled deadline observer that cancels its token even while its
coordinator waits for scoped collectors. The observer is stopped and joined
after the account settles. The CLI's separate signal task propagates caller
cancellation through the same token tree. Wrapping a scoped runner in another
`timeout`/`select!` on the same polling task cannot interrupt its blocking join;
independent token signalling remains required.

Cancellation is cooperative. Page draining, lease release and the final release
after child joins are separate phases, each using the smaller of 30 seconds and
the configured shutdown grace. These phases can occur consecutively. Scoped
joins still wait for their children, so one grace period is not a hard bound on
the time until the whole call returns. A cleanup timeout reports
`shutdown_deadline_leases_may_remain` and cannot produce a complete account result.

The shared wire client reuses DNS state and TLS connections across accounts.
Host pools share a global socket budget; pressure retires only pools without
live request leases, preserving active HTTP/1 bodies and HTTP/2 streams. This
allows a 30-second idle timeout without forcing new hosts to wait for idle
sockets on old hosts to expire. The report includes pool evictions and socket
admission wait time, as well as connections opened and requests sent.

Each account gets a fresh API executor and cancellation state for each job,
while a bounded account context retains pacing, Retry-After deadlines and
adaptive rates. `--quota-state-entries` bounds aggregate keys (default 4,194,304).
Pressure can reclaim quiescent entries only after their actual pacing/cooldown
horizon; negative learning and adaptive holds also have an idle retention period.
Resetting positive-only learning returns to a slower initial policy. This avoids
keeping every historical account's complete bucket map forever. Reviewed quota
groups remain namespaced by service. The precise expiry and overlap contract is
in [validation/warm-quota/README.md](validation/warm-quota/README.md).

Global page permits are acquired **before** claiming durable work. On normal
completion, the caller owns its reserved permit through the network call, decode,
child expansion and database commit; unused batch permits are returned immediately.
If cancellation drops that caller, its global page permit is released. A page
already accepted by the writer continues under the writer's independent payload
reservation and bounded queue until its outcome settles. Both budgets must be
included when reasoning about retained memory during cancellation. Admission avoids
spending work-lease time in a process-local admission queue. The existing bounded
page-continuation loop and durable work scheduler remain responsible for
recursive discovery. Binding graph topology is preparation/introspection data;
it is not an all-parent barrier that would change alternative-parent behavior.

## Memory and the 16-core / 128-GB starting budget

`deploy/fleet-budget-16c128g.json` is a starting configuration, not a benchmarked
optimum for every CPU or storage system. It admits 32 accounts, 16 page jobs per
account, 8 CPU workers, and requests 512 global page slots. Memory admission
reserves:

```
reservation = response_bytes * response_working_factor + 65_536
effective_slots = min(global_calls, page_memory_bytes / reservation)
```

The sample uses an 8 MiB hard response-body limit and a working estimate of four
times that size within a 16 GiB reservation budget. The exact result is 511
admitted slots. This is a
**reservation model**, not a hard bound on total RSS. It excludes the shared
catalog, credential/configuration caches, driver buffers, per-account root-work
vectors and PostgreSQL memory. Resource/facet/child expansion can differ by
service; measure RSS for representative catalogs and payloads before increasing
the working window. A large RAM capacity does not justify an unbounded queue.

Worker threads, Tokio TLS/driver work and PostgreSQL compete for the same physical
cores if colocated. Compare worker counts 2, 4, 8 and 12 under the same input and
database durability settings. Increasing the number of tasks cannot bypass AWS
quotas, a serial database lock, disk bandwidth or an expensive resource shape.
Reviewed page commits use a shared compatibility gate plus a freshly checked
closure of affected graph groups. Independent groups can progress concurrently.
The exclusive `(14, 2)` path remains for actual sweep-drain reconciliation,
legacy/unsupported locking cases, and bounded retry fallback. Terminal pages
that leave pending work avoid the account-wide resource/group enumeration.
Lifecycle coordination and final outbox publication still have short global
serialization points. The proof and remaining limits are documented in
[the PostgreSQL concurrency contract](../crates/engine/src/inventory/postgres/CONCURRENCY.md).

Fleet CLI execution now sends ready pages through bounded group-commit writers.
The default is two account-sharded lanes, up to 32 pages per transaction and a
one-millisecond gather deadline. `--writer-options deploy/fleet-writer-options.json`
sets the limits explicitly; `--direct-page-commits` selects the single-page path
for a controlled comparison. The engine supports at most 256 independently
leased pages and 64 MiB of logical payload per batch, with additional row/count
bounds. Continuations still require the preceding page's committed cursor.

Queued pages own independent byte permits even if their caller is cancelled.
Successful acknowledgements follow COMMIT; a semantic rollback can be isolated
into individual pages, while any ambiguous SQL/transport outcome is returned
without automatic replay. Durable work cursors remain the recovery source.
Writer barriers settle accepted pages before account release and job reports.
The `writer` report records accepted/committed/ambiguous pages, transaction
attempts, observed batch sizes and reserved payload bytes.

The preserved `deploy/fleet-budget-single-account.json` profile has one active
account, 512 per-account/global page slots, 18 GiB in the response reservation
model, and 30-second/8-per-host idle reuse. Both planning and sweep configuration
validation accept 512. This is an admission ceiling; service quotas, dependency
chains, page latency and PostgreSQL work determine actual throughput.

Credential configuration is shared by source profile and regional endpoint in a
bounded single-flight cache. Cached signing identities use the actual credential
expiration plus a refresh margin. Source-provider errors have bounded backoff;
provider material is redacted from both rendering and error chains. Explicit role
resolution is paced by one process-wide credential gate. SDK role requests have
one attempt so outer retry/admission owns their retry budget. Arbitrary external
profile processes and nested role chains can make additional upstream calls;
the gate is not a distributed meter for every request those processes issue.

The sample credential pace is 400 admissions/sec and is divided by shard count.
AWS documents a default shared STS quota of 600 requests/sec per calling account
per Region; cross-account AssumeRole charges the calling account. Other users of
the same source account share that quota. This default is conservative headroom,
not a guarantee against throttling or a universal maximum.

## PostgreSQL coordination and recovery

Before enabling fleet coordination, drain old/direct collectors for the same
accounts. **Every concurrent collector for a fleet-managed account must use
`PgFleetStore`.** Direct `PgStore` calls and older binaries do not participate in
the coordinator contract. Schema 14 readers remain compatible with the additive
account index and coordinator table. The first upgraded database open needs DDL
privileges. Its transactional `CREATE INDEX IF NOT EXISTS` can block queue
writes while the account index is built; perform that initialization while the
old/direct collectors are drained.

The coordinator is one durable row per account: owner UUID, monotonically
increasing epoch, contract hash and lease expiry. PostgreSQL's clock is
authoritative, including after a row-lock wait. Acquisition, renewal and release
are conditional on owner/epoch. Repeating a live acquisition by the same owner
is idempotent; takeover advances the epoch. A scoped store capability validates
the live fence atomically with manifest creation, root seeding, resume and work
claiming. An expired owner cannot seed old-contract roots after takeover.

Page commits retain the existing work-lease generations, facet merging and
graph-outbox rules; group commits can place several independent pages in one
atomic transaction. A coordinator epoch is not substituted for
a page's work generation. The contract includes the catalog digest, target
credentials/region configuration and selected services. Runtime concurrency
knobs are excluded so a stopped scan can be resumed with a smaller budget.
Changing a collection contract while pending work exists is rejected. Legacy
unfinished work with no known fleet contract is also rejected; finish it through
its original collector before entering fleet ownership.

`--resume if-present` resumes pending work for each account and starts fresh for
accounts with none. `--resume required` requires pending work per account.
`--resume fresh` starts a new sweep; existing unfinished work for that account
remains a conflict. Different accounts can own unfinished sweeps simultaneously.

The CLI renews account coordination at one third of the lease duration. Collection
and renewal are polled together on the default one-collector path. With multiple
account collectors, an independently owned heartbeat task keeps renewing while
the coordinator waits for scoped workers. The task owns only the shared pool and
immutable lease fence. It uses the same fenced renewal transaction and database
clock as the inline path, and each renewal attempt is bounded by the cadence.
Normal cancellation does not stop that heartbeat while accepted work drains;
the owner stops and joins it before conditionally releasing the coordinator.
Renewal failure or panic cancels the account directly. Dropping the owner stops
and aborts its heartbeat and leaves lease expiry to fence recovery.

An account timeout or SIGINT/SIGTERM stops new account work and
starts cooperative draining of admitted effects. The outer fleet drain uses the
configured shutdown grace; scoped collector cleanup also has the separate phase
bounds described above. A cleanup timeout reports that leases may remain;
expiry and work generations drive recovery. Such a result never becomes
`complete`. Failure to flush accepted writer pages also retains the coordinator
until expiry and reports `shutdown_deadline_leases_may_remain`; it does not
advertise a clean coordinator release.

Completion, unobserved history and retirement candidates are restricted to the
active account. The identity of an existing manifest cannot silently change.
These invariants apply to both PostgreSQL and the compatible SQLite manifest
path, while SQLite keeps its single-active-traversal scheduling restriction.

## Scaling out

Use the same canonical plan and shard count everywhere, with exactly one intended
worker for each shard index:

```sh
./target/release/aws-inventory fleet run --plan fleet.json \
  --shard-index 0 --shard-count 4 > shard-0.json
```

Run the other workers with indices 1, 2 and 3. Account assignment is numeric account
ID modulo shard count. Whole-account ownership preserves local quota adaptation
and avoids splitting a resource's discovery tree across processes. The database
coordinator protects against overlapping owners, but it does not turn arbitrary
inconsistent shard configurations into one globally metered STS scheduler.

Start with one long-lived host near the database and the dominant AWS endpoint
regions. Colocating PostgreSQL removes the writer network hop and the extra
database compute bill, at the cost of sharing CPU, RAM, storage and failure scope.
Separating the database is justified by measured storage/CPU pressure or recovery
requirements. Account sharding is a supported scale-out mechanism; 10,000 accounts
are not evidence that 10,000 containers are needed. This change does not require
SQS, Lambda, per-account containers, Redis or a second database queue.

Keep `fsync`, `full_page_writes` and normal commit durability enabled when comparing
performance. Test the existing PostgreSQL UNNEST path against `--copy-min-rows`
under the same payload, indexes and disk configuration. `--direct-copy` is an
explicit option requiring a COPY threshold. The fastest batch method depends on
row width, page size, changed-versus-unchanged fraction and contention; the CLI
does not silently select an unmeasured universal threshold.

## Output and measurements

Exit 0 means every selected account completed all its scopes. Exit 2 means partial,
failed, busy, timed-out or contract-mismatched accounts exist. Interrupts return 130.
Configuration/runtime failures return a nonzero failure status. The JSON contains
all account outcomes in canonical account order, aggregate totals, plan
fingerprint, shard and one shared transport summary.

The fleet report's `elapsed_ms` measures the account-worker phase. It excludes
plan/catalog loading, database initialization and the final projection snapshot.
Use an external process timer for total CLI latency; a low worker-phase time is
not evidence of a low cold-start time.

`global_projection` is one database-wide outbox snapshot taken after the fleet
finishes. It can include other workers' pending graph deliveries. The collector
does not perform those deliveries, and collection completion does not imply the
outbox is empty. A failed, cancelled or timed-out snapshot is reported as
unavailable. The signal watcher remains active for this final read, whose time
budget is the configured shutdown grace. Reading the count once avoids repeating
a global outbox scan for every account.

`rows` is the persisted observed-resource count for that account's sweep, which
can include earlier work when resuming. `resource_writes` and `pages` describe
this invocation. Do not divide resumed `rows` by this invocation's elapsed time
and call it ingestion throughput. An interrupted/fatal account reports
`counts_complete=false`; aggregate counts then provide a lower bound.
Shared pool connections/handshakes/bytes are reported once at fleet level, not
summed from overlapping account snapshots.

Keep benchmark evidence separated into startup-to-first committed page, initial
insert rate, unchanged-refresh rate, changed-refresh rate, API attempts/throttles,
RSS, CPU, WAL bytes, disk I/O and lock wait. Use a representative mix of resource
shapes and recursive collectors. Local protocol fixtures establish code-path
correctness and synthetic costs; they do not establish real AWS service quotas,
latency or 10,000-account production coverage.

## References

- [AWS STS quotas](https://docs.aws.amazon.com/IAM/latest/UserGuide/reference_iam-quotas.html)
- [AWS Rust credential providers and identity caching](https://docs.aws.amazon.com/sdk-for-rust/latest/dg/credproviders.html)
- [AWS regional STS endpoints](https://docs.aws.amazon.com/IAM/latest/UserGuide/id_credentials_temp_region-endpoints.html)
- [PostgreSQL bulk loading](https://www.postgresql.org/docs/current/populate.html)
- [Tokio block_in_place](https://docs.rs/tokio/latest/tokio/task/fn.block_in_place.html)
