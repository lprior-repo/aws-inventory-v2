# PostgreSQL sweep completion and history marker

Pinned source: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. This model is about the eligibility, source timestamp and transaction visibility of a particular **sweep history marker**, not transaction retry or receipt delivery (see PgCommitReceipt), not admission/resume, and not which resource rows retirement deletes.

| Model transition | Implementation boundary |
| --- | --- |
| `Begin` | An existing manifest at `crates/engine/src/inventory/postgres/work/manifest.rs` and a transaction-local work/outcome snapshot. On commit path `commit.rs:210–224,245–264` persists the batch before calling drain; terminal row/outcome update examples are `work.rs:65–78` and `commit/queue/terminal.rs:12–24`. On excluded seed path, `work.rs:27–48` and `work/seed.rs:40–53` insert excluded queue/outcome together. Pending covers any queue state other than 2. |
| `Skip` / `Stage` | `completion.rs:41–45,91–102` checks no pending work before normal mark; `completion.rs:12–30` only calls the excluded-root mark if no queue row is nonterminal or visited (generation other than zero). `completion/success.rs:4–16` marks an unfinished manifest only if no current positive-generation authority has an outcome other than complete. A generation-zero excluded row has an unobserved outcome but does not veto the marker. A current authority with a missing outcome is treated as partial by SQL; this is collapsed into the modeled partial case for eligibility, without claiming timestamp equivalence for missing outcomes. |
| `QueueEnd` and `historical` | Historical omitted root outcomes can be written before mark by `completion.rs:44` / `completion/unobserved.rs:10–18,54–78`, but `completion/success.rs:4` joins outcomes to the same sweep's queue when computing max observed time. The model assigns the optional omitted root a higher old stamp to exercise the exclusion. Every ready fixture row has an outcome stamp, so SQL's caller-time fallback on empty join is outside the model. Reader orders by persisted `ended_at` then sweep ID, not commit time (`crates/engine/src/inventory/sweep_history.rs:39–55`). |
| `FinishWork` / `Commit` / `Rollback` | Normal mark precedes authority staging, retirement and outbox work in `completion.rs:44–60`; effects stay within the caller-owned transaction until `commit.rs:224–236`. Excluded-path mark has no corresponding retirement phase; `FinishWork` is simply the eventual transaction boundary for that path. Rollback abstracts failures before durable commit only; never implies that an ambiguous COMMIT reply rolls back. |

## TLC 1.8.0, one worker

| Config | Expected result | Distinct |
| --- | --- | ---: |
| Positive | Type, visibility, current-authority, timestamp and successful-marker invariants pass | 1,693 |
| EarlyPublish | Mutation publishes marker before commit and violates visibility | 656 |
| IgnoreAuthority | Mutation allows partial current authority and violates eligibility | 1,520 |
| IncludeHistory | Mutation uses an omitted historical stamp and violates queue-only time | 1,515 |
| ExcludedReachable | Expected source reachability: seed consisting of exclusions can leave a successful history marker | 1,676 |
| RollbackReachable | Expected source reachability: reconcile/transaction abort after a mark was staged | 1,155 |
| HistoricalTimestampReach | Expected source reachability: a marked sweep can have a timestamp below an omitted prior-root stamp | 1,515 |

An excluded-only marker does not prove a sweep observed any deployed resources. Nor does the clock control prove observed production clock regression or a bug: the model deliberately allows an older persisted timestamp to sort above current observations, and does not model a second complete sweep or verify its ranking. Existing source tests for success, failure and tie-breaking are in `crates/engine/tests/serve_resolution.rs:141–207`; none were run here.

Two rows, one account/sweep, one serialized lifecycle transaction. No UUIDs, lock scheduling, child staging, physical persistence, multi-sweep timestamp order, repeated finalization, PostgreSQL SQL execution, native tests, liveness, or Verus/refinement proof. The bounded model treats positive noncurrent authorities, stale old leases, missing timestamps and arbitrary generation shapes as outside scope. SQL's compare-and-set on `completed=0` is left intact and not exercised.

Use official `tla2tools.jar` SHA-256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`. Copy module and desired config into scratch, then run `java -Xmx192m -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config Positive.cfg PgSweepCompletion`. Every other config deliberately fails its indicated invariant (exit 12). Keep logs and generated traces out of source control.
