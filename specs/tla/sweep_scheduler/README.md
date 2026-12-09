# Sweep scheduler refill loop: TLA+ model

**Finding 1.10 follow-up.** The scheduler now checks the first recorded error again when a pending claim returns. It does not start pages from that batch; pre-existing in-flight pages still drain. The production claim path has already recorded ownership, so dropped admission permits and the caller's existing settlement release are distinct. The model abstracts eventual release; it does not verify store release timing or failure. Historical behavior and counterexample descriptions below refer to the disabled guard.

TLC: guarded configuration passed 3,097 distinct states; the historical unguarded configuration still violates `NoAdmitAfterError` (277 distinct before stop). A focused Rust run of the actual scheduler and ready tests found the extra completion on the baseline and passed all four tests after the change.

Model of the refill loop in `crates/sweep/src/execution/scheduler.rs`: the
`queue_empty` flag, the sticky `first_error`, the `in_flight` FuturesUnordered,
and the interaction with a page that holds the writer mutex.

Files:
- `SweepScheduler.tla`: the model.
- `SweepScheduler.cfg`: main check (invariants, temporal properties, deadlock).
- `SweepScheduler_admit_after_error.cfg`: checks `NoAdmitAfterError`. This fails
  on purpose, to show the potential bug below.

Constants: `C = 2` (concurrency), `Q0 = 3` (leases in the store), `MaxEnq = 2`
(maximum new work items any page may enqueue). `MaxPages = Q0 + MaxEnq = 5`.

## Source read

- `crates/sweep/src/execution/scheduler.rs` (149 lines, all read)
- `crates/sweep/src/execution/scheduler/ready.rs` (test-only, read for intent)
- `crates/sweep/src/execution/scheduler/writer_handoff.rs` (test-only, read for intent)
- Production caller and claim/page closures: `crates/sweep/src/execution/draining.rs`
  (run call 105-146, `may_claim` 163-176, `claim` 178-224, over-reserve guard 210-215)
- `crates/sweep/src/execution/draining/admission.rs:7-21` (store `claim_batch` call)
- `crates/sweep/src/execution/draining/parallel/activity.rs:28-53` (cross-worker re-entry)

## State

| Variable | Meaning | Source |
|---|---|---|
| `phase[p]` | page slot state: `none`, `run`, `hold` (holds writer), `fin_ok`, `fin_err` (finished, not yet observed), `done` (observed) | draining.rs:109-144 |
| `n`, `enq` | leases admitted; new items enqueued by commits. Store queue `Q = Q0 + enq - n` | store contract (assumption) |
| `writer` | writer mutex owner, 0 = free | writer_handoff.rs:26, 36 (test intent) |
| `pc` | `top`, `claiming`, `after_try`, `await`, `drain`, `done` | scheduler.rs:56, 67, 121, 125, 35, 123 |
| `before`, `want` | `in_flight.len()` and requested size when a claim was issued | scheduler.rs:61-62 |
| `qEmpty` | `queue_empty` | scheduler.rs:10 |
| `errSet` | `first_error.is_some()` | scheduler.rs:11 |
| `budgetOK` | `may_claim()` component, monotone | draining.rs:163-176 (sticky at :169) |
| `admitAfterErr` | ghost: a lease was pushed to in_flight while `errSet` | scheduler.rs:85-89 |

`Inflight` = admitted pages with `phase # done`. Pages only make progress while
`pc in {claiming, await, drain}`, which mirrors FuturesUnordered being polled
only inside the scheduler's awaits.

## Transitions

| Action | From -> To (pc) | Trigger / guard | Effect | file:line |
|---|---|---|---|---|
| TryClaim | top -> claiming | `!errSet`, `!qEmpty`, `in_flight < C`, `budgetOK` | `before`, `want = C - in_flight` | scheduler.rs:56-62, 67 |
| TopStop | top -> after_try | loop guard false | leave try_claim | scheduler.rs:56-60 |
| AfterTryDone | after_try -> done | `in_flight` empty | loop breaks | scheduler.rs:121-123 |
| AfterTryAwait | after_try -> await | `in_flight` non-empty | await one completion | scheduler.rs:125 |
| ClaimOk | claiming -> top | writer free; store returns `min(want, Q)` | pushes all leases; `qEmpty = (k=0 && in_flight==before)` | scheduler.rs:85-90 (qEmpty :86, pushes :87-89) |
| ClaimErr | claiming -> top | writer free | `errSet = TRUE` | scheduler.rs:79-84 |
| SelectComplete(p) | claiming -> claiming | p finished | record_page | scheduler.rs:73-76, 16-23 |
| AwaitComplete(p) | await -> drain | p finished | record_page | scheduler.rs:125-127 |
| DrainComplete(p) | drain -> drain | p finished | record_page | scheduler.rs:35-41 |
| DrainEnd | drain -> top | no finished page left unobserved | back to loop head | scheduler.rs:128, 109-110 |
| record_page (inside the 3 Complete actions) | | | `qEmpty := FALSE`; `errSet := errSet or fin_err` | scheduler.rs:17, 18-22 |
| PageFail(p) | run -> fin_err | polled | page fails before writer | draining.rs:109-144 |
| PageAcquire(p) | run -> hold | polled, writer free | writer := p | draining.rs:124-125; writer_handoff.rs:36 (test) |
| PageCommitOk(p) | hold -> fin_ok | polled, writer == p | writer released; enq += 0 or 1 | draining.rs:125-133 |
| PageCommitErr(p) | hold -> fin_err | polled, writer == p | writer released | draining.rs:125 |
| Exhaust | budgetOK: TRUE -> FALSE | any time, once | `may_claim()` false from here on | draining.rs:163-176 |
| Stutter | done -> done | | terminal stutter (avoids false deadlock) | |

## Invariants and properties

Main config (`SweepScheduler.cfg`):

| Name | Kind | Statement | Expected |
|---|---|---|---|
| TypeOK | invariant | type correctness | holds |
| InflightBound | invariant | `in_flight <= concurrency` | holds |
| AllAdmittedDoneAtExit | invariant | `pc=done` implies every admitted page observed `done` | holds |
| NoEarlyExit | invariant | `pc=done` implies `errSet` or `!budgetOK` or `Q = 0`. The loop never returns while work exists and there was no error | holds |
| NoStaleEmptyFlag | invariant | `qEmpty /\ in_flight=0` implies `Q = 0`. Answers "can queue_empty stay set while a completion added work?" | holds |
| ErrorSticky | action property | `errSet` never goes back to FALSE | holds |
| NoIssueAfterError | action property | no claim is issued while `errSet` | holds |
| Termination | liveness | `<>(pc = done)` under WF(Next) | holds |
| ClaimNotStuck | liveness | a pending claim eventually resolves; it is never stuck behind the writer | holds |
| deadlock check | | no reachable non-terminal state without an enabled action | holds |

Separate config (`SweepScheduler_admit_after_error.cfg`):

| Name | Statement | Expected |
|---|---|---|
| NoAdmitAfterError | no lease is admitted (pushed to in_flight) after the first error | **violated** (see Findings, bug 1) |

## TLC results

Run with `TLC_WORKERS=2`; `sany` parses cleanly.

- `tlc SweepScheduler.tla SweepScheduler.cfg`:
  "Model checking completed. No error has been found." 7227 states generated,
  3207 distinct, depth 40. Temporal properties checked on the full graph.
- `tlc SweepScheduler.tla SweepScheduler_admit_after_error.cfg`:
  "Error: Invariant NoAdmitAfterError is violated." Counterexample of 13 states.

Non-vacuity (scratch copies, deleted afterwards; each mutant changes one line):

| Mutant | Guard / effect removed | Result |
|---|---|---|
| m1 | TryClaim error guard (scheduler.rs:56) | `NoIssueAfterError` violated |
| m2 | completion clears `queue_empty` (scheduler.rs:17) | `NoStaleEmptyFlag` violated |
| m3 | claim returns one lease more than requested (`min(want+1, Q)`) | `InflightBound` violated |
| m5 | concurrency guard (scheduler.rs:58) | **not detected**, see Findings 4 |

## Counterexample: NoAdmitAfterError (C=2, Q0=3)

```
1  Init
2  TryClaim          want=2, before=0
3  ClaimOk           leases 1,2 pushed (run)
4  TopStop           in_flight=2=C
5  AfterTryAwait
6  PageAcquire(1)    writer=1
7  PageCommitOk(1)   writer=0, enq=0
8  AwaitComplete(1)  -> drain
9  DrainEnd
10 TryClaim          want=1, before=1, errSet=FALSE
11 PageFail(2)       phase[2]=fin_err (not yet observed)
12 SelectComplete(2) errSet=TRUE, qEmpty=FALSE  (claim still pending)
13 ClaimOk           k=1: lease 3 pushed while errSet=TRUE -> admitAfterErr=TRUE
```

The claim was issued before the error and resolved after it. `ClaimOk` then
pushes its lease with no `errSet` check (scheduler.rs:85-89). The sequence
needs only one store item left and a page failing while the claim is pending.

## Findings

Potential bugs (keep as potential; no production run was done):

1. **Leases from a claim that resolves after an error are still admitted and processed** (scheduler.rs:85-89). The guard at scheduler.rs:56 is checked only before the claim is issued. The `Ok` arm pushes every lease without rechecking `first_error`. The error-stops-refill rule then holds only for claims issued after the error. Up to `concurrency - before` extra pages can start after the first error. Those pages commit writes, and their summaries are discarded because `run` returns `Err` (scheduler.rs:132-135, and `drain_work` uses `?`). Severity: low to moderate. Possible fix: when `first_error` is set in the `Ok` arm, release the leases without processing them, the same way the over-reserve path does at draining.rs:210-215 (`settle_owned`). Confirm whether re-processing is intended. The ready.rs test `ready_error_stops_refill_and_all_admitted_pages_drain` does not exercise an error arriving during a pending claim.

2. **Summary undercounts writes after the first error** (scheduler.rs:18-22). `record_page` adds a page's writes only while `first_error` is none. The run then returns `Err`, so the summary is dropped. Only matters if an `Err` is ever swallowed or the counts are reported on error. Minor.

3. **Cross-worker staleness is not modelled.** With `account_execution_workers > 1` (parallel.rs), each worker has its own `queue_empty`. A sibling's commit can enqueue work that this worker's flag does not see. The per-worker scheduler can return while the store has work. This is compensated by the Activity layer, which re-enters idle workers on `page_committed` (activity.rs:28-53). The model covers only one worker, so that compensation is assumed, not checked.

4. **The concurrency guard (scheduler.rs:58) is not load-bearing for the bound.** `want` saturates to 0 at full concurrency (scheduler.rs:62), so a claim with limit 0 yields no leases. In the model, removing the guard (m5) is not detected. In production the claim with limit 0 is still issued (draining.rs:108); I did not check what `reserve(…, 0)` or the store does with it. The bound actually depends on the claim contract (`leases <= limit`), which production enforces at draining.rs:210-215 and the scheduler does not (m3 shows the violation if it is broken).

Not bugs, checked:
- `queue_empty` cannot stay set across a completion that added work for a single worker. `NoStaleEmptyFlag` and `NoEarlyExit` hold. The model's stale window (a commit has enqueued but its page is not yet observed) is closed because the loop cannot exit while a finished page is unobserved (`DrainEnd` requires none).
- `may_claim()` going false with work left in the queue returns `Ok` with `work_remaining` set. This is the intended budget path (draining.rs:163-176; persisted via `apply_persisted_summary`).
- The mid-claim completion path (`queue_empty = leases.is_empty() && in_flight.len() == before`, scheduler.rs:86) correctly clears the flag when a completion happened during the claim.

## Simplifications and assumptions

- One worker only (see Findings 3). `draining.rs` runs parallel workers each with its own `scheduler::run`.
- The store queue is abstract: `Q = Q0 + enq - n`. A claim takes `min(want, Q)` at resolution time. Assumed store contract: `claim_batch` returns `min(limit, available)` and never fewer when work is visible. `inventory_engine` was not read. If the store can return 0 while work exists, `queue_empty` would be set with work present and the loop would exit. That would be a bug, and the model cannot see it.
- The writer mutex is modelled as one shared lock taken by a page for its commit and by a claim before it resolves. The writer mutex appears only in `writer_handoff.rs` (test); the sweep crate has no production writer mutex that I found. The commit path (`page::commit_stage`) was not read in depth, so the deadlock results rest on the test's intent.
- A page's internal steps are collapsed into stage-fail, acquire, commit-ok/err. Page-level continuation (`MAX_PAGES_PER_CLAIM`, draining.rs settle loop) is not modelled. Each lease is one page.
- `MAX_CLAIM = 256` clamp (scheduler.rs:62) is inert at `C = 2`, so it is omitted.
- Summary counters (`resource_writes`, `add_writes`) are not tracked; only error/no-error is.
- Claim resolution is one atomic step, so writer contention is only at resolve and at acquire.
- `may_claim()` is a single monotone flag. The production `may_claim` also reads the clock and the executor cancellation; both are monotone, so this is a faithful abstraction.
