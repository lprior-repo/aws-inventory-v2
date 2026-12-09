# Control job lifecycle and lease/epoch fencing (TLA+)

Model of the fleet control job state machine in `crates/control`, with service
lease fencing. Files:

- `ControlJobLifecycle.tla`: the model (SafetySpec and LiveSpec).
- `Safety.cfg`: safety run (invariants and action properties, no fairness).
- `Liveness.cfg`: liveness run (LiveSpec with weak fairness, Drain disabled).

Run from this directory:

```
sany ControlJobLifecycle.tla
tlc ControlJobLifecycle.tla Safety.cfg
tlc ControlJobLifecycle.tla Liveness.cfg
```

## Result summary

| Run | Spec | Result | States |
|---|---|---|---|
| `Safety.cfg` | SafetySpec, 12 state invariants, 4 action properties | **No error found** | 197,741 generated, **81,843 distinct**, depth 21 |
| `Liveness.cfg` | LiveSpec (weak fairness), `LiveJobs`, Drain disabled | **No error found** | 87,665 generated, **42,711 distinct**, depth 20 |

Constants used: `Procs = {p1,p2}`, `Keys = {k1,k2}`, `MaxSeq = 3`,
`QueueCap = 1`, `RetainBound = 2`, `MaxAttempt = 2`, `MaxEpoch = 2`.
`RetainBound > QueueCap` is asserted in the spec, matching `options.rs:48`.

Deadlock checking is disabled (`CHECK_DEADLOCK FALSE`). See "Simplifications"
for why. Fingerprint-collision estimates from TLC: Safety 1.5e-10 to 5.1e-10,
Liveness 7.4e-11 to 1.0e-10 (optimistic and actual values).

Liveness is not vacuous: with `AllowDrain = TRUE` TLC reports `LiveJobs`
violated. The counterexample is a drained owner that keeps its lease while a
job sits queued. The Rust code documents this as intended (`lease.rs:46`:
"A drained service retains queued jobs for the next same-contract owner"). It
is a property of the design, not a defect, and `LiveJobs` is therefore checked
with Drain disabled.

Mutation checks (to confirm the properties have teeth; run on scratch copies,
deleted after the review):

- Removing the fence from `Finish` makes `FencedFinish` fail.
- Making `Acquire` skip the recovery of the Running job makes `RunningIsCurrentEpoch`
  and `EpochChangeRecovers` fail. `RunningOwnerSchema` still holds in that mutant
  (the row keeps a non-NULL owner_epoch), so the earlier claim that it fails was wrong.
- Not setting `fin` in `Cancel` (queued case) makes `FinishedIffTerminal` fail.

## States

Per job row (`jobs.state`, `model.rs:133-140`, plus two model-only values):

| Value | Meaning |
|---|---|
| `absent` | no row yet (model only) |
| `queued` | state 0 |
| `running` | state 1; owner and owner_epoch set (`schema.sql:31`) |
| `complete` / `partial` / `cancelled` / `failed` | terminal, state 2/3/4/5; `finished_ms` set (`schema.sql:32`) |
| `gone` | row deleted by prune or eviction (model only) |

Terminal = `{complete, partial, cancelled, failed}` (`model.rs:143-145`).

Service lease: `epoch`, `live` (lease_until in the future), `held`
(owner/lease_until non-NULL), `accepting`.

## Transitions

| From | To | Trigger | Source (file:line) | Guard / effect |
|---|---|---|---|---|
| absent | queued | `Submit` (new key) | `store/jobs.rs:9-49`, `admit` `:51-86`, insert `:34-37` | fence; no existing retained key; accepting (`:58`); pending < queue_capacity (`:67`); retained < retained_jobs (no eviction, `:76`). Inserted at state 0. |
| queued | queued (no-op) | `Submit` (existing key) | `jobs.rs:17-31` | dedup returns existing job, no write. Modelled as a guard (no new row for a retained key), not an action. |
| (terminal) | gone | `Submit` evicts oldest terminal | `jobs.rs:76-84` | only when retained == bound; deletes exactly one terminal row, then inserts. |
| (terminal) | gone | `Prune` | `jobs.rs:257-265` | fenced; deletes terminal rows only, one lowest-sequence row per step. |
| queued | failed | `Claim` retire path | `jobs.rs:105` -> `retire_exhausted` `:136-150` | fence, accepting, no running job; lowest queued with attempt >= max goes to state 5, error `recovery_exhausted`. Claim returns None. |
| queued | running | `Claim` | `jobs.rs:88-132` (update `:109-112`) | fence (`:90`), accepting (`:97`), no running job (`:100-104`), no exhausted queued job (`:105`). Lowest sequence (FIFO). attempt+1, owner=lease, owner_epoch=epoch. |
| running | complete / partial / failed | `Finish(outcome)` | `jobs.rs:154-208` (update `:180-197`) | fence (`:176`); claim.epoch == lease.epoch (`:177`); UPDATE WHERE state=1 AND owner_epoch=claim.epoch AND attempt=claim.attempt, else LeaseLost. |
| running | cancelled | `Finish` with cancellation_requested | `jobs.rs:181` CASE | state becomes 4 regardless of outcome. |
| queued | cancelled | `Cancel` on queued | `jobs.rs:210-247` (update `:228-236`) | fence (`:212`); not terminal and not already requested (`:224`); CASE state=0 -> 4. |
| running | running | `Cancel` on running | `jobs.rs:228-236` | sets cancellation_requested only. State unchanged; resolved by finish or recover. |
| running | cancelled | `Acquire` recover (cancel requested) | `lease.rs:92-119`, `:101-106` | runs in acquire's transaction. |
| running | failed | `Acquire` recover (attempt >= max) | `lease.rs:107-111` | `recovery_exhausted`. |
| running | queued | `Acquire` recover (otherwise) | `lease.rs:113-115` | owner cleared, error `worker_lost`, job re-queued. |
| (any) | epoch+1, live, held, accepting=true | `Acquire` | `lease.rs:9-35`; Busy if live `:17-19`; update `:25-27`; recover `:28` | epoch bump, new owner, accepting=true. |
| live | not live | `Expire` (environment) | `lease_until` vs `clock_timestamp()`: `lease.rs:15`, `:84` | no code path; time passing. |
| held, live | not held, not live, not accepting | `Release` | `lease.rs:58-65` | checks owner+epoch only (no liveness check); does not recover a Running job. |
| accepting | not accepting | `Drain` | `lease.rs:47-56`; dispatch `server.rs:201-206` | fenced. Server then cancels its draining token (`server.rs:147-151`). |

Fence (`lease.rs:67-90`): epoch matches, owner matches, lease live (clock
checked inside the row lock, `FOR UPDATE` at `:76`).

Call sites: `server.rs:168-209` (dispatch) forwards Submit (`:176`), Cancel
(`:189`), Prune (`:198`), and Drain (`:201`) with the server's own lease. Claim,
Finish, and Acquire are called from the worker side, not from `server.rs`.
Acquire is also called from `crates/control/tests/postgres/` (`admission.rs`,
`lifecycle.rs`, `recovery.rs`, `schema.rs`, `socket.rs`).

## Actors and concurrency

- Competing processes `Procs`. Each holds at most one lease (`lease[p]`, an epoch)
  and at most one claim (`cl[p]`). Stale processes are kept in the model:
  their lease stays at an old epoch and their claim stays in `cl`.
- The service row lock (`FOR UPDATE` in `fence` and `acquire`) serializes all
  fenced operations. The model's atomic actions reflect this.
- Expiry is an environment action. Release and Drain are process actions.

## Invariants checked (Safety.cfg)

State invariants:

- `TypeOK`: type correctness.
- `AtMostOneRunning`: `schema.sql:37` unique index `one_running`.
- `RunningOwnerSchema`: `(state=1) <=> owner_epoch not NULL` (`schema.sql:31`).
- `RunningIsCurrentEpoch`: a running job carries the current epoch, because
  acquire recovers all running jobs in the same transaction (`lease.rs:28`).
- `LeaseSchema`: `live => held` (`schema.sql:9`).
- `FinishedIffTerminal`: for every retained row, `state >= 2` iff `finished_ms` is set (`schema.sql:32`). The model keeps `fin` (finished_ms non-NULL) as its own variable, set by Finish, ClaimRetire, Cancel-on-queued and Acquire recovery (`lease.rs:116`), so the check is not a tautology. (The earlier `TerminalExclusive` was always true, because `st` is a single function value.)
- `AttemptBounded`: `attempt <= max_attempts`, which is `<= 10` (`schema.sql:18`, `options.rs:49`).
- `RetainedBounded`: rows never exceed `retained_jobs` (`jobs.rs:76`).
- `PendingBounded`: pending never exceeds `queue_capacity` (`jobs.rs:67`).
- `RunningHasClaimant`: every running row is matched by a process claim with the same attempt and epoch (`jobs.rs:127-131`).
- `KeyUniqueRetained`: no two retained rows share an idempotency key (`schema.sql:30`).
- `EvictionAlwaysPossible`: when retained == bound, a terminal row exists (follows from `options.rs:48` and `PendingBounded`), so `QueueFull` at `jobs.rs:81` cannot occur spuriously. It is implied by the other invariants; it is kept as a direct check of that path.

Action properties:

- `TerminalAbsorbing`: a terminal row only moves to `gone` (deletion); absent rows only become queued; gone is irreversible. (`model.rs:143`)
- `FencedFinish`: a running job becomes terminal in the same epoch only when the lease is live and a process holds a matching claim with that epoch. A stale owner cannot finish. (`lease.rs:67-90`, `jobs.rs:176-181`)
- `EpochChangeRecovers`: any epoch change leaves no running job (`lease.rs:28`).
- `AttemptMonotonic`: attempt never decreases for a row that exists.

Liveness (Liveness.cfg, weak fairness on Acquire, ClaimRetire, ClaimNext and Finish per process):

- `LiveJobs`: every queued or running job eventually leaves those states. Drain is disabled here. The design stall with Drain is described above.

## Schema CHECK coverage (`store/schema.sql`)

| schema.sql | Constraint | Where checked |
|---|---|---|
| :6 | `epoch >= 0` | `TypeOK` (epoch in 0..MaxEpoch) |
| :8 | `accepting` default false | `Init` |
| :9 | `(owner IS NULL) = (lease_until IS NULL)` | `held` is one flag for both columns, so the iff holds by construction; `LeaseSchema` checks `live => held` |
| :17 | `state BETWEEN 0 AND 5` | `TypeOK` (`st` in `States`) |
| :18 | `attempt BETWEEN 0 AND 10` | `AttemptBounded`, `TypeOK`, `MaxAttempt` in 1..10 (ASSUME) |
| :31 | `(state = 1) = (owner IS NOT NULL AND owner_epoch IS NOT NULL)` | `RunningOwnerSchema` (`jep >= 1` stands for owner_epoch; owner == epoch) |
| :32 | `(state >= 2) = (finished_ms IS NOT NULL)` | `FinishedIffTerminal` (`fin`) |
| :30 | `UNIQUE(service, idempotency_key)` | `KeyUniqueRetained` |
| :37 | unique index `one_running` | `AtMostOneRunning` |
| :3, :4, :14, :15, :16, :25 | name, contract, id, key, label, error_code lengths | not modelled (identifiers and strings are abstracted) |
| :12, :13, :29, :46 | sequence identity, FK to services, `UNIQUE(service,id)`, FK events to jobs (cascade) | not modelled (rows are identified by sequence; events are omitted) |
| :27, :28, :33-34 | report hash length, report_bytes range, report/report_hash/report_bytes consistency | not modelled (reports are omitted) |
| :44, :45 | events `kind` length, `attempt BETWEEN 0 AND 10` | not modelled (events are omitted) |

## Findings

No property violation was found in the modelled behaviour. Observations from
reading the code, for reviewers. None is a confirmed bug.

1. **Drain is not durable across a lease handover.** `acquire` sets
   `accepting = true` unconditionally (`lease.rs:25`). If an operator drains a
   service and the holder then releases or expires, the next owner accepts
   again. This may be intended (drain is per process, `server.rs:147-151`), but
   it is worth confirming.
2. **`release` leaves a Running job Running.** `release` (`lease.rs:58-65`)
   does not recover the job. Until the next `acquire`, `status` shows
   `running = 1`, `accepting = false`, and no live owner, and the stale owner
   cannot finish the job (fence). This is safe but visible to operators.
3. **Queued jobs depend on takeover after a drain.** Under the design, a
   drained owner whose lease stays live (renewed, or never expired) blocks
   claims, because Claim requires `accepting` (`jobs.rs:97`). Queued jobs then
   wait indefinitely. The liveness counterexample with Drain enabled shows
   exactly this: a drained holder with a live lease, one queued job, and
   `accepting = FALSE`. Operations should release or let the lease expire after
   a drain.
4. **Retention lowered across restart is not in the model.** `admit` returns
   `QueueFull` while `retained > retained_jobs` and only prune removes rows
   (`jobs.rs:76-84`, the comment at `:77-78`). The model keeps the bound
   constant, so this path is not explored.

## Simplifications and abstractions

- **Time.** `lease_until` is reduced to the boolean `live`. Expiry is an
  environment action. `renew` is omitted: it can only succeed on a live lease
  and then changes nothing in the abstract state.
- **Owner identity.** Each acquire mints a fresh owner UUID together with a
  fresh epoch, so owner equality is modelled as epoch equality.
- **Bounded epochs.** `MaxEpoch` bounds takeovers. `Expire` and `Release` are
  disabled at the last epoch, so a live final lease is never stuck. Liveness
  depends on this bound.
- **Bounded sequences.** `MaxSeq` bounds total submissions. Sequence gaps
  (from deletions) are modelled.
- **Deadlock checking off.** With `CHECK_DEADLOCK TRUE`, TLC reports
  `Deadlock reached` (checked in a scratch cfg): a state with `epoch = MaxEpoch`,
  a live and held lease, `accepting = FALSE` (drained), and no rows. No action is
  enabled there: Expire, Release and Acquire are disabled at MaxEpoch, Submit and
  Claim need `accepting`, and Drain is a no-op. This state exists because of the
  MaxEpoch bound (a real lease would expire), so it is not a defect. The real
  server is idle in such states (accept loop waiting).
- **Prune** deletes one lowest-sequence terminal row per step. The SQL deletes
  a sequence-ordered prefix up to LIMIT, which is the same as repeated
  single-row deletes. The `through` bound is not modelled.
- **Eviction** is one row per submit, modelled as in `jobs.rs:76-84`.
- **Dedup.** The model keeps the dedup guard (no second row for a retained
  key). The label-mismatch error (`jobs.rs:24-28`) is omitted because labels
  are not modelled.
- **Worker outcome.** The worker's chosen outcome is nondeterministic. The
  cancellation flag is read (`jobs.rs:249-253`) but not modelled as a separate
  step: `finish` forces `cancelled` whenever the flag is set (`jobs.rs:181`).
- **Finished time.** `finished_ms` is kept only as the boolean `fin` (set on
  terminal transitions, cleared on recovery to queued). Its value is not modelled.
- **Omitted:** reports and their hashes, report size limits, events (log),
  timestamps, error codes beyond the state, read-only operations (`status`,
  `job`, `list`, `events`, report streaming), protocol and auth, and the
  at-least-once side effects of recovery.
- **Fairness.** WF on Acquire, ClaimRetire, ClaimNext and Finish for each
  process. Expire, Release, Drain, Cancel, Submit and Prune are not forced.
- **Constants.** Small values only: 2 processes, 2 keys, 3 sequence numbers,
  queue capacity 1, retention 2, max attempts 2, 2 epochs. Other
  configurations (for example queue capacity 2 with retention 3) were not run.

## Review

Reviewed 2026-12-08 by an independent reviewer. The README claims were checked
against the code, not taken as given.

**What was verified**

- Every action (Acquire, Expire, Release, Drain, SubmitNoEvict, SubmitEvict,
  ClaimGuard, ClaimRetire, ClaimNext, Finish, Cancel, Prune) against the cited
  Rust function and SQL: citations, guards, and effects. No drift in
  `jobs.rs`, `lease.rs`, `server.rs`, `schema.sql`, or `options.rs`. The `Lease`
  struct is at `store.rs:24-28`; `lease.rs:30-34` is where it is constructed.
- The observations: `lease.rs:25` sets `accepting = true` on acquire (true).
  `lease.rs:58-65` release updates only the services row and does not recover
  a Running job (true). `jobs.rs:76-84` admit evicts at most one terminal row;
  when it returns QueueFull the DELETE is rolled back with the transaction, so
  Finding 4 stands.
- Every CHECK in `schema.sql` (table above).
- The Liveness counterexample with Drain enabled: a drained holder keeps a live
  lease, one job is queued, `accepting = FALSE`. Matches Finding 3.

**What was changed**

- `ControlJobLifecycle.tla`:
  - `TerminalExclusive` was a tautology (`st` is one value per row) and was cited
    to `schema.sql:32`, which is a constraint on `finished_ms`. It is replaced by
    `FinishedIffTerminal`, backed by a new variable `fin` (finished_ms non-NULL),
    set by Finish, ClaimRetire, Cancel-on-queued and Acquire recovery.
  - Drain keeps its `accepting` guard. The SQL has no guard, but without it a
    Drain on a draining service is a self-loop that masks the deadlock states.
    The comment now says so.
  - Comments that named a non-existent "Recover" action now refer to Acquire.
  - Cited `Lease` location corrected (`store.rs:24-28`).
- `Safety.cfg`: `TerminalExclusive` replaced by `FinishedIffTerminal`.
- `README.md`: the mutation claim, fingerprint estimates, deadlock rationale,
  Finding 3 wording, Acquire caller list, and the new CHECK table were corrected.

**Claims retracted or corrected**

- Mutation "skip Acquire recovery makes RunningOwnerSchema fail": retracted.
  The correct failures are RunningIsCurrentEpoch and EpochChangeRecovers.
- "Deadlock checking off, idle states exist": confirmed. With CHECK_DEADLOCK TRUE
  TLC reports a deadlock: drained, live lease at MaxEpoch, no rows.

**Final TLC results (after fixes)**

- `sany ControlJobLifecycle.tla`: parses and lints with no errors.
- `Safety.cfg`: `Model checking completed. No error has been found.`
  197,741 generated, 81,843 distinct, depth 21 (unchanged). Fingerprint 5.1E-10
  optimistic, 1.5E-10 actual.
- `Liveness.cfg`: `Model checking completed. No error has been found.`
  87,665 generated, 42,711 distinct, depth 20 (unchanged). Fingerprint 1.0E-10
  optimistic, 7.4E-11 actual.

**Probes (scratch copies, deleted)**

- AllowDrain = TRUE with LiveSpec: `LiveJobs` violated (as claimed).
- Finish without the fence: `FencedFinish` violated (as claimed).
- Acquire without recovery: `RunningIsCurrentEpoch` violated;
  `RunningOwnerSchema` holds on its own (retracted claim above).
- Cancel on queued not setting `fin`: `FinishedIffTerminal` violated, so that
  invariant is not vacuous.
- CHECK_DEADLOCK TRUE on the real model: `Deadlock reached` (as claimed).

**Confidence: high for the action-level correspondence and the TLC numbers,
medium for the liveness scope.** Every cited line was opened and the TLC runs
were reproduced. The model is still small (2 procs, 2 keys, 3 sequences, 2
epochs, queue 1, retention 2, attempts 2). The liveness result covers that
configuration only, and it assumes the MaxEpoch bound.
