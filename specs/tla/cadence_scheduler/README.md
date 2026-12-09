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
| Idle | Pass | `StartPass` | `now >= due` | `passes+1`, order = stalest-first, `next_due = now + Interval`, cursor/deferred/progressed reset | scheduler.rs:169-172, 185-194 |
| Idle | Idle (clock) | `SleepUntilDue` | `now < due` | clock advances to `due` (Sleep action) | scheduler.rs:168; serve.rs:62-66 |
| Pass | Pass | `CompleteRun` | cursor in range | cursor+1, progressed, `last[p] = now` | scheduler.rs:138, 140-145; serve.rs:67-70 |
| Pass | Pass | `FailRun` | cursor in range | cursor+1, progressed | scheduler.rs:146 |
| Pass | Pass | `NotOwnerRun` | cursor in range | cursor+1, append profile to deferred | scheduler.rs:147 |
| Pass | Stopped | `InterruptRun` | cursor in range | cursor+1, phase = Stopped | scheduler.rs:148 |
| Pass | Pass | `RequeueDeferred` | cursor exhausted, progressed, deferred non-empty | order = deferred, cursor = 1, progressed = false, deferred cleared | scheduler.rs:71-79, 176 |
| Pass | Idle | `EndPass` | cursor exhausted, and not requeueable | phase = Idle{due = next_due} | scheduler.rs:175-178 |
| any non-Stopped | Stopped | `RequestStop` | phase != Stopped | phase = Stopped | scheduler.rs:153-155; serve.rs:54-56, 63-65 |
| Stopped | Stopped | `Done` | none | stutter (serve returns) | scheduler.rs:165-167; serve.rs:58-61 |
| (clock) | (clock) | `Tick` | `now < MaxNow` | now+1 | serve.rs:12 (`Environment::now`; read at serve.rs:51, 57, 70) |

Stalest-first order (`scheduler.rs:196-200`) is `(last_completed, profile)` with `None < Some`.
Rust profiles are 0-based indices; the model uses 1..9 (see the `ASSUME` in `Scheduler.tla`).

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
  **No error has been found.** 174,634 distinct states, 329,400 generated, depth 30
  (re-run 2026-12-08 with `TLC_WORKERS=2`: 27 s).
- Reachability probes (module operators in `Scheduler.tla`; run one at a time by copying
  `Scheduler.cfg` and setting `INVARIANTS` to a single probe, since TLC stops at the first
  violation). Each is expected to be **violated**, which shows the state is reachable:
  - `ProbeStopped`: violated (7 states). Stopped is reachable.
  - `ProbeRequeued`: violated. A requeued round has fewer than `|Profiles|` entries, while a
    fresh pass always has all of them, so this shows the requeue path is reachable. (The
    earlier version of this probe matched a fresh pass start and proved nothing; it was replaced.)
  - `ProbeDeferredPending`: violated. A pass with `progressed` and a non-empty `deferred` is
    reachable.
  The main invariants are not vacuous: mutation checks (see Review) make each targeted property fail.
- Candidate (`CandidateSpacing.cfg`, `NextDueNotBeforeCompletion`): **violated** at depth 7,
  see finding 1.

## Findings

1. **Pass spacing is measured from pass start, not from completion (design observation, not a
   defect as far as the tests show).** `start_pass` sets `next_due = now + interval_ms` at
   `scheduler.rs:190`, and the Idle due time is copied from it at `scheduler.rs:177`. There is no
   per-profile gate on `last_completed`: every pass runs every profile. So a profile that
   completes at offset `d` into a pass of length `< Interval` is next run `Interval - d` after
   its completion. The shortest counterexample (`tlc_candidate_spacing.log`), with `Interval=2`:
   a pass starts at t=0, all three profiles complete at t=1, and `EndPass` sets `Idle{due=2}`.
   Each completion is then only 1 ms before the next pass, not 2 ms.
   `cadence.rs:153-240` pins the pass-start cadence (starts at 0,100,200; an overrunning pass
   starts the next at once; missed intervals are not replayed). So the code's contract is "a pass
   starts every interval". A stricter "each profile is refreshed at most once per interval" would
   be a different contract, which the code does not implement. If that stricter contract is wanted,
   it is a design change (for example, anchor `next_due` to the latest completion, or gate per
   profile), not a bug fix.

2. **No safety or liveness violation found** in the modelled behaviour: no overlapping passes,
   Stopped absorbing, monotonic pass count, stalest-first ordering, and a pass eventually starts
   from Idle when not stopped. Requeue termination is argued from the code, not model-checked: each
   requeue round needs progress, and a progressed round leaves `|deferred| <= |order| - 1`, so the
   deferred set strictly shrinks.

3. **Deferred work is dropped when a round makes no progress** (`scheduler.rs:72`
   `!self.progressed` returns false, so `EndPass` at `scheduler.rs:175-178` discards `deferred`).
   A profile that is only ever `NotOwner` in a pass waits for the next pass. Verified against the
   Rust; this matches the requeue logic and is noted in case it is unintended.

## Simplifications

- Time is a bounded integer clock (`MaxNow` for `Tick`). Sleeps jump to `due` and can exceed
  `MaxNow`. Passes are bounded by `CONSTRAINT PassBound` (`passes <= MaxPasses`).
- Because of that constraint, `CHECK_DEADLOCK FALSE`. Without the constraint the model has no
  deadlock by inspection: every non-Stopped state has an enabled action (Idle either sleeps or
  starts a pass; Pass either runs, requeues, or ends). With the constraint, an Idle state at
  `passes = MaxPasses` with `now >= due` has no successor except `Tick`, so the check is off.
- Liveness is checked on the constrained graph, so it is bounded. It holds for the states that
  matter (Idle with `passes < MaxPasses`).
- `Environment::last_completed` seeding is simplified to "never completed" (`-1`). Stalest-first
  is still exercised after the first completions in each run.
- The stop flag (`environment.stop_requested()`, `serve.rs:54`) is collapsed into the
  nondeterministic `RequestStop` action; the top-of-loop check is not modelled separately.
- The `UnexpectedOutcome` error paths (`scheduler.rs:132-137`) are not modelled. `serve` only
  calls `record` right after `Run`, so they are unreachable from `serve`.
- Run durations are not modelled separately; clock ticks may occur between any two actions.
- The `Interval` in the model is a plain integer in ms, and `Millis` saturating arithmetic is
  ignored (values stay far below `u64::MAX`).

## Review

Reviewed 2026-12-08 against `crates/engine/src/cadence/{scheduler,serve,mod}.rs` and the cadence
tests in `crates/engine/tests/cadence.rs`.

What was verified:
- Every action's guard and effect against the cited Rust lines (`step`, `record`,
  `request_stop`, `start_pass`, `requeue_deferred`, and the `serve` loop). No Rust transition is
  missing from the spec, and the spec has none the Rust cannot do.
- Pass spacing is measured from pass start (`scheduler.rs:190`, copied to `Idle` at `:177`), and
  deferred work is dropped in a no-progress round (`scheduler.rs:72`). Both findings are confirmed.
- Every invariant, property and the three probes, by running them.

What was changed:
- Citation drift in `serve.rs` (the file is 74 lines): `Tick` `serve.rs:19` to `:12`;
  `SleepUntilDue` `:69-73` to `:62-66`; `CompleteRun` `:74-77` to `:67-70`; `RequestStop`
  `:61-63, :70-72` to `:54-56, :63-65`; `Done` `:64-68` to `:58-61`; `sleep_until` `:22` to `:15`.
  `Scheduler.tla` header and comments updated to match.
- `Scheduler.tla` `ASSUME` comment attributed the `Profiles \subseteq 1..9` restriction to
  `check_profiles` (`scheduler.rs:212`). It is a model-only restriction (`KeyOf` encodes one digit);
  the comment now says so and notes Rust profiles are 0-based.
- `ProbeRequeued` was vacuous: a fresh pass 2 start (`cursor=1`, `progressed=FALSE`,
  `deferred=<<>>`) satisfies it, so its violation did not prove the requeue path reachable. It is
  now `~(phase = "Pass" /\ Len(order) < Cardinality(Profiles))`, which is violated, so requeue is
  reachable. The README's claim that the probes were run "as invariants" had no cfg behind it; the
  procedure is now documented above and the results are recorded here.
- Finding 1 reworded: it is the pass-start cadence the tests pin, not a per-profile freshness bug. The
  candidate counterexample is now the shorter depth-7 trace (the old trace was also valid). The
  README's earlier claim that a profile is "re-run before `last_completed + interval`" implied a
  per-profile gate the code does not have.
- The transition table notes that `StartPass` also resets `cursor`.
- Both `.log` files were regenerated. The main result is unchanged. The candidate log now shows the
  depth-7 trace, and its state counts differ from the old run because TLC stops at the first
  violation and the worker count changed.

Mutation checks (scratch copies, not kept), to confirm the properties are not vacuous:
- M1: `StartPass` uses a fixed order `<<1,2,3>>` instead of stalest-first: `StalestFirstAtStart` violated.
- M3: `StartPass` allowed from `Pass` (`phase # "Stopped"`): `NoOverlap` violated.
- M4: `WF_vars(SleepUntilDue)` removed: `LivenessPassStarts` violated. The fairness is needed.

Final TLC results (`TLC_WORKERS=2`, 2026-12-08):

| Cfg | Result | Distinct states | Generated | Depth |
|---|---|---|---|---|
| `sany Scheduler.tla` | parsed, no errors | n/a | n/a | n/a |
| `Scheduler.cfg` | No error has been found | 174,634 | 329,400 | 30 |
| `CandidateSpacing.cfg` | `NextDueNotBeforeCompletion` violated (expected) | 509 at violation (partial BFS) | 707 | 7 |
