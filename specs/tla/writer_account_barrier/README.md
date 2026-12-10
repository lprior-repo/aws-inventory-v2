# Account-filtered writer barrier

Scope: the in-process barrier used by the buffered fleet sweep at source commit
`4dab443bcd953d2a62a06a56b15ee74096411831`. This is not the writer owner's
global shutdown model, the lane FIFO flush, or proof that a PostgreSQL
transaction committed.

| Step | Exact Rust boundary |
| --- | --- |
| `Accept` | `crates/inventory-writer/src/producer.rs:247–281`: validation plus lane, byte, and queue reservations precede tracking; no await from accepted increment through enqueue. |
| `Report` | `producer.rs:123–150,154–161`: outcome-unknown or destruction with unsent sender sets sticky uncertainty; a definite rejection or a dropped reply receiver alone does not. `commit.rs:40–69,128–158` validates acknowledgement count/kind before delivery and classifies database error versus known rejection. |
| `Settle` | `producer.rs:68–71,154–162`: every owned Delivery decrements once on drop and notifies its own tracker. A reply may be available before Drop. |
| `Begin/Inspect/Wake` | `producer.rs:73–86`: create a notification before reading accepted; positive count waits; at zero read uncertainty. A notified wake starts a fresh sample with the same deadline. |
| `Timeout/DropWait` | `producer.rs:83–85`: timeout maps to the same caller-visible unknown error, but does not set sticky uncertainty, revoke admitted work, or assert rollback. Dropping the waiter only drops its wait. |
| `Publish` | `crates/fleet/src/runner.rs:346–358`: wait after either collector receipt; flush error takes precedence over both, while success returns the original collector receipt. `crates/inventory-writer/src/wrapper.rs:146–149` separately fences the summary read behind successful account flush. |

`Quiet` means the target tracker reached zero with no unknown receipt, not that
every write succeeded. Definite rejections can settle without poisoning.
Unrelated account work does not block this tracker. Accounting and uncertainty
refer to a single retained account tracker, not future replacements of its weak
registry identity (`producer.rs:181–193`). The model excludes new admissions
on the tracked account after Begin. The implementation observes a zero sample,
not an admission fence; callers with concurrent future producers must not
infer that those producers have finished. Delayed final collector verdicts and
parent cancellation are not claimed atomically equivalent to barrier return.

The model allows a finite two target/one unrelated accepted-command boundary.
It distinguishes available receipts from Drop/settlement. Logical deadline and
notification choices do not prove timer ordering under contention, physical
durability, Tokio fairness, memory-model refinement, semaphore release, or
liveness if a backend stalls. Bounded native evidence separately uses two
virtual-time waiters and exact extracted production barrier code; it does not
run Delivery, backend, fleet, or PostgreSQL. The `Inspect` projection compares
both directions across all 12 combinations of target count 0–2, latched
uncertainty, and unrelated pending work using the executed TLA transition and
first native future poll plus a compiled Verus-verified projection. Verus
proves the first-poll label independent of unrelated work and rejects treating
sticky uncertainty as a terminal result while target work remains pending.
It does not claim all async traces are equivalent.
No Verus proof of atomics, notification, or the combined state machine.

Run `TLA2TOOLS_JAR=/path/to/tla2tools.jar python3 specs/tla/writer_account_barrier/check.py`
with the verified official TLC 1.8.0 jar, Java, Python 3.11+, Rust 1.100.0, and
the locked Tokio dependencies cached, and `VERUS_BIN` plus
`VERUS_RUSTUP_HOME` for the isolated Rust 1.100.1 verifier setup. This checks exact Rust extraction,
reduced lock provenance, 7,490 bounded positive TLC states, four specific
negative controls, and three explicit nonvacuous witnesses; positive native
scenarios and three corresponding failure controls run under Tokio's paused
clock. Only temporary fixture directories are created.
