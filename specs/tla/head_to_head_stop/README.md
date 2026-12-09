# Head-to-head signal and report finalization

Backlog #38; source pin `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. This is
a bounded model of one supported Unix harness invocation, starting at dataset
snapshot. It is not a model of the accuracy comparison, subprocess
implementation, or runtime refinement.

| Transition | Rust correspondence |
| --- | --- |
| `Signal` before teardown | `crates/harness/src/head_to_head.rs:202–228` maps a registered signal or the closed signal stream to stop/error. The readiness abstraction collapses signals and coalesces them into one pending bit. |
| `SnapshotDone` | `head_to_head.rs:168–189` starts a blocking dataset snapshot, prefers a ready stop, and in the interrupted normal-signal branch awaits the task before returning; no report writer is reached. The exceptional closed-stream short-circuit at line 181 is excluded here. |
| `StartupDone`, `StartupCleanupDone` | `head_to_head.rs:231–246` awaits the outstanding stack startup on stop. If it returns a stack, awaits owned teardown before returning; neither startup-failure nor startup-interrupt passes through report publication. Incomplete startup internals are outside this model. |
| `CompareDone` | `head_to_head.rs:190–199,249–258` prefers a ready signal and drops the comparison future before cleanup. Compared represents an otherwise report-eligible outcome, not simply any successful JSON value. |
| `CleanupDone`, `FinalSignalPoll` | `head_to_head.rs:267–303` always awaits owned stack shutdown; an unconsumed signal that wins the biased poll does not let cleanup escape. When cleanup wins, the last immediate signal probe can still suppress success. `e2e/stack.rs:29–35,84–88` awaits the blocking shutdown, attempts both emulator and graph stops, and reports a failure if one or both fail. |
| `Publish` | `head_to_head.rs:483–522` reads known database cleanup failures, forces readiness false and suppresses timing on error, then calls `report::write`. `head_to_head/report.rs:228–230` synchronously serializes and writes the file; no subsequent signal poll is made by this function. |

`settled` means the modeled owned cleanup returned, not successful cleanup or
proof that every descendant is gone. `dbOK` covers the visible database
cleanup ledger, not all possible cleanup outcomes. `reported` means the
synchronous write returned success; it does not imply atomic replacement,
fsync, or that a failed write left no bytes. The model separates a signal
sampled no later than the final probe from one arriving after that
probe. The late arrival witness is a boundary of the current protocol, not
a finding that Rust violates an existing guaranteed cancellation contract.
No fairness, time bounds, real signal/subprocess execution, cleanup success or
pre-snapshot configuration path is proved by this model. Rust tests at
`head_to_head/tests.rs:659–732` address signal preference, draining and the
final poll directly; they were not rerun for this model-only tranche.

Official TLC JAR SHA-256
`28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`,
one worker:

| Configuration | Result |
| --- | --- |
| `Normal.cfg` | Pass; 104 distinct states. |
| `Early.cfg` | Expected `StartedReturnSettled` violation at 18 distinct before teardown. |
| `IgnoreCleanup.cfg` | Expected `ReadyGate` violation at 79 distinct. |
| `Reach.cfg` | Expected `NoReadyAfterCutoff` reachability diagnostic at 104 distinct; a stop arriving after the final poll can coexist with a ready report. |
