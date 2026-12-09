# PostgreSQL commit receipt boundary
Pinned Rust source: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`.

One nonempty `PgStore::execute_prepared` invocation, shared or exclusive initially, up to four fresh READ COMMITTED transactions. This complements `commit_lifecycle` (lock, queue and drain semantics), rather than modeling writer actor scheduling, external replays or memory-shadow publication. The key distinction is **an explicit rollback that succeeds permits internal retry; an error delivered at COMMIT does not tell this caller whether its write is durable**. No change to Rust behavior is proposed.

| Transition | Source evidence (`crates/engine/src/inventory/postgres/`) |
| --- | --- |
| Begin / forced exclusive fourth attempt | `commit.rs:188–205`, `commit/locking.rs:13,89–93`. The model numbers attempts 1–4; the source numbers them 0–3. Exclusive mode never downgrades. |
| Shared acquire requests retry (discovery or contention) | `commit.rs:206–209`, `commit/locking.rs:95–126,141–164`. Mode can stay shared with an expanded held set, or switch to exclusive. |
| Partial stages or expanded coverage request retry | `commit.rs:210–223,245–266,269–309,357–378`, `commit/locking.rs:168–186`. Previous items can have effects buffered within the same transaction. |
| Prepare outbox and result, deferred settle | `commit.rs:224–234`, `commit/lifecycle.rs:139–148`. Deferred contention switches mode before explicitly rolling back. No result collection can fail after issuing COMMIT in this function. |
| Explicit rollback succeeds before retry / rollback itself errors | The `tx.rollback().await?; continue` triples at `commit.rs:207–208,221–222,232–233`. The `?` exits and does not begin another attempt. |
| Send, physically committed, confirmed receipt, or unresolved SQL error | `commit.rs:235–238`; `commit.rs:62–85,88–111` preserve the public outcome, and `commit/batching.rs:163–175` constructs owned return values without returning a new fallible result. `Committed` is a deliberately separate DB-side abstract event, not a second Rust call. `Ack` is the `await?` returning success. A SQL error from either side of abstract DB durability exits, not restarts this lock loop. |

Retry guards are abstract: plan enlargement, contention and coverage are one oracle per stage. Explicit pre-COMMIT errors represent the logical end of this invocation, not proof of when PostgreSQL or SQLx releases its locks after a dropped or disconnected transaction. No client-drop/restart policy, exact SQLSTATE classification, concurrency, server/transport instrumentation, retrying caller semantics, DB replica guarantees, liveness/fairness, typed Verus proof, or source refinement is claimed. The defensive loop-exhaustion error is not asserted reachable: the abstract exclusive attempt cannot request another lock fallback, consistent with the shared-only paths listed above. Empty work takes the fast path outside this model.

## Reproduce
Official TLA+ Tools v1.8.0 pinned SHA-256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`. Run from this directory (using a separate metadata dir and no committed traces):

```text
java -Xmx192m -cp /path/tla2tools.jar tlc2.TLC -workers 1 -metadir /tmp/receipt-states -config Positive.cfg PgCommitReceipt
```

The positive safety check passed 96 distinct / 215 generated (depth 16, deadlock check enabled). Expected invariant violations (TLC 12; distinct states at detection):
- `EarlySuccess.cfg`: 22, publication before acknowledgement.
- `RetryLostAck.cfg`: 92, risk of more than one COMMIT submission for one invocation.
- `SkipRollback.cfg`: 15, retry begins without discarding the old transaction.
- `FinalAttemptReachable.cfg`: 69, intentional false invariant shows a fourth attempt can be explored.
- `LostAckReachable.cfg`: 38, intentional false invariant shows durable effects can coexist with a returned SQL error.
