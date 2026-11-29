# Bounded PostgreSQL group writer

`inventory-writer` accepts independently leased inventory pages and terminal scope outcomes, combines compatible work into one PostgreSQL transaction, and returns each result only after that transaction commits. It uses the engine's borrowed `PgStore::commit_work_batch` API and exact `BatchCounts` limits. Existing `PageAck`, page enqueue, and page commit signatures remain unchanged.

The owner creates a fixed number of Tokio workers. A validated 12-digit account number determines its lane with `account % lanes`. Every scope for one account therefore shares FIFO commit order. Separate lanes can make progress concurrently; each lane performs at most one database call at a time. The writer uses the supplied `Arc<PgStore>` and its existing connection pool.

## Options

`WriterOptions` accepts JSON, fills omitted fields from defaults, and rejects unknown fields. Validate configuration before acquiring external work.

| Field | Default | Accepted bounds |
| --- | ---: | --- |
| `lanes` | 2 | 1–4 |
| `queue_pages_per_lane` | 128 | 1–4,096 commands per lane |
| `max_batch_pages` | 32 | 1–256 total page/finish inputs; name retained for configuration compatibility |
| `max_batch_bytes` | 67,108,864 | 1,024–67,108,864 logical payload bytes |
| `max_pending_bytes` | 268,435,456 | At least `max_batch_bytes`; at most 1 GiB and the platform semaphore limit |
| `flush_interval_us` | 1,000 | 0–1,000,000 microseconds |
| `enqueue_timeout_ms` | 30,000 | 1–300,000 milliseconds |

These are bounded starting values. They are not a measured optimum for a particular CPU, memory size, database, page distribution, or AWS estate. A one-lane configuration may reduce concurrent transactions; additional lanes can increase database concurrency and contention. A larger batch can amortize transaction work while delaying a small page's acknowledgement. Measure the actual workload before tuning.

The channel contains boxed work envelopes or FIFO barriers. Page and finish inputs share the same account lane, queue capacity, byte semaphore, batch-count limit, and admission deadline. A producer first reserves payload bytes and then a channel slot using one deadline. There is no suspension point between obtaining the channel slot and publishing its command.

The global byte limit covers permits held by accepted pages and producers waiting for a channel slot. Tokio's fair weighted semaphore can also reserve a partial allocation for an acquisition that is still waiting. The counter named `payload_bytes_reserved` includes those partial reservations. Dropping that waiting acquisition returns its permits.

`BatchCommit::payload_bytes()` counts logical variable-length record data, identity strings, tags, references, lease bindings, tokens, context, and child work. It excludes allocator capacity, fixed Rust structure overhead, the PostgreSQL client's buffers, and pages already constructed by upstream callers that are still waiting to reserve bytes. The collector's own concurrency and page limits must remain bounded as well.

The shared engine policy additionally limits each transaction to 100,000 observations, 10,000 edges, 10,000 unresolved references, 50,000 tag observations, 50,000 tag pairs, and 10,000 children. The adapter flushes before an additional valid page would exceed any shared bound. A repeated `(sweep, scope)` is split into a later transaction so no atomic batch repeats a leased scope.

## Ownership and API

```rust,ignore
let writer = Writer::start(Arc::clone(&store), WriterOptions::default())?;
let handle = writer.handle();

let ticket = handle.enqueue(BatchCommit {
    page,
    keep_ms: Some(30_000),
}).await?;
let (commit, continuation_lease) = ticket.wait().await?;

handle.flush_account(&account).await?;
let statistics = writer.drain(Duration::from_secs(30)).await?;
```

`Writer::start` requires an active Tokio runtime. It spawns exactly the configured number of workers into one owned `JoinSet`. `WriterHandle` is cheap to clone and does not own the workers. `uses_store(&PgStore)` checks pointer identity, allowing a runner to reject a handle accidentally wired to a different store or pool.

`commit_page` and `commit_page_keeping` combine enqueue and acknowledgement for the existing store interface. `enqueue` separates those operations for callers that need a ticket. Each page keeps its own continuation interval. Kept leases are returned only with a successful durable result.

`enqueue_finish(ScopeFinish)` returns a `FinishTicket`; its `wait()` returns
`ChangeStats` only after durable commit. `finish_scope(lease, outcome, at, detail)`
combines those operations. Finish details are limited to 1,024 UTF-8 bytes and
count toward both transaction and pending-byte reservations together with the
lease payload. Non-page outcomes stay distinct from empty successful pages:
they preserve cursor/history and can never manufacture absence authority.

A ticket's cancellation does not cancel the accepted page. The envelope owns its byte permit independently of the receiver. The actor finishes the database operation, releases the input page, and then releases the reservation and sends the acknowledgement. A dropped receiver is counted. This also applies when a caller cancels `commit_page` after admission.

`close()` stops new admission and wakes producers waiting for bytes or queue space. Workers close their receivers and process accepted pages and barriers. `drain(grace)` closes admission, waits for workers, and returns final statistics. On grace expiry it aborts remaining owned tasks and joins them; the returned error includes final statistics and the number of failed workers. The grace bounds the cooperative draining phase. Joining after abort still depends on Rust tasks yielding and destroying their bounded state.

Dropping the writer, or cancelling its drain future, closes admission and aborts its owned tasks. Drop cannot await their destruction. Use explicit `drain` whenever the caller needs proof that all workers have been joined. An unacknowledged accepted page is reported as uncertain when its sender disappears; the adapter never claims cancellation proves a database rollback.

## Scoped store and barriers

`handle.fleet_store(&FleetLease)` returns `BufferedFleetStore`, which implements `InventoryStore`. Its admission, manifest, resume, claim, and depth-aware claim methods delegate to the engine's existing `PgFleetStore`. Coordinator epoch and account fencing therefore remain inside the database transactions that authorize those operations.

Commit and finish methods verify the work's account and use the writer. An independently valid work lease can still finish after its coordinator is replaced, matching the engine's drain semantics. `finish_scope` enters the FIFO lane directly and can share a transaction with independent pages or other finishes. The wrapper waits for an account-lane barrier before `sweep_summary` and `release_lease`, preventing cleanup or summary reads from overtaking accepted work whose caller was cancelled.

`flush_account` orders a barrier on that account's lane. It also waits for earlier pages of other accounts sharing the lane. `flush` concurrently orders one barrier per lane without spawning additional tasks. A barrier confirms that commands preceding its enqueue position have settled. Producers still waiting for admission can enter after that barrier; callers must first stop or join their producers when they need a complete job boundary.

Each barrier has the same bounded admission/acknowledgement deadline configured by `enqueue_timeout_ms`. A timeout does not cancel an in-flight commit. Accepted barriers are processed during ordinary close; a hard abort drops their senders and unblocks waiters with an uncertain-outcome error. A successful barrier does not convert an earlier page error into success.

## Failure handling

| Outcome | Adapter behavior |
| --- | --- |
| Invalid options or a page outside admission bounds | Return before enqueue |
| Queue or byte admission deadline expires | Explicitly report that the page was not enqueued |
| Successful batch | Return ordered results after PostgreSQL COMMIT |
| Batch definitely rejected by stale-lease or semantic validation | Isolate the original borrowed pages with individual transactions |
| Individually rejected page | Return its semantic error; preserve valid siblings |
| Any SQLx/storage error | Mark affected pages uncertain and perform no automatic replay |
| Backend returns the wrong number or kind of results | Close admission, mark affected tickets uncertain, and report a worker failure during drain |
| Forced shutdown or worker destruction | Drop pending senders, retain uncertainty, and release payload permits |

The definite-rejection allowlist contains `StaleLease`, `Invalid`, `Catalog`, `RuntimeCatalog`, `CatalogMismatch`, `Domain`, and `Record`. The engine validates that these batch failures occur before a successful COMMIT. Every SQLx error remains conservative, including a server error that might be known to have rolled back in a particular fixture. A lost COMMIT acknowledgement can describe a transaction that is already durable. A later stale-lease result cannot establish that the earlier transaction rolled back. Recovery must use persisted work cursors and the existing lease protocol.

Storage diagnostics emitted by the adapter contain page counts and optional SQLSTATE, not resource payloads, credentials, or raw database errors. The public handle's Debug output includes options and counters while excluding the store URL.

## Statistics and validation

Statistics distinguish accepted, committed, rejected, uncertain, and aborted pages; transaction attempts and successful batches; semantic-isolation batches and singleton attempts; dropped acknowledgement receivers; and completed barriers. Size fields record maximum observed batch pages/bytes and sampled payload reservation high-water marks. Active snapshots read independent relaxed atomic counters and are diagnostic rather than transactionally consistent. Final snapshots after a successful drain describe settled work. `successful_batches` includes successful singleton isolation calls, and `aborted_pages` is a subset of `ambiguous_pages`.

The existing `*_pages` counters remain page-only. Parallel `accepted_finishes`,
`committed_finishes`, `rejected_finishes`, `ambiguous_finishes`, and
`aborted_finishes` counters record terminal outcomes. `max_batch_items` counts
both kinds, while `max_batch_pages` counts just pages. Transaction counters cover
either kind. A cancelled finish ticket retains its payload reservation and owned
database obligation exactly like a cancelled page ticket; forced shutdown counts
an unacknowledged finish as both aborted and ambiguous, never as safely rejected.

The controlled-backend suite tests page/byte/row bounds, queue pressure, cancellation before and after admission, retained permits, per-page keep intervals, FIFO acknowledgement and barrier ordering, account lanes, first-page flush deadlines, forced shutdown, worker ownership, safe semantic isolation, and a backend that applies a transaction before losing its acknowledgement.

The PostgreSQL suite uses separate temporary databases and deliberate publication locks. It verifies grouped resource/outbox/cursor durability, COPY staging, late rollback and sibling isolation, continuation leases, coordinator takeover, account isolation, conservative SQLx errors, and cancellation/cleanup ordering against the actual store.

```sh
cargo test --locked -p inventory-writer --lib
cargo test --locked -p inventory-writer --test postgres_writer -- --ignored --test-threads=1
```

The PostgreSQL command requires `INVENTORY_POSTGRES_URL`. Use a disposable PostgreSQL test database service. It creates and drops fixture databases; it does not contact AWS.
