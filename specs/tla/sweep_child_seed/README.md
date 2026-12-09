# Sweep child seeding at the durable page boundary

Pinned source: 9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1. This models child work from an actual sweep page, not the probe frontier. SweepPage, WorkQueueLease, and MemoryQueue explicitly leave mid-sweep child admission outside their behavioral scope.

| Model action / guard | Current source |
| --- | --- |
| Two parent pages may offer the same encoded child in one sweep | crates/sweep/src/execution/page/child/work.rs:42–78,255–263 assembles work per observed row. Equal child scope and sweep are fixture assumptions. |
| Stage only one child-producing parent transaction; stale parent rejected before effects | crates/engine/src/inventory/postgres/commit/locking.rs:53–67,95–105 selects the exclusive reference fence; commit/batching/leases.rs:5–15,38–49 checks parent state, token, generation, authority and observation deadline under lock. |
| Publish new child and parent advancement together | commit.rs:278–295,329–346 persists child work then advances the parent inside one transaction; commit/queue.rs:10–32,35–49 binds cursor and seeds without last-complete inheritance. commit.rs:224–236 shapes results then reaches one commit. |
| Duplicate key preserves child payload and its progress | schema/shared.rs:27 keys queue by sweep and encoded scope; work/seed.rs:31–53 inserts in supplied order with ON CONFLICT DO NOTHING, not replace or update; commit/queue.rs:10–32 advances the accepted child's own cursor independently. |
| Rollback leaves neither a new child nor parent advancement | commit.rs:206–208,219–222,227–236 retries modeled transactional fallbacks only after rollback; unknown commit acknowledgements are separate. |

One child progresses through queued, first claimed, continuation committed,
and finished **high-water milestones**, not the raw SQL states. Returning
to ready on a continuation or retaining the lease is abstracted away. A
duplicate seed cannot erase prior progress; this does not say the entire
child lifecycle is monotone. Payloads 1/2 identify which seed was first
published, without endorsing either as the proper application bindings.
Expected reachability witnesses are not production defects.

Limits: one sweep, one child key, two distinct parents, available regions,
single-page parent transactions, normal serialized child-producing writes
and child progress only between parent transactions. This does not prove
key/binding equivalence, repeated parent token semantics, lease renewal or
expiry, scheduling fairness, crash durability, SQL timing, or Rust refinement.
No runtime changes or native execution.

Official TLC 1.8.0, one worker, jar SHA-256
28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b:

| Config | Observed result |
| --- | --- |
| Source | Pass, 141 generated / 88 distinct states |
| EarlyChild | Expected VisibleWithParent failure: 2 distinct |
| OverwriteChild | Expected FirstCommittedPayload failure: 30 distinct |
| OverwriteCursor | Expected ProgressNeverReset failure: 44 distinct |
| DuplicateAfterContinuationReach | Expected witness: 59 distinct |
| RollbackReach | Expected witness: 6 distinct |
