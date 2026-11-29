# Fleet CLI end-to-end contracts

These fixtures launch the actual `aws-inventory fleet run`, `fleet daemon`,
`fleet e2e`, and native `read` commands with the `fleet` feature. Each account has
a separate local AWS profile loaded by the SDK credential chain in the child
process. The child receives an isolated environment with explicit configuration
and credential paths and metadata access disabled. The AWS protocol responses
come from a local TLS peer; these are not live AWS tests.
The peer enables `TCP_NODELAY` on each accepted TCP socket before TLS negotiation.

A miniature Smithy model is compiled by the real catalog compiler. It contains
identity and regional bootstraps plus an account-scoped, paginated REST-JSON
enumeration. The peer checks SigV4 credential scope and maps access keys to the
intended fixture accounts. Account-specific cursors detect cross-account
pagination. Resource IDs deliberately collide between accounts. The fixture
checks signing headers and routing, not the signature's HMAC; wire cryptography
has separate tests.

## Functional coverage

| Contract | Observed invariants checked by the test |
| --- | --- |
| Cold collection and unchanged scan | Two accounts each complete two pages; global roots skip regional discovery; unchanged resource hashes and timestamps remain stable. |
| Identity mismatch | No resources or sweep manifest are written for either the intended or returned mismatching account; its sibling completes. |
| Denied continuation | The committed first page remains visible, the account is partial, and its sibling completes. |
| Native read and export | Actual CLI keyset pagination and snapshot record export remain account scoped and match PostgreSQL resource identities. |
| Warm prepared worker | A daemon completes a second job after the source catalog and credential files have been removed. |
| Stateful warm lifecycle | One 429 with `Retry-After: 1` and one 503 retry retain the correct cursor; an unchanged job writes no resources; one changed body advances only its own content revision. |
| Complete-scan absence | An omitted resource survives one complete miss and an intervening denied continuation; only the second complete miss retires it. |
| Warm cancellation and resume | A controlled second-page gate is cancelled after the first page is durable; the same daemon resumes the exact saved cursor and sweep without replaying its first page. |
| `fleet e2e` success | Exit 0 follows durable collection, native SQL probes, per-account record exports, and publication of the final receipt and exact checksums. A limit-only export option retains record mode. |
| `fleet e2e` partial | Exit 2 and a partial receipt distinguish readable, exportable retained data from complete collection; absence is not authorized. |
| `fleet e2e` signal and recovery | SIGTERM during a blocked response must publish a cancelled receipt within 10 seconds, preserve the committed cursor, release ownership, and permit a subsequent complete invocation. |
| Parallel account workers and signals | The same committed-cursor recovery contract runs with four workers per account, including workers parked while one continuation is blocked. |
| Parallel account deadline | An independently observed account deadline cancels a blocked continuation, preserves the exact durable cursor, leaves its healthy sibling complete, and permits same-sweep recovery. |
| Parallel coordinator renewal | While a continuation remains blocked, the database coordinator expiry must advance; releasing the response must then permit complete collection and coordinator release. |
| `fleet e2e` rejected/failed startup | An existing output directory is rejected before AWS requests or inventory schema creation. A blocked metadata lock hits the configured startup deadline, publishes a failed receipt without requests, and recovers after the lock is released. |

The lifecycle and E2E assertions check native per-kind SQL rows, account and
resource identity, exact content hashes, timestamps, and decoded CBOR fields.
Paginated native reader output must enumerate the same identities exactly once.
Snapshot export rows and bytes must match the report; the SHA-256 checksum and
each exported record must match the durable native row. Completed scans also
require settled work queues, complete outcomes, and released account ownership.

The cancellation gates coordinate on a real requested continuation and database
state, rather than relying on a fixed sleep before sending the signal. Peer
response tasks, process stdout/stderr readers, and daemon processes are owned,
drained, and reaped on success or error.

## Run with verified PostgreSQL TLS

The portable wrapper starts a fresh local PostgreSQL cluster with durability
enabled and a loopback certificate verified by the client. It requires PostgreSQL
18 or newer, OpenSSL, Python 3, and a non-root OS user. It creates and cleans up
the cluster within the command lifetime.

```sh
cargo test --locked --release -p aws-inventory --features fleet \
  --test fleet_e2e --no-run

scripts/with-postgres-tls-fixture.sh \
  cargo test --locked --release -p aws-inventory --features fleet \
  --test fleet_e2e -- --ignored --skip fleet_throughput_probe \
  --test-threads=1 --nocapture
```

An existing administrative `INVENTORY_POSTGRES_URL` can be used instead. It must
allow `CREATEDB` and use `sslmode=verify-full` with the trusted CA. Each fixture
owns a distinct database and drops it during cleanup. The warm worker fixtures
use private-token authenticated loopback TCP; they do not require Unix-domain
socket support.

The HTTPS listener owns at most 128 connection tasks and records at most 16,384
requests, with 32 KiB request headers. The stateful scenario records at most 256
attempts. Child stdout and stderr are independently drained with 1 MiB limits;
the 90-second fixture deadline kills and reaps a stuck child. Control polling is
10 milliseconds. These are bounded integration fixtures, not a load generator
for unbounded production data.

## Timing boundaries

Lifecycle JSON evidence separates terminal job reporting, exact durable SQL
verification, and subsequent verified native exports. The cold timer starts
immediately before daemon process spawn; warm timers start immediately before
authenticated job submission. Partial and cancelled runs never label their
retained data as a complete inventory.

For `fleet e2e`, the fixture wall timer begins before the actual CLI process is
spawned and includes final report publication and process exit. A separate wall
measurement includes independent SQL and export verification. The command's own
phase timings begin at command entry; they exclude earlier process startup and
their total excludes final receipt publication. The receipt distinguishes
`collection_complete`, `sql_ready`, and `export_complete`: a partial collection
can have readable and exportable retained rows.

## Optional bounded throughput probe

The [v4 measurement report](../../docs/validation/throughput-v4/RESULTS.md)
includes the final comparisons, raw data, and scripts for reproducing the
request-admission, database, account-worker, and volume cases.

The separately selected `fleet_throughput_probe` uses the actual CLI, credential
loading, pooled TLS transport, native decoder, catalog, account coordinator, and
PostgreSQL writer. Defaults are 32 accounts, four pages per account, and 64 rows
per page: 8,192 resources followed by an unchanged sweep. It enables direct COPY
at 64 rows. Its default plan uses eight active accounts, four workers, sixteen
global call slots, and a 128 MiB response budget. Optional settings can change
these bounds and create many independent listings within one account.

After each initial and unchanged invocation exits, one deadline-bounded SQL
aggregate independently checks every expected account and its exact unique
stored resource count. It also rejects rows outside the fixture's kind/global
region. The query returns at most 129 account groups against the 128-account
fixture bound; it does not read resource payloads or construct aggregate hashes.
The JSON reports the observed total, account count, bounded per-account counts,
and SQL verification time. Existing collection-only timers are unchanged;
separate start-to-cardinality-verified timers include this later SQL check.
This volume path does not perform snapshot exports. Exact unchanged content and
timestamp preservation is covered by the functional lifecycle cases above.

```sh
INVENTORY_FLEET_PROBE_ACCOUNTS=32 \
INVENTORY_FLEET_PROBE_PAGES=4 \
INVENTORY_FLEET_PROBE_ROWS=64 \
  scripts/with-postgres-tls-fixture.sh \
  cargo test --locked --release -p aws-inventory --features fleet \
  --test fleet_e2e fleet_throughput_probe -- --ignored --exact --nocapture
```

Bounds are 1–128 accounts, 1–64 root listings per account, 2–16 pages per root,
and 1–256 resources per page. Each additional root has a separate URI, operation,
resource-ID prefix, and account/root-specific pagination token. All fixture
operations deliberately share one service quota bucket. The two sweeps together,
including account-identity calls, must fit the 16,384-request bound.

The optional environment variables below all have the
`INVENTORY_FLEET_PROBE_` prefix. A missing budget override leaves that key absent
from the plan, permitting a preserved older executable to consume the same
fixture. `BINARY` must be an existing absolute executable path.

| Suffix | Meaning and bound |
| --- | --- |
| `ROOTS` | Independent roots per account; default 1, maximum 64. |
| `DELAY_MS` | Delay before each resource response; default 0, maximum 250 ms. |
| `PAYLOAD_BYTES` | Extra string bytes per resource; default 0, maximum 2048. |
| `BINARY` | Executable to launch instead of the Cargo-built candidate. |
| `WORKERS`, `ACCOUNT_WORKERS` | Process and per-account execution workers; maximum 64. |
| `ACTIVE_ACCOUNTS` | Active-account limit; maximum 128. |
| `CALLS`, `GLOBAL_CALLS` | Account and global call limits; maximum 512 and 1024. |
| `INITIAL_RPS`, `CEILING_RPS` | Whole request starts per second per bucket; maximum 100,000. The ceiling is converted to `max_rps_milli`. |
| `BUCKET_CONCURRENCY` | Per-bucket call limit; maximum 512 and still subject to normal plan validation. |
| `MEMORY_MIB` | Response-memory budget; maximum 1024 MiB. |
| `ACCOUNT_TIMEOUT_SECONDS` | Account deadline; maximum 80 seconds, within the 90-second child deadline. |
| `IDLE_SECONDS`, `IDLE_PER_HOST` | Retained connection lifetime and connections per host; maxima 90 seconds and 64. |
| `BATCH`, `LANES` | Writer batch item ceiling and lane count; defaults 32 and 2, maxima 256 and 4. |

The JSON includes the requested plan, runtime-derived admission limits when
reported by the selected executable, writer settings, peer-observed peak
overlapping resource requests, resource changes, and transport counters.
Peak overlap covers both sweeps and is not a sustained RPS measurement.
Spawn-to-first-visible-row uses two-millisecond polling and includes query and
scheduling delay. First visibility is not full-inventory SQL readiness; use
the lifecycle/E2E completion boundaries above for that claim.

For a comparison, compile the harness once, retain both executable hashes,
run the same fixture with each `BINARY`, and keep other workloads and compilers
idle. Each invocation of the TLS wrapper starts a new durable PostgreSQL
cluster. Use several runs and report their range as well as the median. This
fixture can separate start-rate, overlap, and worker settings; changing all
three together cannot identify which change caused a measured gain.

Any reported timing must identify build profile, host resources, PostgreSQL
durability settings, and fixture cardinality. These fixtures do not establish
live AWS quotas, 10,000-account capacity, or the throughput ceiling of the target
16-core, 128 GiB host.
