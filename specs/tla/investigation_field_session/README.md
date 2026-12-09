# Investigation detail and field-catalog session

Bounded safety model separate from the existing InvestigationPanel startup-failure model.
Pinned main: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`.

| Model action | Exact implementation |
| --- | --- |
| Request | `crates/cmdb-ui/src/investigate.rs:383–430,536–543` changes URL/node or reloads, clears record, increments generation; `investigate/worker.rs:59–67` replaces watch value. |
| TakeLatest | `investigate/worker.rs:166–185` observes latest; 198–209, 232–238, 242–251 select newer request over in-flight open, detail, or pending label consumption. 198–209 drops old session only when the observed URL differs; 128–133 aborts its pending label task. 229–231 retries a transient load on the next request still using that session. |
| OpenSuccess | `investigate/worker.rs:107–125,198–211` constructs a new session with a fresh task. |
| ReadDetail | `investigate/worker.rs:232–238` reads matching session. |
| ReadLabels | `investigate/worker.rs:136–147,239–263` consumes labels; absent/malformed catalog is a session-final unavailable result, transient read/task errors are retryable. The background task independently executes earlier; the abstraction chooses its result when consumed. |
| Publish | `investigate/worker.rs:264–309` emits original request generation; output may be stale on arrival. |
| Poll | `crates/cmdb-ui/src/investigate.rs:432–481` accepts only the current generation. |

Rust blobs: worker `cea6795b7db9055daa098f28d584d749391956ef`, panel `b616610e03894489743559672e9496bcb68f00aa`.

The model isolates configured URLs and a selected node, open/detail success, session-local labels, and the generation filter. It omits payload, database/runtime/thread failure, clear/missing/error outcomes, task shutdown, fairness and generation wrap. Separate matching-session mutation only retains a successfully decoded registry across a URL switch. Finite requests and queue bound are exploration bounds, not Rust channel capacities. End-of-bound inactivity is permitted, so deadlock checking is disabled; this is not a liveness claim. The reachability configs deliberately fail.

Run TLC with one named config at a time. TLC 1.8.0 (one worker): Healthy passed (959 distinct); ForeignLabels violates LabelsMatch (557 explored); StaleVisible violates VisibleIsCurrent (177); RetryReachable witnesses same-URL transient retry (180); FallbackReachable witnesses absent/malformed terminal fallback (49).
