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
| `ProxyOwner_bindfail.cfg` | Rebind may fail; expected violation of `NoOwnerError` |
| `ProxyOwner_acceptfail.cfg` | Accept may error; expected violation of `NoOwnerError` |

Run from this directory: `tlc ProxyOwner.tla`, `tlc ProxyOwner.tla ProxyOwner_stuck.cfg`, etc.

## TLC results

| Config | Result | Distinct states | Generated | Notes |
|---|---|---|---|---|
| `ProxyOwner.cfg` | **PASS** — no error | 131,781 | 383,908 | depth 23; all invariants, action properties and `DrainCompletes` |
| `ProxyOwner_stuck.cfg` | **PASS** — no error | 740,796 | 2,082,748 | includes the abort path; `DrainCompletes` still holds |
| `ProxyOwner_bindfail.cfg` | **FAIL** `NoOwnerError` (expected for this fault) | ~10,163 at violation | — | 9-state counterexample, see Finding 1 |
| same, without `NoOwnerError` | PASS | 133,611 | 388,520 | the bind fault breaks only the owner-error property |
| `ProxyOwner_acceptfail.cfg` | **FAIL** `NoOwnerError` (expected for this fault) | 128 at violation | 187 | 3-state counterexample, see Finding 2 |

Parameters (main config): `Permits = 2` (MAX_CONNECTIONS), `Clients = 3`, `CmdCap = 2`,
`MaxClock = 2`, `RefuseDur = 1`, `ApiBudget = 1`, session faults and panics enabled.

Reachability was checked separately with negated probe invariants, each of which TLC
violated, so the behaviours are reachable: Until-refusal, cancelled outcome, panicked outcome,
session `RefusedConnection` request, command queue full, permits exhausted with a backlog,
timer-due resume, refused-after-accept, join during drain, `Done` with cancelled sessions,
backlog reset on refusal, and the abort path (under `StuckAllowed`).

SANY parses the spec cleanly. TLC prints a harmless warning that `MessageTableOK` is a
constant-level formula.

## States

Listener (`intake`, `ListenerState` at owner.rs:27-30, `ResumePolicy` at owner.rs:23-26):

- `Acc`: `Accepting(listener)`. The kernel backlog can hold connections.
- `RefMan`: `Refusing(Manual)`. No listener, so clients are refused.
- `RefUntil(deadline)`: `Refusing(Until(Instant))`. No listener, and a timer resumes it.

Owner phase (`phase`): `Driving` (drive loop, owner.rs:74), `Draining` (stop(), owner.rs:63),
`Done` (stop() returned, owner.rs:58-61).

Session (`sess`): `Unused`, `Running` (holds a permit), `AwaitReply` (holds a permit, waiting on
a `RefuseFor` reply), `Finished` (task completed, permit released, still in JoinSet), `Joined`
(recorded in DrainReport). Outcome (`outc`): `Completed`, `Failed`, `Cancelled`, `Panicked`,
`Aborted`.

Message status (pure table, `StatusOf` / `FramingOf`): `Informational` (1xx except 101),
`Error` (101, message.rs:77), `Bodyless` (204/304, message.rs:79), `Body` (everything else),
with framing `NotFinal`, `Error`, `Empty` (HEAD or bodyless), `Body`.

## Transitions

| From -> To | Trigger | Source |
|---|---|---|
| (client) -> backlog | connect while `Acc` | lifecycle.rs:53 (listener) |
| (client) -> refused | connect while not `Acc` | owner.rs:131-133 (listener dropped) |
| `Driving` -> `Draining` | cancel observed (shutdown) | lifecycle.rs:90-91; owner.rs:92, 77; owner.rs:63-66 |
| `Acc`/`RefUntil` -> `RefMan` (+ backlog reset) | stop(): intake replaced | owner.rs:63-64, 131-133 |
| `Acc`/`RefMan`/`RefUntil` -> `RefMan` | `Control::Refuse` (API `Proxy::refuse`) | owner.rs:113-116; lifecycle.rs:82-83 |
| `Acc`/`RefMan`/`RefUntil` -> `RefUntil(now+d)` | `Control::RefuseFor` from a session | owner.rs:117-123; session.rs:143-146 |
| `RefMan`/`RefUntil` -> `Acc` | `Control::Resume` (API) → rebind; no-op if `Acc` | owner.rs:124, 134-140; lifecycle.rs:86-87 |
| `RefUntil` -> `Acc` | deadline reached, timer fires, rebind OK | owner.rs:95, 82-84, 134-140 |
| `RefUntil` -> `Draining`, fatal | deadline reached, rebind **fails** (`?` propagates out of drive) | owner.rs:83 → 58-59 |
| `Acc` -> `Draining`, fatal | accept() returns an error (`result?`) | owner.rs:80, 160 |
| (none) -> `Running` | admit (permit, guard `tasks.len() < MAX_CONNECTIONS`) + accept + spawn | owner.rs:96-97, 151-162, 100-110 |
| `Running` -> `AwaitReply` | fault `RefusedConnection`, sends RefuseFor | session.rs:143-146 |
| `AwaitReply` -> `Finished`(Completed) | owner processes RefuseFor, reply Ok, Handled -> Close -> Ok | owner.rs:117-127; session.rs:118-119, 61 |
| `Running` -> `Finished`(Completed/Failed) | serve() finishes on its own | session.rs:61, 67, 65 |
| `Running` -> `Finished`(Panicked) | task panics (finished() skipped) | owner.rs:181 |
| `Running`/`AwaitReply` -> `Finished`(Cancelled) | cancel token observed by the biased select | session.rs:55-59, 65-66 |
| `Running`/`AwaitReply` -> `Finished`(Aborted) | DRAIN_TIMEOUT, then abort_all (futures dropped, no finished()) | owner.rs:66-71, 146-148; proxy.rs:58 |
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
- `NoOwnerError`: owner never exits with an error. This holds when `BindFail` and `AcceptFail` are FALSE and is violated otherwise (Findings 1 and 2).
- `MessageTableOK`: status/framing table (message.rs:66-72), checked over all codes, policies and header-conflict values.

Action properties:

- `NoAcceptWhileRefusing`: no connection accepted unless the listener is `Acc` (owner.rs:151-154).
- `NoAcceptAfterStop`: no connection accepted once cancel is set (owner.rs:92 precedes :96).
- `NoQueueWhileRefusing`: a connection enters the backlog only while `Acc`.

Liveness (weak fairness on owner cancel, joins, session cancellation, drain completion and abort):

- `DrainCompletes`: `ctxCancel ~> phase = "Done"`. Passes in both the main and stuck configs.

## Findings (potential bugs)

### 1. Timed-resume rebind failure kills the whole proxy (potential bug)

`owner.rs:82-84` calls `self.rebind().await?` inside `drive()`. A failed `TcpListener::bind`
(owner.rs:136) therefore returns `Err` from `drive()`, which runs `stop()` (owner.rs:58), cancels
every session, and makes `Proxy::shutdown` return an error (lifecycle.rs:90-99). The same bind
failure reached through `Control::Resume` is returned only to the caller (owner.rs:124, 127) and
the owner keeps running. The listener is rebound to a fixed ephemeral address (lifecycle.rs:53; owner.rs:136),
so another process taking that port during a refusal window is enough.

Counterexample (`ProxyOwner_bindfail.cfg`, invariant `NoOwnerError` violated):

1. Two clients connect (backlog = 2).
2. Owner accepts session 1 (permit taken).
3. Session 1 requests `RefusedConnection`, so the owner enters `RefUntil(clock+1)`, drops the listener, and session 1 completes (`Completed`).
4. Clock ticks to the deadline.
5. Timer fires, rebind fails, `drive()` returns `Err`, and the owner is fatal (`Draining`, all sessions cancelled).

Suggested direction (for the author to decide): treat a timer rebind failure like the API path,
e.g. retry or stay `RefUntil` and report the error, rather than propagating it with `?`.

### 2. Any accept() error is fatal to the owner (potential bug / design question)

`owner.rs:80` is `Event::Accepted(result) => self.spawn(result?)?`. An error from
`listener.accept()` (owner.rs:160) is therefore fatal to the whole proxy and cancels all sessions.
Some accept errors are transient or per-connection (for example, descriptor exhaustion, EMFILE,
or ECONNABORTED-style errors), and a proxy would normally log and continue. Counterexample
(`ProxyOwner_acceptfail.cfg`): an accept error after one client connects kills the owner in
3 states.

### 3. Drain-timeout abort is effectively a dead safety net (observation)

`session::run` (session.rs:55-64) puts the cancel branch in a biased `select!` around the
whole of `serve()`, so every await point in a session observes cancellation. `stop()` cancels
before draining (owner.rs:65), so in practice sessions finish as `Cancelled` and `abort_all`
(owner.rs:70) is not reached. The model only reaches `Aborted` when a session is marked
`stuck` (`StuckAllowed`), which the code structure rules out. The 2-second DRAIN_TIMEOUT
(proxy.rs:58) is therefore only a defensive bound. This is not a bug, but it means the abort branch
and its report counts are untested in practice.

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
  and Stall map to a Completed finish (session.rs:135-142, 118-119) and are not modelled separately.
  Sessions are bounded to 3 ids, one per accepted connection.
- **Commands**: channel capacity 2 (the code uses 64). Command replies are not modelled, only their
  effect. API calls are bounded by `ApiBudget`. `Proxy::drop` (lifecycle.rs:101-108) is not modelled.
- **Permits**: `admit` holds a permit while waiting in accept(). The permit is released when the
  select picks another branch. Nothing else acquires permits, so this is not observable and the model
  counts only permits held by live tasks.
- **Select priority**: `tokio::select!` biased order (owner.rs:91-97) is encoded with guards:
  cancel > join > command > resume timer > admit.
- **Fatal errors**: accept and rebind failures are non-deterministic and are only enabled with their constant set.
- **Message table**: a state-independent check over the abstract status codes and a header-conflict
  boolean. The real header parsing is not modelled.
- **Stutter** in `Done` is added so the terminal state is not a deadlock.
