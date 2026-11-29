# Prepared fleet worker and durable local control

The `fleet daemon` command prepares one catalog, canonical fleet plan, shard,
PostgreSQL writer pool, dense execution index and shared AWS transport. Subsequent
`fleet submit` commands send a small local request. They do not parse the catalog,
discover service metadata or open a new inventory writer pool.

This path addresses repeated-command startup cost. AWS network latency, service
quotas, credential refresh, response decoding, page commits and reconciliation
remain real work. The daemon does not promise immediate completion of a fleet or
remove AWS throttling. Performance evidence belongs in `docs/validation`, with
the exact binary and workload identified.

## Start and use

Build the CLI with `cargo build --release --features fleet`. The following is a
configuration example; it does not create AWS resources or change IAM policies.
The inventory writer role needs the existing inventory schema permissions plus
permission to create the additive `fleet_control_*` tables on first startup.

```bash
install -d -m 0700 /run/inventory
export INVENTORY_DATABASE_URL='postgresql://inventory@127.0.0.1/inventory'
RUST_LOG=info ./target/release/aws-inventory fleet daemon \
  --plan deploy/fleet-example.json \
  --catalog catalog/aws-api.catalog \
  --socket /run/inventory/worker.sock \
  --service-name production-0 \
  --control-options deploy/fleet-control-options.json \
  --writer-options deploy/fleet-writer-options.json \
  --database-connections 8 \
  --retain-target-credentials 10000
```

The service name is permanently bound to the plan fingerprint, catalog digest and
shard. A changed plan or catalog requires a new service name and the inventory
store's normal catalog compatibility checks. Existing jobs are never silently
reinterpreted under new collection semantics. The daemon requires `--resume
if-present`, which is the default; fresh-only execution is unsuitable for crash
recovery of a durable job.

```bash
./target/release/aws-inventory fleet status --socket /run/inventory/worker.sock
./target/release/aws-inventory fleet submit --socket /run/inventory/worker.sock \
  --idempotency-key 2981b032-cc67-42f7-9864-106492c72cf4 --label nightly --wait-seconds 3600
./target/release/aws-inventory fleet jobs --socket /run/inventory/worker.sock --limit 32
./target/release/aws-inventory fleet events --socket /run/inventory/worker.sock --after 0
./target/release/aws-inventory fleet cancel --socket /run/inventory/worker.sock --job JOB_UUID
./target/release/aws-inventory fleet report --socket /run/inventory/worker.sock \
  --job JOB_UUID --output report.json
./target/release/aws-inventory fleet drain --socket /run/inventory/worker.sock
```

If an idempotency key is omitted, the client generates one and prints it to
stderr **before** sending the request. After an ambiguous connection failure,
retry with that exact key and the same label. The server returns the original
job, including after it completes, while its history is retained. It rejects
the same key with different input. No automatic new-key retry is performed.

`submit --wait-seconds` returns 0 for complete, 2 for partial/failed, and 130 for a
cancelled job. A transport failure or deadline is an error, not evidence that a
previous submit failed to commit. `status --job JOB_UUID` can resolve that state.

## Durability and ownership

There is one active job per service. Each job already contains the entire
prepared account plan; it is not a queue row per account, resource or AWS page.
The existing fleet scheduler retains its account/page admission windows, rate
controls, page memory reservation model and database work leases.

Service ownership is a database-clock lease with a monotone epoch. Acquisition,
renewal, admission, cancellation, claim and completion lock the service row and
check ownership. Time is checked after any lock wait. Old owners cannot publish
a job result after a takeover. Completion, terminal state, report bytes and the
terminal event commit together. Reads never mistake an unpublished report for a
completed report.

A worker crash leaves durable account work in the inventory queue. After the
service lease expires, the next same-contract owner recovers the one running job
as queued. Its next attempt uses `if-present` account resume. This is
**at-least-once job execution** with the inventory engine's work generation and
resource identity fences. A process may have committed pages before dying; it is
not correct to claim exactly-once AWS requests or no repeated enumeration.

Recovery stops at the configured attempt bound. A persisted cancellation wins
recovery and becomes terminal instead of being restarted. If the retry budget
is lowered at restart, exhausted queued jobs are retired one per poll, preserving
a bound on each control operation.

## Cancellation, drain and shutdown

`cancel` commits a flag before acknowledging it. A queued job becomes cancelled
without starting. A running job's independently polled monitor observes the flag
and cancels the fleet operation. A cancellation committed before completion wins
the terminal-state race. A completion already committed remains terminal when a
later cancellation arrives. Reports can describe work completed before
cancellation; consult the job's terminal state alongside the report.

`drain` closes admission, acknowledges the request, finishes the current job,
joins control tasks, releases ownership and removes the owned socket. Queued
jobs remain durable for a later same-contract daemon. SIGINT/SIGTERM closes
admission and cancels the active job before the same finalization sequence.
Database lease/monitor failure also cancels collection and stops admission.

Socket service, owner renewal and per-job cancellation run as separate owned
Tokio tasks. This matters because the fleet executor uses `block_in_place` while
its scoped execution threads run. Placing control and collection as branches of
one `join!` would prevent control progress during that region. Every spawned
control task belongs to a JoinSet and is drained at its owning boundary.

## Explicit bounds

Defaults are in `deploy/fleet-control-options.json` and validated before opening
the service. The default queue holds 64 pending/running jobs. Retention holds 512
jobs, each report is capped at 64 MiB, recovery at 3 attempts, control connections
at 32, and the separate control database pool at 4 connections. Report size is
checked **during** serialization. The report does not first become an unbounded
`serde_json::Value` tree.

Retention is a job-count bound, not a total disk-byte target. At the configured
maximum report size, 512 reports can occupy roughly 32 GiB before PostgreSQL and
index overhead. Most reports are smaller; choose retention and report bounds to
fit the actual account-report size and disk budget. Submission at the retention
bound evicts at most one oldest terminal job and its events. Pruning ends the
idempotency history for that job. Pending/running jobs are never pruned.

Queue admission counts only a bounded metadata table, not inventory resources.
Idle workers poll once per second by default; local submit signals wake the
worker immediately. Running-job cancellation checks default to 100 ms. Owner
renewal has its own interval and database deadline. Frames are limited to
64 KiB, list/event pages to 64 entries, and all connections have deadlines.

The optional retained-provider cache indexes the first N canonical target
ordinals. With the default N=10,000, a 10,000-account plan can reuse all providers
across jobs. For larger plans or a shard, targets outside that prefix retain the
existing active-window behavior. This is a provider-count bound, not an exact
RSS promise. The AWS credential cache still performs expiry/refresh checks and
refresh admission. It does not keep expired credentials valid.

## Report transfer and file publication

Reports are stored with SHA-256. Ordinary job pages exclude report bodies.
Report retrieval uses bounded frames and PostgreSQL bytea slicing. The report
column uses EXTERNAL TOAST storage so range reads need not decompress an entire
large report for every frame. The client checks the declared total, all frame
lengths, terminator and digest. If retention removes a report during transfer,
the transfer fails explicitly.

The CLI writes a uniquely owned mode-0600 temporary file beside the destination,
flushes and syncs it, and publishes with a no-clobber hard link on that filesystem.
It syncs the parent directory before success. A failed transfer never publishes
a prefix as a complete report. An existing output path is not replaced. A failure
after publication but before directory-sync acknowledgment can leave a complete
file whose durability acknowledgment was not received; inspect before retrying.

Transport, group-writer and credential counters in warm reports are explicitly cumulative.
Each report includes transport and writer counters before and after its own job. Fleet
account/result counters remain per-job; cumulative pool counters must not be
summed across overlapping account reports.

Ready pages use the same bounded group writer as `fleet run`. A page retains its
writer byte permit until its database outcome settles even after caller
cancellation. Account barriers run before coordinator release; a global barrier
runs before the durable job report is published. The worker drains and joins
writer lanes when the daemon exits. `--direct-page-commits` is an explicit
single-page comparison mode, and cannot be combined with `--writer-options`.

Quota state is also reused across jobs. Pacing and valid Retry-After deadlines
survive cancellation and rapid resubmission; job counters and cancellation
tokens are fresh. `--quota-state-entries` bounds the aggregate retained key
count. Safe pressure expiry and the retention period for learned throttling are
documented in [validation/warm-quota/README.md](validation/warm-quota/README.md).

The PostgreSQL client includes the Rustls/AWS-LC TLS backend with native roots.
For remote databases, supply `sslmode=verify-full` and the applicable root CA
through the connection URL or PostgreSQL connection configuration. The local
verified-TLS fixture uses an explicit CA and a matching server certificate.
Control initialization, service acquisition, renewal, cancellation checks,
publication and release have client-side deadlines as well as server-side
statement/lock timeouts.

## Local trust boundary

The Unix control endpoint requires a private directory (0700), is set to 0600,
and the server checks peer UID. Existing regular files/symlinks are never deleted.
Only an unchanged, same-owner socket refusing connection can be removed as
stale. Normal cleanup checks inode/device identity before unlinking.

The daemon executes only its preconfigured plan. Socket requests cannot supply
new AWS profiles, role ARNs, catalog files, shell commands or database URLs.
Public error responses carry stable codes, not SQL/credential error chains.
All local processes with that user's identity have the same control authority.

An explicit authenticated TCP alternative is available for environments without
Unix-domain sockets. It accepts only numeric loopback addresses; wildcard and
external interfaces are rejected. Both client and daemon require a private token
file. The token is checked before reading a command, using a constant-time
comparison, and never appears in Debug output or command-line values. There is
no automatic fallback from a failed Unix bind to TCP.

```bash
./target/release/aws-inventory fleet token --output /run/inventory/control-token
./target/release/aws-inventory fleet daemon \
  --plan deploy/fleet-example.json --service-name production-0 \
  --address 127.0.0.1:9467 --token-file /run/inventory/control-token
./target/release/aws-inventory fleet submit \
  --address 127.0.0.1:9467 --token-file /run/inventory/control-token
```

Token creation refuses replacement and writes mode 0600. Loading rejects
symlinks, public permissions, changed inode identity, zero tokens, malformed
encoding and oversized files. Loopback TCP is not a remote administration API or
a TLS endpoint. Do not expose it through a port-forwarder or proxy as though it
provided a remote-access security boundary. Root and processes with the token
can control the prepared plan. Token rotation requires restarting the daemon
with the new private file and updating local clients.

## Operation under systemd

`deploy/inventory-fleet.service` is a deployment template. It expects an
`inventory` user, installed binary/catalog, configuration under
`/etc/aws-inventory`, and the database URL in a mode-restricted `worker.env`.
ProtectHome means profile files should be explicitly located in readable
configuration paths; an EC2 instance profile can use the regular provider chain.
The runtime directory supplies the socket boundary. Set the service name and
plan shard consistently for every worker; a competing owner fails closed.
`Type=simple` does not imply catalog readiness. Poll `fleet status` until
`accepting` is true before directing jobs to a newly started worker.

The checked-in unit and configuration files are examples. They have not been
installed, enabled, or deployed into an AWS account by this code change.
