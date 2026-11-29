# Atomic PostgreSQL work batches

`PgStore::commit_work_batch(&[WorkCommit])` combines independently leased pages
and non-page terminal outcomes in one durable transaction. Its typed results
preserve input order: `WorkCommitResult::Page { result, kept }` or
`WorkCommitResult::Finish(ChangeStats)`. Only a page can return a retained
continuation lease. The optional retained lease is boxed in the mixed result;
the page-only APIs below retain their existing unboxed return types.

`WorkCommit::Finish(ScopeFinish)` contains a work lease, `ScopeOutcome`, observation
timestamp, and optional owned detail. It preserves `finish_scope` semantics:
the cursor and token history remain intact, and `last_complete` changes only
for `ScopeOutcome::Complete`. A denied, failed, partial, unsupported, or unobserved
finish can close queue work without granting absence authority. A complete
finish must pass the existing reviewed-stage and request-binding checks; an
unknown earlier pagination prefix remains nonauthoritative.

`PgStore::commit_batch(&[BatchCommit])` commits several already-fetched,
independently leased pages in one durable PostgreSQL transaction. It returns one
`(CommitResult, Option<WorkLease>)` per input, in the same order. Each item contains
the existing `PageCommit` and an optional `keep_ms` continuation interval.

The store validates every page's catalog, identity, continuation shape, and size,
then locks and validates every work lease before changing resource data. Work
rows are locked in canonical `(sweep_id, encoded scope_key)` order. Repeating a
work key in a batch is rejected. Consecutive pages of the same listing keep
their existing sequential checkpoint contract; a batch groups independent
listing leases.

For multiple inputs, one ordered locking query validates the lease rows. Its
ordinality is generated from the same canonical Rust key order, independent of
database text collation. Prepared inputs reject duplicate identities, and the
work queue has a primary key on that identity. Therefore exactly as many joined
rows as inputs, with every fence predicate true, proves complete coverage; a
missing row or any false predicate rejects the batch before effects. Generation,
authority generation, state, expiry, and the exact prior deadline are all
checked, including after a row-lock wait. The scalar lease query remains the
single-page path.

Effects are applied in input order, preserving facet composition, tag coverage,
source authority, reference reconciliation, and child-work ownership. The
transaction takes the union of all required graph lock domains. If any domain
expands during dependency discovery or facet composition, the whole transaction
restarts. Projection invalidations share one bounded accumulator and one final
publication fence. A sweep that becomes empty runs its final reconciliation
once, and its change counts are added to the last input belonging to that sweep,
including a finish.
That finish can receive deletion counts caused by a different, authoritative
listing in the same sweep; its own outcome does not become authoritative.
Queue drainage does not itself set the successful-sweep marker: the existing
`sweeps.completed` predicate still requires complete current-generation outcomes.
A drained sweep containing a denied or failed listing remains incomplete even
when its independently authoritative listings reconcile successfully.

`commit_pages(Vec<PageCommit>)` is an owned convenience API without retained
continuation leases. `commit_pages_keeping(Vec<PageCommit>, lease_ms)` applies one
keep interval to every input. The original owned single-page methods continue
to move successful lease/token data; the borrowed batch method clones only a
successful retained lease and its next token.

## Empty terminal batches

When multiple inputs are terminal and all observation, edge, unresolved-reference,
tag-observation, and child-work vectors are empty, the store combines terminal
queue updates and scope outcomes into one statement. Each page still passes the
normal context and source-authority validation first. A tag observation with
zero tag pairs is an effect and does not qualify. Non-page finishes can share
this operation with empty terminal pages. Batches with resource/tag/child effects,
nonterminal pages, and singleton calls retain input-order persistence and queue
transitions.

Homogeneous successful-page batches retain the established four-array SQL
statement. They allocate no finish-specific outcome, detail, or boolean arrays.
Mixed batches and batches containing only finishes use the generalized statement.
Dispatch checks the `Item::Page` variant, never the outcome text: a Complete
finish still retains its cursor and updates its scheduling time as described below.

The combined statement sets work state to done and clears the lease deadline.
For pages it clears the continuation token, records a complete outcome with no
detail, and retains prior scheduling time. For finishes it retains the cursor,
records the supplied outcome/detail, and updates scheduling time only for a
complete finish. Every input retains generation, authority generation, prefix
completeness, bindings, discovery context, and token history. An empty final
page may have an incoming lease token: completing it does not retroactively
authorize an unknown earlier prefix.

The affected queue-row count must match the validated input count. Final sweep
completion and absence processing run in a later statement under the unchanged
lifecycle and graph fences, after all terminal rows and outcomes are visible.
Source membership, prefix authority, and the two-complete-scan deletion rules
therefore remain part of the same transaction. The public single `finish_scope`
method remains available and uses the same prepared-work protocol.

## Admission bounds

`BatchCounts::try_add(&BatchCommit)` implements the same pure policy used by the
store. It leaves the accumulator unchanged when an addition fails. A bounded
producer can flush its current batch before admitting the item into a new one.
`pages()` and `payload_bytes()` expose its current reservation. Individual items
also expose `BatchCommit::payload_bytes()`.

`BatchCounts::try_add_work(&WorkCommit)` applies those limits across both kinds;
`items()` exposes their combined count. Finish payload accounting includes all
lease identity, bindings, context, cursor, and UTF-8 detail bytes. Each detail is
limited to `MAX_OUTCOME_DETAIL_BYTES` (1,024 bytes), independently of the aggregate
byte limit. `pages()` continues to count pages only; `items()` counts all admitted
inputs. The writer also reports page and total-item counts separately.

| Aggregate quantity | Maximum |
| --- | ---: |
| Independently leased inputs, pages plus finishes | 256 |
| Observations | 100,000 |
| Direct edges | 10,000 |
| Unresolved references | 10,000 |
| Tag observations | 50,000 |
| Total tag key/value pairs | 50,000 |
| Child work items | 10,000 |
| Variable input payload | 64 MiB |

Payload accounting includes record bytes, identity and scope text including
branches and parents, reference values and paths, tags, exclusions, bindings,
discovery context, and continuation tokens. It is logical variable payload, not
Rust structure, allocator, SQL encoding, or PostgreSQL memory. Bound both queued
page count and queued bytes, and reserve headroom for encoding and database
work. Lower producer limits may be configured independently.

Existing single-page limits remain unchanged. The new aggregate 64 MiB limit
applies to the batch APIs, including a batch containing one page. Empty batches
return an empty result without opening a transaction.

## Failures and cancellation

An invalid page, stale lease, or other semantic rejection rolls back the whole
batch. Because the API borrows inputs, the caller may isolate valid independent
pages after a definitely rejected batch. Resource data, memberships, facets,
reference candidates, graph edges, scope outcomes, child admission, continuation
checkpoints, and projection publication roll back together. A late failure does
not leave earlier input pages committed.

Every fallible semantic result calculation occurs before `COMMIT`. A
`StoreError::Sqlite(sqlx::Error)` retains the historical error-variant name even
for this PostgreSQL store. Treat a SQL or transport failure as an uncertain
commit acknowledgement unless its transaction outcome has been independently
established. This API does not introduce page receipts. A stale lease after a
retry does not prove that the original transaction failed, and uncertain batches
must not be split and blindly replayed.

Dropping the commit future before commit causes SQLx transaction rollback and
discards the local projection accumulator. Cancellation while commit is already
being acknowledged can still have an uncertain outcome. A writer service should
own admitted requests through final acknowledgement, stop new admission during
shutdown, and drain those requests before closing its database pool.

Fleet coordinator fencing remains at manifest, root admission, resume, and work
claim operations through `PgFleetStore`. Already-issued `WorkLease` generations
and exact lease deadlines remain the page-commit fence, including batched
commits. A batching adapter must continue delegating guarded admission and claim
operations through that capability wrapper.
