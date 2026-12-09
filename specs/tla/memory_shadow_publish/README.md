# Memory-shadow PostgreSQL publication boundary

This model covers the narrow durable tail of backlog #20, not the volatile
queue model or the synthetic claim-token checks in `work_queue_lease`. On main
`9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`, the PostgreSQL implementation is
`crates/engine/src/inventory/postgres/commit/memory_replay.rs` (blob
`f1fdc743e36bc7611ec8d5d25bd8de6d7dbbbee3`). Its caller is
`src/sweep_command/enabled/backend.rs` (blob `f89a9b72f6fccf2d8f3c9b8184db6bdb5ff19b0f`).

| Model transition | Source mapping |
| --- | --- |
| Preflight and cooperator wins before exclusive lock | Preflight reads freshness without reserving it (42–65); caller checks before collecting into memory. Model starts with a fresh, complete-trace attempt. |
| Acquire and admit | Acquire/fsync/transaction (89–136), exclusive reference lock then lifecycle lock and synchronous commit (138–149), validate account and check freshness again before inserting manifest (378–408). A competitor committing relevant same-account history before the lock makes this attempt ineligible. |
| Replay, verify, and flush | Replay bounded trace, finish drain, verify and flush projection before dispatch (149–166). Replay windows must not finalize when future seed events are not yet admitted (298–360). The model treats replay as one private step. |
| Pre-dispatch stop or failure | Bias cancellation until final check (90–105, 116–136, 138–180); discard uncommitted transaction, detach interrupted connection when required (99–103). |
| Dispatch and settle | Await COMMIT without racing the cancellation token (181–186). Success acknowledges durable effects. Transport loss may have committed or not; no automatic replay (67–72). A cancellation requested after dispatch may coexist with successful acknowledgement. |

The bounded abstraction models one account, one attempt and a cooperative
competing operation before the locks are held. `writes` holds symbolic
transaction-local steps; `store` is the shadow contribution visible to a fresh
reader, not the rival's data. The verified bit is a step marker, not an actual
persisted column. PostgreSQL transaction atomicity, fsync, synchronous commit,
lock cooperation, and continued ownership of the publish future are
assumptions. This does not prove SQL predicates, PostgreSQL or Tokio
refinement, crash liveness, caller task abortion, resumed/nonfresh account
publication, or status reporting outside the durability boundary. The
`unknown` outcome denotes possible transport ambiguity; not every PostgreSQL
error is ambiguous.

Run the bounded select cases with official TLC 1.8.0:
`java -Xmx192m -cp tla2tools.jar tlc2.TLC -workers 1 -config Good.cfg ShadowPublish`.

| Configuration | Expected result | Distinct states |
| --- | --- | ---: |
| Good | Completes all safety checks | 31 |
| NoFreshness | Mutant violates SameAccountFreshness | 14 |
| SkipVerification | Mutant violates AllOrNone | 25 |
| RaceCommit | Mutant violates PublishedOnlyOnCommitOutcome | 32 |
| RivalRejected | Intended rival refusal reachability witness | 15 |
| UnknownDurable | Intended ambiguous but durable COMMIT witness | 27 |
| LateStopSuccess | Intended late cancellation with success witness | 29 |

The six controls intentionally exit 12. Their counterexamples demonstrate
bounded modeled traces, not observed production failures.
