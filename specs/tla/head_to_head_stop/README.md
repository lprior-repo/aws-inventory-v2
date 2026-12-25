# Head-to-head stop boundary

This model covers the stop boundary of `inventory-harness head-to-head`: the
run races a SIGINT/SIGTERM/SIGHUP/SIGQUIT stream against its dataset snapshot,
stack startup, comparison and cleanup phases, then publishes `report.json`.
The `Mode` constant selects a publication regime:

- `Normal`: strict phase order; `Publish` only from `LastPoll`.
- `Early`: publication is allowed directly from `Cleanup` (the historical
  early-publish behavior).
- `IgnoreCleanup`: the ready gate drops the cleanup success conjuncts.

Variables: `phase`, `pending` (a signal arrived and has not been consumed),
`stopped` (an interruption was observed), `snapshotOK`, `started`,
`compared`, `settled`, `cleanupOK`, `dbOK`, `reported`, `ready` and
`late` (a signal arrived at or after the publication boundary).

Runtime mapping (`crates/harness/src/head_to_head.rs`):

| Model | Rust path |
|---|---|
| `Signal`, `pending`, `stopped`, `late` | `StopSignals::register` / `StopSignals::received` (`head_to_head.rs:203-230`) select one of the four Unix signals. |
| `Snapshot` / `SnapshotDone` | `execute_with_snapshot`'s biased `tokio::select!` between `signals.received()` and the dataset snapshot task (`head_to_head.rs:178-189`). |
| `Startup` / `StartupDone` | `start_stack`'s biased select between the signal stream and `Stack::start_owned` (`head_to_head.rs:232-248`). |
| `StartupCleanup` / `StartupCleanupDone` | `start_stack`'s interruption branch tears the started stack down and records the outcome via `finish_result` (`head_to_head.rs:237-244`, `head_to_head.rs:299-309`). |
| `Compare` / `CompareDone` | `until_stop(compare(...), signal)` races the comparison against the signal; `compared' = ok /\ ~pending` consumes a pending signal (`head_to_head.rs:192-197`, `head_to_head.rs:250-259`). |
| `Cleanup` / `CleanupDone` | `finish_stop` runs `stack.finish_async()` under `until_stop`, recording `cleanupOK`/`dbOK` and `settled` (`head_to_head.rs:268-284`). |
| `LastPoll` / `FinalSignalPoll` | `finish_stop`'s single `signal.now_or_never()` poll after cleanup completes (`head_to_head.rs:280`). |
| `Publish` / `Publish(ok)` | the publication boundary in `execute_with_snapshot`: a final `signal.now_or_never()` poll merged via `merge_interrupt`, then `write_outcome` (`head_to_head.rs:199-200`, `head_to_head.rs:286-297`, `head_to_head.rs:490-530`). `write_outcome` inserts `comparison_ready: false` and the error on any failed result. |

Invariants:

- `ReportAfterTeardown`: a published report requires a successful snapshot,
  startup and settled cleanup.
- `ReadyGate`: `comparison_ready` requires a published report, completed
  comparison, no observed stop, and (outside `IgnoreCleanup`) successful
  cleanup at both the database and stack layers.
- `StartedReturnSettled`: a returned run that started the stack must have
  settled cleanup; violated by `Early`, which publishes before settling.
- `NoReadyAfterCutoff`: `~(ready /\ late)`. A signal arriving at or after the
  publication boundary sets `late`; `Publish` gates `ready` on `~late`, so a
  late signal can never yield a ready report. The Rust boundary poll at
  `head_to_head.rs:199` converts such a signal into a non-ready failure
  report through `merge_interrupt` before `write_outcome` commits.

Configurations and witnesses (see `witnesses.tsv`):

| Config | Result |
|---|---|
| `Normal.cfg` | exit 0; all three declared invariants hold exhaustively. |
| `Early.cfg` | exit 12; `Invariant StartedReturnSettled is violated.` |
| `IgnoreCleanup.cfg` | exit 12; `Invariant ReadyGate is violated.` |
| `Reach.cfg` | exit 0; `NoReadyAfterCutoff` holds with the `~late` gate; the row carries a descriptive label, not a matched diagnostic. |

The model is bounded: at most one signal can arrive (the `~pending /\ ~stopped
/\ ~late` guards), every phase outcome is a boolean, and `Mode` is fixed per
config. It does not model tokio scheduling fairness, signal coalescing across
phases, or cleanup-failure combinations beyond the `cleanupOK`/`dbOK`
booleans. Reproducing a violation establishes that the model exposes the mode,
not that the Rust command fails identically end to end.

Run TLC from this directory, for example:

```sh
java -cp "$TLA2TOOLS_JAR" tlc2.TLC -workers 1 -config Reach.cfg HeadToHeadStop.tla
```