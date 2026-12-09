# Graph rebuild and sweep exit classification

This model covers the callers of graph projection, not the outbox lease, acknowledgement transaction, or graph backend fence. Source pin: `7294d32f4685577e08d9d2655b8878f3f43467ed`.

| Model transition | Rust binding |
| --- | --- |
| `Connect` | `src/graph_rebuild.rs:18–30,55`: folds store setup, any rebuild request, and backend construction into a pre-batch success or error; construction does not prove reachability. |
| `Budget`, `CanBatch`, `BatchFailure`, `BatchReport` | `src/graph_rebuild.rs:56–71`: decrement before each attempt; an offline report, incomplete rebuild, empty queue, or zero acknowledgement stops the drain. Calls made by sweep have a limit of 100,000; the model checks a small limit of three. |
| `ReadSnapshot`, `ReadFailure` | `src/graph_rebuild.rs:31–46`: explicit rebuild requires an online terminal report and a separate read showing zero pending and no rebuild request. For sweep, `src/sweep_command/enabled.rs:24–32,59–89` discards the report after drain success and reads projection state separately; the exit order is 4 (collection work remaining), 3 (requested drain still incomplete), 2 (collection incomplete), then 5 (attempted projection still incomplete), otherwise 0. |
| `Bound` | **Model bound only.** The explicit rebuild caller supplies `None` and has no fixed batch limit. A bound outcome is not proof that production rebuild terminates under ongoing writes. |

A fresh read means a separate call after the drain report, not that the graph remains stable after the read. Reports and later snapshots are deliberately independent over a small finite domain; the model exercises caller decisions and does not claim that every pair is emitted by a real server. The sweep phase here assumes graph projection was requested; no-endpoint behavior is outside this slice. Pool shutdown, transport timeouts, JSON output errors, and cross-store atomicity are also out of scope.

## TLC

TLC 1.8.0, one worker, `Limit=3` and `MaxPending=2`:

- `GraphRebuildCaller.cfg`: 13,168 generated / 9,360 distinct, no violations. The finite-model progress property assumes enabling external operations eventually return. Its terminal set includes the artificial bound for explicit rebuild.
- `GraphRebuildCaller_stale.cfg`: trusting the drain report instead of the later result violates `SuccessUsesFreshState`.
- `GraphRebuildCaller_offline.cfg`: dropping the offline check violates `SuccessNotOffline`.

The two alternatives are intentionally failing diagnostic configurations, not production behavior.
