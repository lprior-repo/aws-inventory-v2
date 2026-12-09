# Proxy owner (harness HTTP proxy) — TLA+ model

Model of the owner task in `crates/harness/src/proxy/owner.rs`, with its command channel
(`lifecycle.rs`), permit semaphore and JoinSet, session outcomes (`session.rs`) and the
response-status classification (`message.rs`). Checked with TLC 2026.12.06.

Files:

| File | Purpose |
|---|---|
| `ProxyOwner.tla` | The specification (one module, source refs above each action) |
| `ProxyOwner.cfg` | Main config: no fault injection, all safety and liveness checks |
| `ProxyOwner_stuck.cfg` | Sessions may ignore cancellation, exercising the drain-timeout abort path |
| `ProxyOwner_bindfail.cfg` | Rebind may fail; owner remains available to control commands |
| `ProxyOwner_acceptfail.cfg` | Accept may error; expected violation of `NoOwnerError` |

Run from this directory: `tlc ProxyOwner.tla`, `tlc ProxyOwner.tla ProxyOwner_stuck.cfg`, etc.

## TLC results

| Config | Result | Distinct states | Generated | Notes |
|---|---|---|---|---|
| `ProxyOwner.cfg` | **PASS** — no error | 204,978 | 628,150 | depth 24; all invariants, action properties and `DrainCompletes` |
| `ProxyOwner_stuck.cfg` | **PASS** — no error | 1,117,707 | 3,279,646 | depth 24; includes the abort path; `DrainCompletes` still holds |
| `ProxyOwner_bindfail.cfg` | **PASS** `NoOwnerError` | 221,340 | 685,066 | Timed fault disarms timer; see Finding 1 |
| same, without `NoOwnerError` | **PASS** — no error | 212,010 | 648,878 | depth 24; the bind fault breaks only the owner-error property |
| `ProxyOwner_acceptfail.cfg` | **FAIL** `NoOwnerError` (expected for this fault) | 24 at violation | 24 | 3-state counterexample, see Finding 2 |

The counts "at violation" depend on worker scheduling (TLC stops at the first violation it
finds), so they vary slightly between runs. The trace in Finding 1 is from the run recorded here.

The distinct/generated counts changed from the previous revision (131,781 / 383,908) because the
model now splits reply delivery from session completion (see Finding 5). The safety verdicts did
not change.

Parameters (main config): `Permits = 2` (MAX_CONNECTIONS), `Clients = 3`, `CmdCap = 2`,
`MaxClock = 2`, `RefuseDur = 1`, `ApiBudget = 1`, session faults and panics enabled.

Reachability: the previous revision's probe invariants were not re-run in the review. The probe
added in the review (`ProbeReplyThenCancel`, "a Replied session coexists with cancel") was
violated after 7 steps, so that state is reachable. The other behaviours listed in the previous
revision (Until-refusal, cancelled outcome, panicked outcome, session `RefusedConnection` request,
command queue full, permits exhausted with a backlog, timer-due resume, refused-after-accept,
join during drain, `Done` with cancelled sessions, backlog reset on refusal, the abort path under
`StuckAllowed`) are not re-verified against the revised spec.

SANY parses the spec cleanly. TLC prints a harmless warning that `MessageTableOK` is a
constant-level formula.

## States

Listener (`intake`, `ListenerState` at owner.rs:27-30, `ResumePolicy` at owner.rs:23-26):

- `Acc`: `Accepting(listener)`. The kernel backlog can hold connections.
- `RefMan`: `Refusing(Manual)`. No listener, so clients are refused.
- `RefUntil(deadline)`: `Refusing(Until(Instant))`. No listener, and a timer resumes it.

Owner phase (`phase`): `Driving` (drive loop, owner.rs:74), `Draining` (stop(), owner.rs:63),
`Done` (stop() returned, owner.rs:58-61).

Session (`sess`): `Unused`, `Running` (holds a permit), `AwaitReply` (holds a permit, RefuseFor
queued, reply not yet sent), `Replied` (holds a permit; the owner has sent the reply at
owner.rs:127, but the task has not finished yet, so cancel still wins its next biased select),
`Finished` (task completed, permit released, still in JoinSet), `Joined` (recorded in
DrainReport). Outcome (`outc`): `Completed`, `Failed`, `Cancelled`, `Panicked`, `Aborted`.

Message status (pure table, `StatusOf` / `FramingOf`): `Informational` (1xx except 101),
`Error` (101, message.rs:77), `Bodyless` (204/304, message.rs:79), `Body` (everything else),
with framing `NotFinal`, `Error`, `Empty` (HEAD or bodyless), `Body`.

## Transitions

| From -> To | Trigger | Source |
|---|---|---|
| (client) -> backlog | connect while `Acc` (listener is Accepting) | owner.rs:49 (Accepting listener), owner.rs:160 (accept) |
| (client) -> refused | connect while not `Acc` | owner.rs:131-133 (listener dropped) |
| `Driving` -> `Draining` | cancel observed (shutdown) | lifecycle.rs:90-91; owner.rs:92, 77; owner.rs:63-66 |
| `Acc`/`RefUntil` -> `RefMan` (+ backlog reset) | stop(): intake replaced | owner.rs:63-64, 131-133 |
| `Acc`/`RefMan`/`RefUntil` -> `RefMan` | `Control::Refuse` (API `Proxy::refuse`) | owner.rs:113-116; lifecycle.rs:82-83 |
| `Acc`/`RefMan`/`RefUntil` -> `RefUntil(now+d)` | `Control::RefuseFor` from a session | owner.rs:117-123; session.rs:143-146 |
| `RefMan`/`RefUntil` -> `Acc` | `Control::Resume` (API) → rebind; no-op if `Acc` | owner.rs:124, 134-140; lifecycle.rs:86-87 |
| `RefUntil` -> `Acc` | deadline reached, timer fires (`Event::Resume`), rebind OK | owner.rs:95, 82-84, 134-140 |
| `RefUntil` -> `RefMan` | deadline reached, rebind fails; owner records the failure and waits for control | owner.rs:`Event::Resume` and `pause_after_resume_failure` |
| `Acc` -> `Draining`, fatal | accept() returns an error (`result?`) | owner.rs:80, 160 |
| `Acc` -> `Draining`, fatal | `spawn` fails (`state.accepted()?`, poisoned lock only) | owner.rs:80, 102 (not modelled) |
| (none) -> `Running` | admit (permit, guard `tasks.len() < MAX_CONNECTIONS`) + accept + spawn | owner.rs:96-97, 151-162, 100-110 |
| `Running` -> `AwaitReply` | fault `RefusedConnection`, sends RefuseFor | session.rs:143-146 |
| `AwaitReply` -> `Replied` | owner processes RefuseFor (`RefuseFor` → `Refusing(Until)`), sends Ok reply | owner.rs:117-127 (reply at :127); session.rs:145 |
| `Replied` -> `Finished`(Completed) | task polled without cancel: Handled -> Close -> Ok | session.rs:118-119, 61, 65 |
| `Running` -> `Finished`(Completed/Failed) | serve() finishes on its own | session.rs:61, 67, 65 |
| `Running` -> `Finished`(Panicked) | task panics (finished() skipped) | owner.rs:181 |
| `Running`/`AwaitReply`/`Replied` -> `Finished`(Cancelled) | cancel token observed by the biased select (also after a reply was sent) | session.rs:55-59, 65-66 |
| `Running`/`AwaitReply`/`Replied` -> `Finished`(Aborted) | DRAIN_TIMEOUT, then abort_all (futures dropped, no finished()) | owner.rs:66-72 (abort_all at :70); proxy.rs:58 |
| `Finished` -> `Joined` | join_next / drain loop records the outcome | owner.rs:93, 78, 141-148, 171-185 |
| `Draining` -> `Done` | JoinSet empty | owner.rs:141-148, 58-61 |

Permits: acquired in admit (owner.rs:155-159), released when the task future completes or is
dropped (owner.rs:106), so before the JoinSet join.

## Invariants and properties

Safety (state predicates, in `ProxyOwner.cfg`):

- `TypeOK`: type and range checks.
- `PermitAccounting`: live sessions <= permits, and `permits = Permits - |live|`. Permits come back
  at finish, not at join.
- `JoinSetBound`: finished-but-unjoined tasks still count against MAX_CONNECTIONS (owner.rs:96).
- `NoBacklogWhileRefusing`: a kernel backlog exists only while the listener is `Acc`.
- `ConnectionConservation`: every client attempt is counted once (clients left + backlog + refused + accepted = Clients).
- `SessionAccounting`: accepted = sessions that were ever spawned.
- `OutcomeConsistent`: an outcome exists exactly for finished/joined sessions.
- `CountersConsistent`: `Counters.finished` counts sessions that returned from session::run, excluding aborted and panicked.
- `ReplyPending`: while not cancelled, every queued RefuseFor belongs to a session waiting for a reply.
- `ReportConsistent`: at `Done`, the JoinSet is empty, all permits are back, and
  `accepted = completed + cancelled + aborted + panicked` with `failed <= completed` (owner.rs:171-185).
- `NoOwnerError`: owner never exits with an error. This holds with a timed rebind failure; fatal accept faults remain a separate counterexample (Finding 2).
- `MessageTableOK`: status/framing table (message.rs:66-72), checked over all codes, policies and header-conflict values.

Action properties. These restate the guards of the actions they name (the guard is the code's select
precondition), so they check the guards are wired correctly, not an independent behaviour:

- `NoAcceptWhileRefusing`: no connection accepted unless the listener is `Acc` (owner.rs:151-154).
- `NoAcceptAfterStop`: no connection accepted once cancel is set (owner.rs:92 precedes :96).
- `NoQueueWhileRefusing`: a connection enters the backlog only while `Acc`.

Liveness (weak fairness on owner cancel, joins, session cancellation, reply completion, drain
completion and abort):

- `DrainCompletes`: `ctxCancel ~> phase = "Done"`. Passes in both the main and stuck configs.

## Findings (potential bugs)

### 1. Timed-resume rebind failure used to kill the proxy (historical baseline)

The runtime now keeps the control loop alive and records the failure while
disarming the expired timer. An explicit resume or newly scheduled refusal can
recover the listener. The updated bind-fault configuration enumerates 221,340
distinct states without an owner exit. The historical evidence below refers to
the source before this change; the current model abstracts the error payload.

`owner.rs:82-84` calls `self.rebind().await?` inside `drive()`. A failed `TcpListener::bind`
(owner.rs:136) therefore returns `Err` from `drive()`. `run()` then calls `stop()` unconditionally
(owner.rs:58), which cancels the owner's token (owner.rs:65), so every session is cancelled and
drained, and `run()` returns the error (owner.rs:59). `Proxy::shutdown` returns that error
(lifecycle.rs:90-99). The same bind failure reached through `Control::Resume` is returned only to
the caller (owner.rs:124, 127) and the owner keeps running. The listener is rebound to a fixed
ephemeral address (lifecycle.rs:53; owner.rs:136), so another process taking that port during a
refusal window is enough.

Counterexample (`ProxyOwner_bindfail.cfg`, invariant `NoOwnerError` violated, 7 states including the initial state):

1. One client connects while the listener is `Acc`, so the connection is in the backlog (`ClientConnect`).
2. Owner accepts it and session 1 takes a permit (`OwnerAccept`).
3. Session 1 hits `RefusedConnection` and sends `RefuseFor`. The owner enters `RefUntil(clock+1)`, drops the listener, and replies (`CmdRefuseFor`; session 1 is `Replied`).
4. Clock ticks to the deadline (`Tick`).
5. Timer fires, rebind fails, `drive()` returns `Err`, and the owner is fatal (`ResumeTimerFail`: `Draining`, all sessions cancelled).

The model's trace does not need session 1 to finish first. In the code, session 1 then finishes as
Completed when its task is polled; that is not on the path to the violation.

Current behavior: stay in manual refusal on failure, not in expired timed refusal.
The runtime remembers the latest error in its shutdown report; later errors may replace
it. The model only asserts that the owner and sessions remain active.

### 2. Any accept() error is fatal to the owner (potential bug / design question, confirmed)

`owner.rs:80` is `Event::Accepted(result) => self.spawn(result?)?`. An error from
`listener.accept()` (owner.rs:160) is therefore fatal to the whole proxy and cancels all sessions
(owner.rs:58, 65). Some accept errors are transient or per-connection (for example, descriptor
exhaustion, EMFILE, or ECONNABORTED-style errors), and a proxy would normally log and continue.
Counterexample (`ProxyOwner_acceptfail.cfg`): an accept error after one client connects kills the
owner in 3 states (initial, `ClientConnect`, `OwnerAcceptFail`).

### 3. Drain-timeout abort is effectively a dead safety net (observation, confirmed)

`session::run` (session.rs:55-64) puts the cancel branch in a biased `select!` around the
whole of `serve()`, so every await point in a session observes cancellation. `stop()` cancels
before draining (owner.rs:65), so in practice sessions finish as `Cancelled` and `abort_all`
(owner.rs:70) is not reached under cooperative scheduling. The model only reaches `Aborted` when a session is marked
`stuck` (`StuckAllowed`), which the code structure rules out. The 2-second DRAIN_TIMEOUT
(proxy.rs:58) is therefore only a defensive bound. This is not a bug, but it means the abort branch
and its report counts are untested in practice. The one caller that inspects the result
(`crates/cmdb-bench/src/sweep/proxy.rs:122-124`) turns any nonzero `aborted` or `panicked` into an
error, so an abort would surface there.

### 4. Minor observations

- `Counters.finished` (session.rs:65) does not count aborted or panicked tasks. The model's
  `CountersConsistent` confirms the counter matches the DrainReport buckets, but the counter is not
  "all sessions finished". Also, `Proxy::shutdown` consumes the proxy (lifecycle.rs:90), so the
  counters can only be read before shutdown.
- `message.rs:65` evaluates `body_framing` (which errors on a Content-Length plus
  Transfer-Encoding conflict) before the status checks at lines 66-72. A 1xx, 204 or 304 with such
  a conflict is therefore a Framing error rather than an empty body. RFC 9112 forbids senders from
  producing that combination, so the error is defensible. It is recorded only as an ordering choice.
- `Event::Command(None)` and `Joined(None)` (owner.rs:77, 79) are unreachable: the owner's own
  `Context` holds a `Sender` clone, and `join_next` is guarded by `!is_empty()` (owner.rs:93).
- The Refuse/RefuseFor/Resume path is safe against a deadlock during stop. A session blocked on
  its reply is cancelled first (owner.rs:65 precedes drain), and that is what the model checks.
- `MAX_OWNER_EVENTS = 1_000_000_000` (proxy.rs:52). `drive()` returns `Err(Limit("owner event count"))`
  (owner.rs:87) once that many events have been handled, and that error is fatal in the same way as
  Findings 1 and 2. It is not modelled. Reaching it needs on the order of 10^9 events in one
  owner lifetime, so it is a latent limit for a very long-running proxy, not a test-reachable bug.
- `spawn` calls `self.context.state.accepted()?` (owner.rs:102). That only fails on a poisoned
  state mutex (state.rs:103-107), so it is another fatal path that is not modelled.

### 5. Review fix: reply delivery was merged with session completion (model bug, fixed)

The previous revision made `CmdRefuseFor` set the requesting session straight to
`Finished`/`Completed`. In the code the owner only sends the reply (owner.rs:127); the session task
finishes when it is next polled, and `session::run`'s biased select checks cancel first
(session.rs:57-59). If the owner is cancelled after the reply but before that poll, the outcome is
`Cancelled`, which the old model could not produce. The model now has a `Replied` state:
`CmdRefuseFor` moves the session to `Replied` and `SessReplyDone` completes it, while
`SessCancelled` applies from `Replied`. The reply-then-cancel state is reachable (probe above), so
the `Cancelled`-after-reply outcome is reachable. The invariants are unchanged by this and still
hold.

## Discrepancy with the brief

The brief describes a channel with pause, resume, stop and drain commands. The code has
`Control::{Refuse, RefuseFor, Resume}` only (lifecycle.rs:30-34). Stop and drain are not commands:
stop is `CancellationToken::cancel` (lifecycle.rs:90-91), and drain is the internal `stop()` path
(owner.rs:63-73). The model maps pause to `Refuse`, timed pause to `RefuseFor` (session-originated
only), resume to `Resume`, and stop to shutdown. `Status` in the brief corresponds to
`message::Status` (message.rs:37-42), which is internal to message.rs; the model keeps its
classification as a state-independent table.

## Simplifications

- **Time**: a bounded integer clock (`MaxClock = 2`, `RefuseDur = 1`). Timed refusal uses
  this clock. DRAIN_TIMEOUT is not clock-based; `DrainAbort` is enabled non-deterministically
  whenever a stuck session exists.
- **Clients and backlog**: 3 client attempts total. The kernel backlog is a counter with no
  OS limit. A listener drop resets it (refused, not queued).
- **Sessions**: HTTP parsing, upstream I/O, stall and reset faults are abstracted. A session can
  finish as Completed or Failed on its own, panic, be cancelled, or request `RefuseFor`. Reset
  and Stall reach `Handled` -> `Close` -> Completed (session.rs:135-142, 118-119); their socket or
  stall-buffer I/O errors give Failed (session.rs:136, 140, 196), which the nondeterministic
  Failed branch of `SessNaturalDone` covers. They are not modelled separately.
  Sessions are bounded to 3 ids, one per accepted connection.
- **Commands**: channel capacity 2 (the code uses 64). Command replies are modelled only as the
  `Replied` step (the reply itself is not a value). API calls are bounded by `ApiBudget`. Blocking
  sends (channel full) are modelled by guards: a send only happens when the queue has room.
  `Proxy::drop` (lifecycle.rs:101-108) is not modelled.
- **Task scheduling**: the poll of a session task is not a separate step. `SessReplyDone` and
  `SessNaturalDone` omit `ctxCancel` from their guards, which over-approximates the case where
  cancel is set during the poll that finishes the task. This only adds behaviours, so the safety
  invariants are not weakened by it.
- **Permits**: `admit` holds a permit while waiting in accept(). The permit is released when the
  select picks another branch. Nothing else acquires permits, so this is not observable and the model
  counts only permits held by live tasks.
- **Select priority**: `tokio::select!` biased order (owner.rs:91-97) is encoded with guards:
  cancel > join > command > resume timer > admit.
- **Fatal errors**: accept and rebind failures are non-deterministic and are only enabled with their constant set.
  The fatal paths listed in Finding 4 (event limit, poisoned state) are not modelled.
- **Owner token vs root**: `ctxCancel` stands for the owner's token (a child of the Proxy's root,
  lifecycle.rs:56-57). A fatal exit sets it, but the root token is not cancelled. The model needs
  this only for session cancellation and the `Shutdown` guard.
- **Message table**: a state-independent check over the abstract status codes and a header-conflict
  boolean. The real header parsing is not modelled.
- **Stutter** in `Done` is added so the terminal state is not a deadlock.

## Review

Reviewed 2026-12-08 by an independent reviewer, who did not write the model. Every `.tla`, `.cfg`
and this README was read, and the Rust in `crates/harness/src/proxy/` (owner.rs, session.rs,
lifecycle.rs, message.rs, protocol.rs, state.rs, and the constants in proxy.rs) was read in full.
Each action's citation and guard was checked against the code.

What was verified and found correct:

- Citations for owner.rs, session.rs, lifecycle.rs, message.rs and the constants, except the ones fixed below.
- Select-priority guards (owner.rs:89-98), the `Fin = {}` / `~CmdReady` / `ResumeDue` guards, and the
  `ctxCancel = FALSE` guards on admit and command processing.
- Counter and DrainReport mapping (owner.rs:171-185 against `OwnerJoin`, `SessNaturalDone`, `SessPanic`,
  `SessCancelled`, `CmdRefuseFor`, `DrainAbort`).
- The message table against message.rs:54-82. 101 errors before the framing check, and `body_framing`
  (line 65) runs before the Head/Bodyless shortcut at lines 69-71. `MessageTableOK` is consistent with that.
- Finding 1: owner.rs:82-84 is `self.rebind().await?`, and `Control::Resume` (owner.rs:124) only replies with the
  error (owner.rs:127). Confirmed.
- Finding 2: owner.rs:80 is `Event::Accepted(result) => self.spawn(result?)?`. Confirmed.
- Caller behaviour (the question in the brief): `run()` cancels sessions itself. `stop()` runs
  unconditionally at owner.rs:58, and cancels the owner token at owner.rs:65 before `result?` at :59.
  The caller does not need to cancel anything. `Proxy::shutdown` (lifecycle.rs:90-98) only surfaces the
  Err. Between a fatal exit and `shutdown`, the proxy is silently dead: the listener is gone, so connections
  are refused, and commands fail with `Stopped`. The README's earlier wording was correct.
- Finding 3: structurally correct under cooperative scheduling, with the caveat above.
- Finding 4 bullets: checked; `Event::Command(None)` and `Joined(None)` are unreachable as stated.

What was changed:

- `ProxyOwner.tla`: added the `Replied` session state, `SessReplyDone`, and `Replied` in `Live`,
  `Unjoined` and `SessCancelled`. `CmdRefuseFor` now moves to `Replied` (Finding 5). Added
  `WF_vars(SessReplyDone(s))` to the fairness. Fixed the citations `owner.rs:111-116` → `owner.rs:113-116`,
  `owner.rs:81` → `owner.rs:90-95` (select arm at :94), and the DrainAbort citation `owner.rs:146-148` →
  `owner.rs:70` (abort_all) within `owner.rs:66-72`. Documented that `ctxCancel` is the owner token.
- `README.md`: the TLC table, the Finding 1 counterexample (it had two clients and 9 states; the trace is one
  client and 7 states), the Finding 2 counterexample counts (it said 128/187; the actual numbers are 24/24),
  the `AwaitReply`/`Replied`/`Cancelled` transition rows, the `owner.rs:49`/`owner.rs:160` citation for backlog,
  the Reset/Stall description (they can also Fail on I/O errors), and the new Finding 4 and 5 bullets.
  The Finding 3 caller claim now cites `crates/cmdb-bench/src/sweep/proxy.rs:122-124`.

What was not changed and why: the model still does not model the event-count limit (Finding 4) or the
poisoned-state errors. They are unreachable in practice, so adding them would only add states.

Final TLC results (after the changes, TLC 2026.12.06, `TLC_WORKERS=2`):

- `ProxyOwner.cfg`: No error has been found. 628,150 generated, 204,978 distinct, depth 24.
- `ProxyOwner_stuck.cfg`: No error has been found. 3,279,646 generated, 1,117,707 distinct, depth 24.
- Historical before the repair: `ProxyOwner_bindfail.cfg` violated `NoOwnerError` in a 7-state trace.
- Historical (before the repair): `ProxyOwner_bindfail.cfg` without `NoOwnerError`: No error has been found. 648,878 generated, 212,010 distinct, depth 24.
- `ProxyOwner_acceptfail.cfg`: `NoOwnerError` violated, as expected. 24 generated, 24 distinct at violation, 3-state trace.
- `sany ProxyOwner.tla`: parses (exit 0).
