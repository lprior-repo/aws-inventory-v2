# Group-writer owner and shutdown

Models the **in-process task owner**, not the existing PostgreSQL transaction
\`commit_lifecycle\` model. Source snapshot f3591adaa7d17b388ccbe9cf45dbd3d6f7af1a63.

| Model action | Rust transition |
|---|---|
| NoRuntime | owner.rs:27–28 returns Runtime before any spawn |
| Start | owner.rs:29–54 allocates semaphore/channel/lane tasks and returns an undrained Owner |
| Close | owner.rs:57–61; producer.rs:370–373 closes admission and signals the lanes |
| Settle | owner.rs:65–79 observes clean worker exit, worker error or JoinError; lane.rs:25–54 ordinary and error outcomes |
| Tick and TimedOut | owner.rs:59–65,80–83 computes one deadline and stops timed joins at timeout |
| Join, NormalLoopDone | owner.rs:64–79 accounts for each joined outcome until no task remains |
| AbortAll | owner.rs:86–88 issues cancellation, without equating abort request with completed join |
| Join after AbortAll | owner.rs:89–93 waits for every remaining task result; this await has no second timeout |
| Return | owner.rs:94–104 marks drained, snapshots stats, returns shutdown error iff expired/failed |
| Drop | owner.rs:107–113 when undrained, closes admission and calls abort_all; no synchronous join |

The model checks normal or failed return only after join, clean/error verdict,
failure count bounds, and no runtime-error spawn. TLC completed 477 states;
enabling the mutation which returns immediately following timeout breaks
ReturnedImpliesJoined. Graces are logical ticks (including zero and overflow
interpreted as immediate); task counts are bounded. The model does not prove
OS tasks always settle, work conservation, account barriers, semaphore counts,
underlying database effect completion, or wall-clock liveness after abort.
Tokio may settle ready work at the deadline; the model permits a join or
timeout when an outcome is ready in that abstract step, rather than imposing
a false physical ordering. No fairness/deadlock claim. Next separate slice is
per-lane queue/latch/commit-delivery composition.
