# Adaptive concurrency limiter

`Adaptive` models the AIMD concurrency controller, the admission queue, the
server-paced cooldown and the epoch fence in
`crates/engine/src/limiter/`. It has two intended purposes: to check the
invariants of the limiter as shipped, and to exhibit the two races fixed in
`38263023c6`.

## States and transitions

| Element | Model | Production source |
|---|---|---|
| `ReadEpoch(w)` | sample the epoch before attempting admission | `adaptive.rs:65` (`try_acquire` loads the epoch after the CAS; the model puts it on the preceding step) |
| `AdmitCas(w)` | `active < target` (or unlearned), `active < MaxActive` => `active + 1`, record `admit_gen` | `adaptive.rs:57` (`try_acquire` `try_update`) |
| `Park(w)`, `TakeNotify(w)` | notified enable, recheck, then select on the notification | `admission.rs:71` (`acquire_local`) |
| `PaceTick(w)` | pacing cooldown countdown, then admit | `admission.rs:89` (`wait_until`) and `pacing.rs:34` (`due_at`) |
| `HintReject(w)` | an invalid or excessive Retry-After cancels every select and drops flying permits | `pacing.rs:54` (`apply_hint`) and `bucket.rs:133` (`feedback`) |
| `ThrottleFence(w)` | CAS the epoch forward; only the admitting generation may fence | `adaptive.rs:73` (`throttle` `compare_exchange`) |
| `ThrottleStale(w)` | fence CAS failed: the cut is skipped and the hint consumed | `adaptive.rs:81` (early `return` on CAS failure) |
| `ThrottleCutRead(w)` | read `in_flight`, compute the AIMD cut | `adaptive.rs:83` (`in_flight`) and `adaptive.rs:148` (`throttle_target`) |
| `ThrottleCutStore(w)` | store the target, learn, reset successes, wake waiters | `adaptive.rs:84` (target retry loop), `adaptive.rs:101` (`learned`), `adaptive.rs:128` (`notify_waiters`) |
| `FlySuccessCross(w)` / `FlySuccessInc(w)` / `FlySuccessNoop(w)` | one growth per crossing, count below the crossing, no-op while unlearned | `adaptive.rs:105` (`success`) |
| `EndAttempt(w)` | permit drop: `active - 1`, then notify one | `adaptive.rs:138` (`impl Drop for ConcurrencyPermit`) |
| `AttemptThrottleEnd(w)` | throttles budget, then backoff or `Exhausted` | `execution.rs:120` (`throttles >= MAX_THROTTLE_RETRIES`) |
| `AttemptTransientEnd(w)` / `AttemptTimeoutEnd(w)` | attempts budget; timeouts exhaust at two | `execution.rs:135` and `execution.rs:140` (`timeouts >= 2`) |
| `BackoffEnd(w)` | backoff sleep completes, the retry loop continues | `execution.rs:125` (`self.backoff`, throttle path) and `execution.rs:144` (transient path) |

Constants whose names end in `Max` bound the model; `SampleEpoch` and
`CutStoreMode` select the race variants.

## Invariants

The shipped configuration checks the full safety suite:

- `TypeOK`: every variable inside its declared domain.
- `CutMonotone`: a learned AIMD cut never raises the target.
- `StaleTagFenced`: under `SampleEpoch = "BeforeCas"`, a request holding a
  stale tag must fence; vacuous under `"Atomic"`.
- `OneCutPerGeneration`: at most one cut per generation.
- `ActiveBound`, `PeakBounded`: permits never exceed live workers.
- `TargetPositive`, `SuccessesBelowTarget`: the target stays positive and the
  success counter stays below it.
- `CooldownBounded`: the pacing cooldown stays within `MaxHintDelay`.
- `CutsFenced`: every epoch bump is recorded.
- `AdmissionTagAligned`: under `"Atomic"` a flying request's sampled epoch
  equals its admission generation.

## Bounds and assumptions

`Adaptive.tla:103` assumes
`FenceOn => MaxEpoch >= NumWorkers * (MaxThrottleRetries + 1)`. Each worker
can retry a throttle `MaxThrottleRetries` times, and every retry can fence a
generation, so a smaller epoch space truncates reachable behavior rather than
exploring it. With `NumWorkers = 2` and `MaxThrottleRetries = 8` the fence
needs `MaxEpoch >= 18`; the previously shipped `MaxEpoch = 4` was unsound.
`MaxThrottleRetries = 2` with `MaxEpoch = 5` was also rejected by TLC, which
violated `TypeOK` at epoch 6, confirming the bound is tight.

`MaxSuccesses` is declared but unused by the model; the target can only grow
through `FlySuccessCross`, which is bounded by `MaxGrowths`.

`MaxTimeouts = 2` matches the code, which exhausts on the second timeout
(`execution.rs:140`); only the two witness cfgs reduce it to 1, to keep their
counterexamples short.

## TLC configuration matrix

| Configuration | Assumption | TLC result |
|---|---|---|
| Adaptive | reduced shipped config: 1 throttle retry, 2 timeouts, `Atomic` sampling, `Update` cut store | 37,991,205 distinct states, no error, 6 min 50 s |
| Adaptive.BeforeCas_Store | `BeforeCas` sampling and `Store` cut store, as in the pre-fix code | Counterexample to `CutMonotone` |
| Adaptive.BeforeCas_Update | `BeforeCas` sampling with the `Update` fix | Counterexample to `StaleTagFenced` |

The two witness configurations model the code before `38263023c6` and each
violates one race invariant while the other fix is present:
`BeforeCas_Store` interleaves two cuts so a later store overwrites a lower
candidate, raising the target (`CutMonotone`); `BeforeCas_Update` admits a
request carrying a pre-cut epoch whose throttle then fails the fence, losing
the cut it witnessed (`StaleTagFenced`). Their expected diagnostics are
recorded in `witnesses.tsv`.

With `NumWorkers = 2` and `MaxThrottleRetries = 8` the state space does not
finish: a run exceeded 342 million generated and 125 million distinct states
after 16 minutes without reaching the queue's end. The shipped configuration is
therefore reduced, and the fence bound above is enforced as an `ASSUME` so an
unsound reduction fails at parse time instead of silently truncating the epoch
space.

The model does not establish liveness of the real scheduler: `AllRequestsDone`,
`WaitersAdmitted` and `ThrottleChainProgress` are stated as theorems under the
fairness assumption but are not checked by any configuration.

## What a server Retry-After hint does today: clamp and cap, never reject

The limiter never rejects a server Retry-After hint. Every hint is turned into a
bucket-wide cooldown, capped at `MAX_RETRY_AFTER_MS` = 300,000 ms (300 s)
(`crates/engine/src/limiter.rs:17`). The only place a hint is applied is
`PacingState::apply_hint` (`crates/engine/src/limiter/pacing.rs:25`), called from
`Bucket::feedback` (`crates/engine/src/limiter/bucket.rs:136`), which always
returns `Ok(())` for hints (`crates/engine/src/limiter/bucket.rs:154`).

- A `RetryAfter::Delay(d)` hint becomes a cooldown of `min(d, 300 s)`
  (`crates/engine/src/limiter/pacing.rs:27`): a short delay is used as-is, a
  delay over 300 s is cut down to exactly 300 s, and there is no lower bound.
- A `RetryAfter::Excessive` hint becomes a cooldown of exactly 300 s
  (`crates/engine/src/limiter/pacing.rs:28`).
- A `RetryAfter::Invalid` hint does nothing at all: `apply_hint` returns early
  and leaves the existing cooldown untouched
  (`crates/engine/src/limiter/pacing.rs:29`).
- If `now + delay` overflows, the hint is also silently dropped
  (`crates/engine/src/limiter/pacing.rs:31`).
- Otherwise the cooldown deadline is set to the later of the old deadline and
  the new one (`crates/engine/src/limiter/pacing.rs:34`), so a hint can only
  lengthen a cooldown, never shorten it.

What the user sees:

- The next admission waits until the cooldown deadline passes
  (`crates/engine/src/limiter/admission.rs:130`, `crates/engine/src/limiter/bucket.rs:108`).
- The attempt that produced the hint is not woken up or cancelled; it retries
  through the normal backoff loop (`crates/engine/src/limiter/retry.rs:246`).
- The only visible trace is the `server_delays` counter, incremented once per
  accepted hint (`crates/engine/src/limiter/retry.rs:240`).

So an invalid or excessive hint from the server silently turns into a
five-minute bucket cooldown, and a bad hint from one caller stalls every
caller sharing the bucket.
