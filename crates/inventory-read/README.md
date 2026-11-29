# Native PostgreSQL inventory reads

`inventory-read` provides bounded pages and file exports over the native
`inventory.resources` projection. It is separate from the writer and from the
existing UI APIs that return exact counts, tag metadata, and record sizes.

Header pages query the existing resource primary key. They do not run `COUNT`,
read typed record tables, calculate record lengths, or retrieve tags. A tag
predicate adds an indexed `EXISTS` lookup only when explicitly requested.
The reader opens its own read-only pool with a configurable connection limit,
acquisition timeout, statement timeout, and maximum snapshot lifetime.

## Rust API

```rust,no_run
use inventory_read::{PageBudget, QuerySpec, Reader, ReaderOptions};
use tokio_util::sync::CancellationToken;

# async fn example(url: &str) -> Result<(), inventory_read::ReadError> {
let reader = Reader::open(url, ReaderOptions::default()).await?;
let query = reader.prepare(QuerySpec {
    account: Some("111111111111".into()),
    region: Some("us-east-1".into()),
    kind: Some("AWS::EC2::Instance".into()),
    ..QuerySpec::default()
})?;
let cancel = CancellationToken::new();
let first = reader.live_page(&query, None, PageBudget::default(), &cancel).await?;
if let Some(cursor) = first.next.as_ref() {
    let next = reader.live_page(&query, Some(cursor), PageBudget::default(), &cancel).await?;
    println!("{}", serde_json::to_string(&next)?);
}
reader.close().await;
# Ok(())
# }
```

`QuerySpec` validates account, region, and kind using the existing core types.
Literal search accepts at most 256 UTF-8 bytes, escapes SQL wildcard characters,
and searches name, ID, and kind. Tag keys accept up to 512 UTF-8 bytes and values
up to 1,024 bytes. Changed-time filtering is inclusive at `changed_since_ms` and
exclusive at `changed_before_ms`. Every value is a bound SQL parameter.

The ordering is the database's native `(account, region, kind, id)` primary-key
ordering. No `OFFSET` or separately sorted `COLLATE "C"` projection is introduced.
Filters outside the primary-key prefix can still require substantial scanning;
statement deadlines bound that work. The library does not promise an index for
every arbitrary substring, tag, kind, or time filter.

`PageBudget` defaults to 256 rows and 1 MiB of retained header data. Its hard
limits are 1,000 rows and 16 MiB. The byte estimate includes identity strings,
name, hash/timestamp overhead, and stops before admitting a row that would
exceed the budget. A page may contain fewer rows and still have a next cursor.
A single oversized row produces an error; it is never silently skipped.
Driver buffers, allocator overhead, and PostgreSQL executor memory are not
represented as exact process RSS by this retained-byte budget.

`Reader::detail` and `Snapshot::detail` reuse the existing verified stored-record
decoder. They check the requested query against the key and perform a
length/tag-byte preflight before loading the payload. Header pages remain
independent of that work. Record exports batch detail retrieval by kind,
preserve input order, and check header/detail hashes. Their aggregate detail
budget is twice `max_record_bytes`, with an absolute 64 MiB ceiling. Lower
`page.max_rows` when a page of large records exceeds that aggregate budget.

## Cursor contracts

`Cursor::parse` accepts a bounded, versioned token with a typed resource key.
The token includes a canonical query fingerprint and a database contract:

- the public connection endpoint, database name, and PostgreSQL database OID;
- the stored catalog digest and native schema/order version;
- collation provider, locale, stored collation version, and actual runtime
  collation version;
- a random session nonce for an explicitly pinned snapshot.

Changing a predicate, catalog, database endpoint, collation contract, or snapshot
session rejects the cursor. Page size is deliberately independent: a caller
can safely lower the next page's row or byte budget.

The checksum detects accidental corruption. It is not an authentication code,
an access-control mechanism, or encryption. Database privileges remain the
authorization boundary. The database contract identifies a logical endpoint;
it is not a globally unique identifier for every physical clone or restore of
that endpoint.

## Live traversal and pinned snapshots

`live_page` creates and finishes one repeatable-read transaction per page. A
cursor survives process restarts, but later pages can observe newer commits.
Rows inserted behind the cursor may be absent from the traversal; already
emitted rows are not revisited after an update or deletion. This is useful for
bounded resumable traversal of current state, not for change-data capture or a
point-in-time historical export.

`Reader::snapshot` pins one read-only repeatable-read transaction. All of its
pages and details observe that transaction's database snapshot, including
while writers update or delete current rows. Its cursor works only with that
same live `Snapshot`. Calling `finish`, losing the session, exceeding the
snapshot lifetime, or cancelling an admitted database operation ends its
usability. A new connection cannot resurrect the old snapshot. The wrapper
takes ownership of its transaction during each admitted operation so a dropped
operation cannot leave a partially cancelled snapshot available for reuse.

Server-side statement, idle-transaction, and transaction deadlines accompany
the client lifetime deadline. The implementation targets the native store's
PostgreSQL 18-or-newer requirement and schema version 14.

## Atomic JSONL export

```rust,no_run
use inventory_read::{ExportMode, ExportOptions, Reader, Query};
use std::path::Path;
use tokio_util::sync::CancellationToken;

# async fn example(reader: &Reader, query: &Query) -> Result<(), inventory_read::ReadError> {
let summary = reader.export(
    query,
    Path::new("inventory.jsonl"),
    ExportOptions { mode: ExportMode::Snapshot, ..ExportOptions::default() },
    &CancellationToken::new(),
).await?;
println!("{} rows, {} bytes, SHA-256 {}", summary.rows, summary.bytes, summary.sha256);
# Ok(())
# }
```

The first JSONL line records the artifact version, query, catalog, database
contract, projection, and consistency mode. Header lines contain identity,
name, content hash, first-seen time, and last-changed time. `Records` adds exact
stored CBOR encoded as hex, observed tags, tag truncation, and tag coverage.
Interpreting numeric CBOR field IDs requires the matching reviewed catalog;
the export does not invent original AWS field names or embed the entire catalog
on every page.

The file writer reuses a bounded serialization buffer and a 256 KiB output
buffer. It enforces row, line, record, and total output budgets before accepting
additional output. Snapshot export defaults to at most ten million rows and
1 TiB of output, and publishes only after all rows are read and the transaction
finishes successfully.

Publication creates an owned `OUTPUT.partial`, flushes and synchronizes it,
and uses a same-directory hard link to publish without replacing an existing
destination. The parent directory is synchronized before cleanup and again
after cleanup. A successfully published artifact can therefore be reported
with a distinct cleanup error if a later directory sync or removal fails.

An adjacent `OUTPUT.lock` uses an operating-system file lock. It remains as an
empty reusable lock file after completion; leaving that inode in place avoids
two concurrent owners locking different replacement lock files. The partial
data file is also locked. The output directory is caller-controlled and must
support local file locking, hard links, and directory synchronization.

### Checkpointed live export

Set `mode: Live` to durably checkpoint each completed page. The writer first
flushes and fsyncs the data prefix, then atomically replaces and synchronizes
`OUTPUT.checkpoint.json`. This records the completed byte length, row count,
prefix SHA-256, next live cursor, projection, and query/database/catalog
contract. A new process can use `resume: true` to continue.

Resume validates the checkpoint contract and recomputes SHA-256 over the saved
prefix before it truncates any uncheckpointed tail. It rejects a changed query,
projection, catalog, endpoint, corrupt prefix, unsupported checkpoint, or a
checkpoint beyond the new row/byte budget. An interrupted final page is read
again after its uncheckpointed tail is removed. The finished artifact contains
each emitted traversal position once; it still has the changing-source
semantics described above.

Snapshot export rejects `resume: true`. Failed snapshot exports remove only
their owned partial file. Interrupted live exports preserve their last durable
checkpoint and partial prefix. An already published final destination is
always preserved, including when a prior process stopped during cleanup.

## CLI

The root CLI supplies `read page` and `read export`. Use a separately configured
reader connection string via `INVENTORY_READER_DATABASE_URL`:

```sh
aws-inventory read page --account 111111111111 --page-rows 256
aws-inventory read export --mode snapshot --projection headers --output inventory.jsonl
aws-inventory read export --mode live --output inventory-live.jsonl
aws-inventory read export --mode live --resume --output inventory-live.jsonl
```

The CLI accepts inline bounded filters or a JSON `QuerySpec` file. Resource
pagination returns structured JSON containing rows, retained bytes, a contract
hash, and the next opaque cursor. Neither pages nor exports issue AWS calls.

## Validation and measured scope

Pure tests exercise cursor contracts, malformed tokens, query bounds,
serialization limits, locking, publication races, checkpoint validation, prefix
hashes, and uncommitted-tail recovery. PostgreSQL tests use real native engine
fixtures for snapshot visibility, cursor binding, bounded pools and deadlines,
cancelled transactions, filters, details, and export recovery.

`tests/read_probe.rs` is an explicitly invoked, ignored probe. It defaults to
one million resource-header rows across ten thousand accounts, checks complete
monotone keyset traversal, records bounded page latency and process memory,
and captures a deep-page `EXPLAIN (ANALYZE, BUFFERS)`. It measures the header
reader only. It does not measure AWS API throughput, ingestion, complete record
export, or the requested 16-core/128-GB production hardware. Run it alone on a
quiet host and preserve the build profile, source hash, catalog, database
configuration, and raw result before interpreting its numbers.
