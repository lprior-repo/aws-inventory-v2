# Page commit concurrency protocol

Ordinary pages whose resource and reference domains do not overlap can persist
concurrently. Completion, retirement, and exceptional broad reference domains
continue through the exclusive protocol. Public `PgStore` and `InventoryStore`
APIs, committed graph consistency, facet composition, complete-scope authority,
and work-lease generation/deadline fences retain their existing contracts.

## Read and write domains

A resource group is `(account, region, kind)`. A group's PostgreSQL advisory key
is `hashtextextended(ROW(account,region,kind)::text,14)`, matching the existing
schema-14 namespace. Full identities are still used for every resource and
candidate lookup; a hash collision can only cause extra serialization.

| Operation | Protected domain |
| --- | --- |
| Resource content, typed columns, facets, source grants, tags, and positive scope ownership | The resource's group |
| Active unresolved-reference and candidate insertion or removal | Source group and every old/new candidate target group |
| Incoming-reference selection after a target changes | Every candidate source group targeting a changed group, including other accounts |
| Reference authorization and replacement of a selected source's edges | The selected source's group and all its outgoing candidate target groups |
| Candidate matching, including ambiguity and alternative kinds | Every candidate target group, including groups with no matching resource yet |
| Complete-scope absence, source/facet retirement, containment traversal, and physical deletion | Exclusive reference gate plus the established lifecycle/resource/work fences |
| Projection queue replacement, revision allocation, acknowledgement, and rebuild markers | The existing projection publication fence `(14, 1)` |

Locking only existing target rows would fail to protect an empty match from a
concurrent insertion. Locking only the page's AWS account would fail to protect
incoming reference sources and foreign target accounts.

## Ordinary-page protocol

`commit/locking.rs` owns the lock plan; `locking/discovery.rs` contains the
candidate-domain query. Each attempt proceeds as follows:

1. Begin a transaction explicitly at `READ COMMITTED`, and take the shared
   transaction advisory gate `(14, 2)`.
2. Determine terminal inputs, including repeated continuation digests. Terminal
   inputs and child admission take lifecycle lock `14`. Under that fence,
   compute whether the transaction closes every remaining pending scope and
   introduces no new pending child. Only an actual queue drain rolls back and
   restarts with the exclusive gate. The restarted transaction rereads the
   predicate before enumerating account resource groups.
3. Set **G** to the transaction's resource/tag write groups. Set **S** to G plus every
   source group with an indexed candidate targeting G. The required domain
   includes S, every existing outgoing candidate target group from S, and new
   page reference targets. The base G stays fixed; read-only target groups do
   not recursively become changed groups.
4. Acquire the unique group advisory keys in numeric hash order. The lock
   function is an output expression, separate from the inner distinct key set
   and ordered by the key itself.
5. Recompute the required domain in a new statement after all lock waits. If it
   is wider than the held domain, roll back and restart with the larger set.
6. Validate and lock every exact work lease row, in `(sweep_id, scope_key)` order,
   before any page effects. Read and compose retained facets in input order.
   If composition activates a target absent from the lock plan, roll back and
   restart before content, grants, candidate, or graph changes are written.
   Positive membership work performed while loading is also rolled back.
7. Persist content, source authority, references, tags, child work, and the next
   work cursor. Resolve affected references synchronously in this transaction.
   Collect projection invalidations in a transaction-owned map.
8. Acquire `(14, 1)` once and flush the final projection keys or rebuild marker.
   Commit all inventory, graph, ownership, and work changes together.

At most 64 resource groups are admitted to an optimistic plan. The database
query returns at most 129 distinct domain representations: one group can appear
as both source columns and an encoded target scope, so 129 cannot fit in 64
groups. A broad domain or three failed optimistic attempts selects the
exclusive fallback. The fallback is acquired only after the previous transaction
has rolled back. There is no shared-to-exclusive advisory-lock upgrade and no
out-of-order extension of a held group set.

## Why the dependency reread closes the race

Every new-protocol candidate mutation holds its source group and its candidate
target groups. Once G is held, another writer cannot add or remove a candidate
targeting G. Once S is held, another writer cannot alter the source's active
references, evidence, or facets. Once every candidate target group is held,
matching rows and ambiguity cannot change during reconciliation.

A writer may commit an incoming source while the target page is waiting for its
first group locks. The post-lock query observes that commit, discovers the new
source group and its outgoing targets, and causes a full retry if needed. The
deterministic three-session regression test exercises exactly this schedule:
the new source first waits at publication; a blocker queues for its source
group; the target page waits for its target group; publication then releases
the source. The target must restart and wait for the newly relevant source
group before it can proceed.

PostgreSQL documents that consecutive statements at `READ COMMITTED` can observe
newly committed data, whereas a single statement retains its initial snapshot.
The separate post-lock statement is intentional. The explicit transaction
isolation also overrides a database or role whose default is `REPEATABLE READ`.

## Compatibility and remaining serialized work

Old reviewed page writers and completion writers take exclusive `(14, 2)`;
new ordinary writers take shared `(14, 2)`. PostgreSQL makes those modes
conflict, so the old protocol never overlaps the new domain protocol. A database
stores one checked reviewed catalog and its digest. `PgStore::create` refuses a
ready database, and `PgStore::open` reconstructs the registry from that pinned
catalog and verifies the digest. An unreviewed registry cannot be substituted
through public APIs. Direct SQL modifications bypass the protocol.

The transaction that drains a sweep uses the exclusive gate. It can recompose a
surviving resource from several source facets, remove parent trees, and
re-enqueue foreign graph endpoints. That established retirement protocol stays
serialized. A terminal listing with other pending work uses the narrow resource
domain. An empty terminal listing has no resource domain to enumerate. Explicit
`finish_scope` follows the same queue-empty rule.

Lifecycle lock `14` remains held for root admission, account/sweep identity,
child admission, and terminal transitions. It makes the queue-empty predicate
stable: claims and lease release only move between pending states; every
admission, resume, and transition out of the pending set uses the lifecycle
fence. The predicate subtracts terminal inputs and treats a child as new only
when its exact work key is absent. A child already in completed state does not
prevent a real drain. A nonterminal page in the batch still prevents completion.
Same-lease advances change the exact lease deadline, so a raced continuation
decision cannot pass subsequent lease validation with an obsolete checkpoint.

Account-wide group enumeration occurs only after the exclusive restart and its
fresh queue predicate. New roots admitted between attempts therefore prevent
early absence. Roots must still be seeded before collection begins; there is no
separate open-root-discovery marker. The existing completion function checks
the actual queue once more after all page and child writes.

Ordinary pages lock all candidate target groups exclusively, even when matching
only reads them. Pages sharing a target domain may therefore serialize. This is
a conservative boundary that preserves the existing graph result at commit;
throughput results must identify their reference shape and account distribution.
The projection publication fence remains global, but its hold interval begins
after resource and graph work, immediately before the durable commit.

The pending projection map contains at most 100,000 distinct resource keys.
Exceeding that bound collapses it to a full-rebuild request. Repeated invalidations
of a key preserve the last enqueue's deleted flag. Global outbox capacity is
checked again under `(14, 1)`, and stale acknowledgements remain guarded by exact
revision. Revisions still identify a coalescing latest-state feed, not every
intermediate mutation within one transaction. Dropping or rolling back a page
discards the local pending map together with its SQL transaction.

## Atomic page batches

`PgStore::commit_batch` accepts up to 256 independently leased pages. The graph
domain is the union of all their domains, every work lease is validated before
effects, page effects follow input order, and each drained sweep completes once.
COPY staging rows are consumed with `DELETE ... RETURNING` inside the upsert;
waiting for `ON COMMIT DELETE ROWS` alone would reuse earlier pages' rows inside
one transaction. Projection invalidations flush once after all effects. See
[BATCHING.md](BATCHING.md) for admission limits and uncertain-commit handling.

## PostgreSQL references

- [Read Committed transaction snapshots](https://www.postgresql.org/docs/19/transaction-iso.html#XACT-READ-COMMITTED)
- [SELECT output-expression evaluation after sorting](https://www.postgresql.org/docs/19/sql-select.html#SQL-SELECT-LIST)
- [Advisory locks, transaction lifetime, and lock memory](https://www.postgresql.org/docs/19/explicit-locking.html#ADVISORY-LOCKS)
- [Shared and exclusive advisory-lock functions](https://www.postgresql.org/docs/19/functions-admin.html#FUNCTIONS-ADVISORY-LOCKS)
