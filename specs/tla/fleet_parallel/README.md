# Fleet parallel account scheduler (backlog #37)

Source pin: AWS Inventory v2 main `2e5e0eb58268dea231748894d330fffcc23a0301`. This spec covers one scheduler invocation and one already-selected shard. The separate `fleet_lease` model describes database account ownership, not queue distribution. GitHub PR searches for “parallel account scheduling” and “FleetParallel” found no matching title/body.

| Model transitions | Rust correspondence |
|---|---|
| `Init`, `Window` | `crates/fleet/src/parallel.rs:66–80,192–211`: shard-selected vector, workers limited by requested workers/active accounts/selected size, quotient/remainder per-worker slots. TLA worker ordinals and target slots are 1-based. |
| `StartWorker`, `SpawnError` | `parallel.rs:81–128`: scoped thread spawn in ordinal order; failure cancels siblings and stops further spawning. `Skipped` records unstarted worker positions, not OS handles. |
| `Pull` | `parallel.rs:154–176`: relaxed atomic fetch-add uniquely distributes selected indices; finite `buffer_unordered(active)` window includes enqueued but not yet started futures. Reads past the end are equivalent to observing exhaustion, not extra accounts. |
| `Cancel`, `Authorize` | `parallel.rs:80,123–126,179–184,240–244` and `orchestration.rs:123–164`: shared child cancellation and the last cancellation check before entering the runner. `Authorize` linearizes that check, not the first SDK/API I/O. An already authorized runner can make an external call after cancellation races past that check. |
| `Settle`, `Exit` | `parallel.rs:174–189` and `orchestration.rs:167–195,224–244`: settled execution/skip yields a target-labelled report; reserve failure cancels and drains the same buffered stream without retaining further results. The model can still pull queued accounts to settle as cancelled while draining. |
| `Panic`, `Join`, `Return` | `parallel.rs:103–120,132–151,214–244`: panic drops owned futures, signals cancellation through the guard, and is observed on join. Pre-panic reports are represented only as prior settlements, not as transferable results from the failed worker. All started workers are joined before successful aggregation or worker-error return. |

The bounded model checks unique dispatch ownership, no overall/per-worker overcommit, no new authorized job after sampled cancellation, joined workers and no occupied slots before return, and one result for every account when the scheduler returns successfully. That result can describe cancellation or timeout; scheduler success is not account success.

The model omits preflight runtime rejection, preallocation errors before workers start, fallible post-join aggregation, distinct result classes, Tokio scheduling/lock fairness, unbounded runner progress, wall-clock timeout/grace, concurrent fleet invocations, and durable settlement of detached/external side effects. It checks no reachable nonterminal protocol deadlock in the configured bounds, not that a real account operation always settles. Successful aggregation assumes reports retain their selected identity; production additionally validates this in `AccountOutcome::new`.

## TLC receipts

Using the pinned TLC jar (SHA-256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`); both positive configs enable deadlock checks.

| Config | Result |
|---|---|
| `FleetParallel.cfg`: 4 accounts, 2 workers, 3 slots (2+1) | Passed; 6,206 distinct states. |
| `FleetParallel_empty.cfg`: empty shard | Passed; 4 distinct states. |
| `FleetParallel_overbook.cfg`: unconditional remainder slot per worker | Rejected by `WindowBounds` (exit 12): model admitted four slots with cap three. |

Example: `java -cp "$TLC_JAR" tlc2.TLC -workers 2 -config FleetParallel.cfg FleetParallel`.
