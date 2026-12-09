# Cadence scheduler TLA+ model

Model of the cadence scheduler in `crates/engine/src/cadence/scheduler.rs`, with the
serve loop from `crates/engine/src/cadence/serve.rs` that drives it.

## Files

- `Scheduler.tla`: the model. Each Rust step is one action, cited to file:line.
- `Scheduler.cfg`: main check (safety, action properties, bounded liveness).
- `CandidateSpacing.cfg`: checks a candidate spacing property that is expected to fail.
- `tlc_main.log`, `tlc_candidate_spacing.log`: raw TLC output.

Run from this directory: `tlc Scheduler.tla Scheduler.cfg` and `tlc Scheduler.tla -config CandidateSpacing.cfg`.

## States

Phase (`scheduler.rs:82-87`): `Idle{due}`, `Pass(Pass)`, `Stopped`.
A `Pass` carries `order`, `cursor`, `next_due`, `deferred`, `progressed` (`scheduler.rs:57-64`).
The `Scheduler` also holds `interval_ms`, `last_completed`, `passes` (`scheduler.rs:89-95`).
In the model, `interval_ms` is the constant `Interval`.

## Transitions

| From | To | Trigger | Guard | Effect | Source |
|---|---|---|---|---|---|
| Idle | Pass | `StartPass` | `now >= due` | `passes+1`, order = stalest-first, `next_due = now + Interval`, deferred/progressed reset | scheduler.rs:169-172, 185-194 |
| Idle | Idle (clock) | `SleepUntilDue` | `now < due` | clock advances to `due` (Sleep action) | scheduler.rs:168; serve.rs:69-73 |
| Pass | Pass | `CompleteRun` | cursor in range | cursor+1, progressed, `last[p] = now` | scheduler.rs:138, 140-145; serve.rs:74-77 |
| Pass | Pass | `FailRun` | cursor in range | cursor+1, progressed | scheduler.rs:146 |
| Pass | Pass | `NotOwnerRun` | cursor in range | cursor+1, append profile to deferred | scheduler.rs:147 |
| Pass | Stopped | `InterruptRun` | cursor in range | cursor+1, phase = Stopped | scheduler.rs:148 |
| Pass | Pass | `RequeueDeferred` | cursor exhausted, progressed, deferred non-empty | order = deferred, cursor = 1, progressed = false, deferred cleared | scheduler.rs:71-79, 175-176 |
| Pass | Idle | `EndPass` | cursor exhausted, and not requeueable | phase = Idle{due = next_due} | scheduler.rs:175-178 |
| any non-Stopped | Stopped | `RequestStop` | phase != Stopped | phase = Stopped | scheduler.rs:153-155; serve.rs:61-63, 70-72 |
| Stopped | Stopped | `Done` | none | stutter (serve returns) | scheduler.rs:165-167; serve.rs:64-68 |
| (clock) | (clock) | `Tick` | `now < MaxNow` | now+1 | serve.rs:19 (`Environment::now`) |

Stalest-first order (`scheduler.rs:196-200`) is `(last_completed, profile)` with `None < Some`.

## Invariants and properties

Checked by `Scheduler.cfg`:

- `TypeOK`: variables are in their domains.
- `PassOrderDistinct`: a pass's order has no duplicate profiles.
- `CursorInRange`: during a pass, cursor is in `1..Len(order)+1`.
- `DeferredFromProcessed`: every deferred profile was already visited in this round.
- `NoOverlap` (action property): a new pass starts only from Idle.
- `PassesMonotonic` (action property): the pass counter never decreases.
- `StoppedAbsorbing` (action property): once Stopped, the phase stays Stopped.
- `StalestFirstAtStart` (action property): a new pass is ordered by `(last_completed, profile)`.
- `LivenessPassStarts` (bounded liveness, WF on `StartPass` and `SleepUntilDue`): while Idle and below the pass bound, the scheduler eventually leaves Idle (a pass starts, or it is stopped).

## TLC result

- Main (`Scheduler.cfg`, `Profiles={1,2,3}`, `Interval=2`, `MaxNow=3`, `MaxPasses=3`):
  **No error has been found.** 174,634 distinct states, 329,400 generated, depth 30, about 3 s.
- Reachability probes (module operators `ProbeStopped`, `ProbeRequeued`, `ProbeDeferredPending`,
  run as invariants and expected to fail): all three were violated, so Stopped, the requeue path,
  and the deferred-then-progressed path are reachable. The main invariants are not vacuous.
- Candidate (`CandidateSpacing.cfg`, `NextDueNotBeforeCompletion`): **violated**, see findings.

## Findings

1. **Pass spacing is measured from pass start, not from completion (candidate, design-level).**
   `start_pass` sets `next_due = now + interval_ms` at `scheduler.rs:190`, and the Idle
   due time is copied from it at `scheduler.rs:177`. A profile completed late in a long pass
   can therefore be re-run before `last_completed[p] + interval`. The counterexample:
   `Interval=2`. A pass starts at t=2 with `next_due=4`. Profiles 2 and 3 complete at t=3.
   `EndPass` sets `Idle{due=4}`, and the next pass starts at t=4, one tick after their
   completion, not at t=5. The intended contract is not documented in the source, so this may
   be deliberate ("passes every interval"). If the intent is "each profile is refreshed at most
   once per interval", this is a bug. It is a real trace of the Rust logic, not a modelling error.
   The trace is in `tlc_candidate_spacing.log`.

2. **No safety or liveness violation found** in the modelled behaviour: no overlapping passes,
   Stopped absorbing, monotonic pass count, stalest-first ordering, requeue terminates (each
   requeue round strictly shrinks the deferred set, because it needs progress), and a pass
   eventually starts from Idle when not stopped.

3. **Deferred work is dropped when a round makes no progress** (`scheduler.rs:72`
   `!self.progressed` returns false). A profile that is only ever `NotOwner` in a pass waits for
   the next pass. This matches the requeue logic; it is noted in case it is unintended.

## Simplifications

- Time is a bounded integer clock (`MaxNow` for `Tick`). Sleeps jump to `due` and can exceed
  `MaxNow`. Passes are bounded by `CONSTRAINT PassBound` (`passes <= MaxPasses`).
- Because of that constraint, `CHECK_DEADLOCK FALSE`. The unconstrained model has no deadlock:
  every non-Stopped state has an enabled action (Idle either sleeps or starts a pass; Pass
  either runs, requeues, or ends).
- Liveness is checked on the constrained graph, so it is bounded. It holds for the states that
  matter (Idle with `passes < MaxPasses`).
- `Environment::last_completed` seeding is simplified to "never completed" (`-1`). Stalest-first
  is still exercised after the first completions in each run.
- The stop flag (`environment.stop_requested()`, `serve.rs:61`) is collapsed into the
  nondeterministic `RequestStop` action; the top-of-loop check is not modelled separately.
- The `UnexpectedOutcome` error paths (`scheduler.rs:132-137`) are not modelled. `serve` only
  calls `record` right after `Run`, so they are unreachable from `serve`.
- Run durations are not modelled separately; clock ticks may occur between any two actions.
- The `Interval` in the model is a plain integer in ms, and `Millis` saturating arithmetic is
  ignored (values stay far below `u64::MAX`).
