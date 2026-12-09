# Sweep page execution (pagination cursor and PageStage)

TLA+ model of one scope's page sequence in the sweep executor: how a lease
becomes a `PageStage` (Commit / Finalize / Failure), how the pagination cursor
advances, when repeated tokens and the page limit terminate, how a scope is
finished exactly once, and how `ResumeMode` selects a fresh or pending sweep.

Files:

- `SweepPage.tla`: the specification.
- `SweepPage.cfg`: TLC model, `MaxPages = 3`, `HasTruncatedPath = TRUE`.
- `SweepPage_NoTrunc.cfg`: second model, `MaxPages = 3`, `HasTruncatedPath = FALSE`
  (plan without a truncated flag, so a missing token always means done).

## Source

| Area | File |
|---|---|
| Page state machine | `crates/sweep/src/execution/page.rs` |
| Cursor advance, decode, limit | `crates/sweep/src/execution/page/cursor.rs`, `page/cursor/resume.rs` (decode, checkpoint request fields) |
| Token extraction, truncated flag, tuple rule | `page/cursor/tokens.rs` |
| Error to outcome mapping, finalize, release | `page/settlement.rs` |
| Store-side repeated-token detection | `crates/engine/src/inventory/postgres/commit/queue.rs` (ADVANCE SQL line 10, advance 12-33), `crates/engine/src/inventory/memory_queue.rs:242-319` |
| ResumeMode | `crates/sweep/src/execution/shared.rs:36-44`, `crates/sweep/src/execution/collection/fleet.rs:59-76` |

## States

Scope (store-visible): `NotStarted` (ResumeMode `Required` with nothing pending),
`Pending` (work queued or leased), `Finished` (store finish effect applied),
`Released` (executor cancelled; lease released, scope left resumable).

Stage (in-flight PageStage between lease and commit): `none`, `Commit`,
`Finalize`, `Failure`, `Cancel`.

Checkpoint: `cursor = [pages, partial, token]` plus digest `history` (the
store's `work_tokens`).

## Transitions

| From | To | Trigger | Source |
|---|---|---|---|
| (Init) | NotStarted | `ResumeMode::Required`, no pending sweep | `fleet.rs:69-70` |
| (Init) | Pending | `Fresh` or `IfPresent` without pending selects a new ID; the model assumes manifest and seed admission succeed | `fleet.rs:59-75`, `collection.rs:279-288` |
| (Init) | Pending from a mid checkpoint (pages=1, digest {A}) | `IfPresent`/`Required` resumes a pending sweep | `fleet.rs:65-68` |
| Pending, stage none | stage Cancel | executor cancelled at lease start | `page.rs:87-92` |
| Pending, stage none | stage Failure(Failed) | preflight error (persisted cursor decode, lookup, ancestry); no API call, checked before the limit | `page.rs:107`, `page/cursor/resume.rs:3-23` |
| Pending, stage none | stage Finalize(Partial, Limit) | `cursor.partial` or `pages >= max_pages` (no API call) | `page.rs:126-131` |
| Pending, stage none | stage Failure | API error (Denied, Prerequisite, EndpointAbsent, Absent, Unsupported, other) | `page.rs:157-166`, `settlement.rs:9-34` |
| Pending, stage none | stage Failure(Failed) | truncated flag non-boolean, or truncated=true with no token | `tokens.rs:56-66`, `tokens.rs:38-54` |
| Pending, stage none | stage Commit(done) | no continuation (token absent/empty, or truncated=false) | `tokens.rs:9-22`, `page.rs:435-444` |
| Pending, stage none | stage Commit(continue, pages+1, partial = pages+1 >= max) | token present | `cursor.rs:62-80`, `page.rs:438-444` |
| Pending, stage none, cancel arrives during the call | stage Cancel (ok response) or the error stage (error response), `cancelled` set | `CancelDuringCall`; a response passes the checkpoint at `assembly.rs:49` / `page.rs:416` before any parsing and becomes `Failure(Cancelled)` | `assembly.rs:34-36, 49`, `page.rs:416`, `settlement.rs:20-23` |
| stage Commit (done) | Finished, Complete | store commit with `done` | `page.rs:537-560` (551-552), `queue.rs` ADVANCE |
| stage Commit (digest already in history) | Finished, Partial | repeated token | `page.rs:548-550`, `queue.rs` ADVANCE, `memory_queue.rs:242-319` |
| stage Commit (new digest) | Pending, cursor advanced | queue next page | `page.rs:496-521`, `memory_queue.rs` advance |
| stage Finalize | Finished | `finalize` (limit / unavailable / endpoint skip) | `page.rs:467-469`, `settlement.rs:77-88` |
| stage Failure | Finished, outcome by error | `finish_error`: Absent with prefix -> Partial, Absent without -> Complete, EndpointAbsent -> Unobserved, Denied or Prerequisite -> Inaccessible, Unsupported -> Unsupported, other -> Failed | `page.rs:470-473`, `settlement.rs:3-48`, `settlement.rs:50-57` |
| stage Cancel | Released | `ApiError::Cancelled` release | `page.rs:470-473`, `settlement.rs:20-23`, `settlement.rs:70-75` |
| any stage | none | commit/finish consumed the stage | `page.rs:452-475` |

Environment action `Cancel` (one shot, any time while Pending) models a cancel
observed between steps. `CancelDuringCall` (one shot, only on the call path)
models a cancel that lands while the API call is in flight; the checkpoints
that observe it are `assembly.rs:34-36` (called from `assembly.rs:49` and
`page.rs:416`) and `page.rs:87` for the start of the lease.

## Invariants and properties checked

Invariants:

- `TypeOK`: all variables stay in their domains.
- `FinalizeOnce`: at most one store finish effect per scope.
- `ScopeCoherent`: `Finished` implies exactly one finish and a non-None outcome;
  `Pending`, `Released`, `NotStarted` imply no finish; `NotStarted` implies no stage and no commits.
- `CursorBounded`: `pages <= MaxPages` and `partial <=> pages >= MaxPages`.
  The `partial <=> ` half only holds because the model omits the
  `MAX_TOKEN_RECORD` byte partial (`cursor.rs:67`), which can set `partial` earlier.
- `CauseMatchesOutcome`: each terminal cause maps to the outcome that the code
  assigns to it (Done->Complete, Repeated->Partial, Limit->Partial at the limit,
  AbsentEmpty->Complete, AbsentPrefix->Partial, Error->non-Complete).
- `RowCountsConsistent`: reported rows never exceed committed pages.
- `ResumeConsistent`: restates the ID-selection decision in `fleet.rs:59-73`
  (Fresh always selects a new ID; resume when pending and not Fresh; Required
  without pending leaves `NotStarted`). It does not check manifest or seed
  admission. The same `ResumeOutcome` operator defines `resumeOutcome`, so
  this is a model-consistency check, not additional Rust behavior evidence.

Temporal:

- `FailureNeverCommits`: `[][stage = Failure => stage' # Commit]`. Holds by
  construction (no action turns a Failure stage into a Commit); kept as a cheap guard.
- `FinishedAbsorbing`: a finished scope never changes scope state.
- `Termination`: `<>(scope in {Finished, Released, NotStarted})`, under
  `WF` on the progress actions (stage, commit, finalize, failure, release).

## TLC result

Default model (`SweepPage.cfg`, `MaxPages = 3`, `HasTruncatedPath = TRUE`):

```
Model checking completed. No error has been found.
11625 states generated, 7009 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 10.
```

Second model (`SweepPage_NoTrunc.cfg`, `MaxPages = 3`, `HasTruncatedPath = FALSE`):

```
Model checking completed. No error has been found.
11625 states generated, 7009 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 10.
```

The two models reach the same 7009 states. The truncated flag only chooses
between transitions whose resulting stage records (Commit(done), Failure(Failed),
Commit(continue)) are already reachable through other responses, so the
distinction is not observable in the state space. The no-truncated model is
kept because it is the plan shape the code also supports.

Previous (pre-review) results, for comparison: default 10383 generated /
6721 distinct; `MaxPages = 4` no-truncated model 14779 / 9389. The increase in
the default model is the preflight-failure choice (6721 without it, verified
by ablation). The no-truncated model was changed to `MaxPages = 3` because at
`MaxPages = 4` the page limit is unreachable with three tokens (see below).

Reachability was checked on scratch copies by temporarily asserting that each
cause is never reached. For the default model, `Repeated`, `Limit`, `Error`,
`AbsentPrefix`, `AbsentEmpty` and `Done` each produced a counterexample. For
the no-truncated model at `MaxPages = 4`, `Limit` was never reached (with
three distinct tokens and one resumed page, at most three pages can be
committed); that is why the config was changed to `MaxPages = 3`, where
`Limit` is reachable. The `Limit` cause was unreachable in the default model
at first because the model had only two continuation tokens. The page limit
can only be hit by a third distinct token, so the token set was widened to
`{A, B, C}`. This was a modelling fix, not a code finding.

## Findings

No invariant or temporal property is violated under the modelled behaviour, so
no real violation of the Rust code was found. Observations, none of which is a
correctness bug as far as the model shows:

1. **Spurious work hint after a repeated-token terminal (benign).** On a
   repeated token, the store terminates the scope and returns `next = None`
   (memory store: `memory_queue.rs:265` sets `terminal = page.done || repeated`
   and `memory_queue.rs:270-271` forces `next = None`).
   `Paged::committed(summary, next=None, done=false, children=false)` at
   `page.rs:38` then computes `work_available = true`. The caller
   `draining.rs:129-133` calls `activity.page_committed()`
   (`draining/parallel/activity.rs:28-30`, `notify_waiters`), which wakes
   waiting sibling workers. Those workers re-check the queue; that re-check
   behaviour was read, not run. Expected cost is one extra wake-up, not a
   livelock. The spec does not model the hint.

2. **Repeated-token detection is over the merged request, not each token.**
   The digest is taken over the full merged request record (`tokens.rs:21-22`,
   `cursor.rs:68`). For a multi-token tuple where one token cycles but another
   keeps changing, the digest never repeats and the scope runs until
   `max_pages` (bounded, so it still terminates). The model uses one token, so
   this case is not checked. It is a property of the design, not a defect.

3. **Fresh selects a new ID; it does not create a second active sweep.**
   `ResumeMode::Fresh` skips discovery and selects a new sweep ID
   (`collection/fleet.rs:59-75`). The model's `Created` result abstracts that
   choice, not whether the store admits the manifest or work.
   - The in-memory store rejects manifest creation with `ActiveSweepConflict`
     when its active slot holds a different ID (`memory_sweep/store.rs:178-184`).
   - PostgreSQL accepts a new account manifest without adding queue rows
     (`postgres/work/manifest.rs:22-31`). Root enumeration goes through
     `collection.rs:279-288` and `draining/seeding.rs:3-16` to the store.
     For a nonempty seed batch, `seed_works_guarded` checks the expected sweep
     ID under the queue lock before inserting work (`postgres/work.rs:23-35`).
     When the older sweep is the only one with pending or leased rows, the
     check returns `ActiveSweepConflict` for the new ID
     (`postgres/accounts.rs:16-47`). An empty seed bypasses the check but
     inserts nothing.
   - The manifest alone is not active. Account discovery reads state-0/1 queue
     rows, so the older pending sweep remains discoverable; a manifest-only
     second ID does not cause `MultipleActiveSweeps`.

   This is a source correction, not a reproduced end-to-end Fresh run. The
   repository's ignored PostgreSQL test asserts that only one of two
   competing sweep IDs may seed work for the same account
   (`crates/engine/tests/postgres_work.rs:104-122`).

4. **Two different rules for absence mid-pagination.** An `Absent` error with a
   committed prefix becomes `Partial` (`settlement.rs:50-57`), but an
   `EndpointAbsent` error becomes `Unobserved` (`settlement.rs:24-26`). Both
   are non-Complete, so neither claims false completeness. The difference is
   stated in the code only for `Absent` (comment at `settlement.rs:52`).
   Noted, not flagged as a bug.

## Simplifications

- Single scope, single lease at a time. Lease expiry, `StaleLease` and the
  keep-lease fast path (`commit_page_keeping`, `page.rs:528-533`) are not
  modelled. A lost lease is treated as the commit never happening. The Rust code
  handles `StaleLease` explicitly as a no-op (`page.rs:518`, and
  `settlement.rs:85` for finalize), but the model has no lease, so that
  branch is not represented.
- Rows are 0 or 1 per page. `skipped_child_requests`, child work, tag endpoints,
  and resource emissions are not modelled.
- Tokens are abstract: `A`, `B`, `C`, plus `NONE` (absent or empty string). The
  digest is the token itself. Single-token tuples only; the optional-token and
  all-optional rules are covered only by the `NONE` branch.
- Responses are abstract: truncated flag in {TRUE, FALSE, BAD} (or NA when the
  plan has no truncated path), token in {NONE, A, B, C}, and one error kind
  from {Denied, Prerequisite, EndpointAbsent, Absent, Unsupported, Other}.
  `Prerequisite` maps to the same outcome as `Denied`, so it produces no new
  states (it only adds generated transitions).
- Preflight failures (persisted cursor decode, plan lookup, ancestry) are a
  nondeterministic `Failed` choice, not a specific cause. They are checked
  before the limit, as in the code (`page.rs:107` before `page.rs:126`).
- `MAX_TOKEN_RECORD` byte-size partial, the cursor byte bound, and the
  `EndpointAbsent` known-absence skip (`page.rs:145-156`) are not modelled.
- The region-unavailable finalize (`page.rs:117-124`) and the account-mismatch
  failure (`page.rs:93-98`) are omitted. Store-commit errors other than
  `StaleLease` (`page.rs:519`) are not modelled; the model always commits.
- The truncated-flag branch that fails with "omitted continuation" and the
  generic `Failed` stage share one stage record, so the state space cannot
  tell them apart (see the TLC result section).
- `ResumeMode` is chosen nondeterministically at Init, with a pending sweep
  either present or absent. Resumed scopes may start from a checkpoint with one
  committed page.

## Review (2026-12-08)

Independent review of the model against the Rust source. Verified every action
against its cited line, every invariant and property against the code, and
every `.cfg` by running TLC.

What was verified:

- Every citation in the spec header and in this README, by opening the file at
  the cited line. Several were drifted or pointed at the wrong file.
- The per-response decision (`Respond`) against `tokens.rs` (truncated flag,
  token extraction, required-token rule) and `cursor.rs:62-80` (advance).
- The error mapping against `settlement.rs:3-57`, including `Prerequisite`.
- The commit path against `page.rs:496-560` and the store ADVANCE in
  `postgres/commit/queue.rs` and `memory_queue.rs:242-319`.
- Finding 1 (work hint): `page.rs:38` gives `work_available = true` on a
  repeated token, and `draining.rs:129-133` is the caller.
- Finding 3 (Fresh): checked ID selection, manifest publication, active
  discovery and seed admission against both store implementations.
- Finding 4 (absence): `settlement.rs:24-26` and `50-57` are as stated.
- ResumeMode decisions against `fleet.rs:59-76` (matches `ResumeOutcome`).
- Reachability of each terminal cause in both configs, by probes.

What was changed:

- Citations (spec header and README): `resume.rs` -> `tokens.rs` for
  `truncated` and `validate_tuple` (spec 15, 17, 111-117; README Source and
  transitions); `queue.rs:12-30` -> ADVANCE SQL at `queue.rs:10`, advance at
  `12-33`; `memory_queue.rs:242-290` and `245-290` -> `242-319`; `page.rs:82-100`
  -> `82-98` plus the preflight at `102-115`.
- Missing transitions added to the spec: preflight failure (`StageChoices`,
  `page.rs:107`); cancel during the call (`CancelDuringCall`, with the
  checkpoints at `assembly.rs:49` and `page.rs:416`). The latter adds no new
  states, because the existing `Cancel` action could already interleave after
  staging, but it now records the call-path semantics.
- Error mapping: `Prerequisite` added to `ErrKinds` and mapped to `Inaccessible`
  (`settlement.rs:27-30`).
- `SweepPage_NoTrunc.cfg`: `MaxPages` 4 -> 3. At 4 the `Limit` cause was never
  reachable (verified by probe), so the limit path had no coverage in that model.
- README Finding 3: neither replacement nor a second active sweep follows
  from selecting a Fresh ID. In memory the conflict is at manifest admission;
  in PostgreSQL it is at nonempty seed admission. This is a source finding.
- README Finding 1: added the caller at `draining.rs:129-133` and the
  `memory_queue.rs` `next = None` cite; the worker re-check is marked as read
  but not run.
- README: `CursorBounded`'s `partial <=>` half depends on omitting
  `MAX_TOKEN_RECORD`; `ResumeConsistent` and `FailureNeverCommits` are
  tautological against the model (kept, stated as such); the StaleLease
  simplification now says the code handles it explicitly.

Final TLC results after the fixes (sany: no errors):

- `SweepPage.cfg`: `Model checking completed. No error has been found.`
  11625 states generated, 7009 distinct states found, depth 10.
- `SweepPage_NoTrunc.cfg`: `Model checking completed. No error has been found.`
  11625 states generated, 7009 distinct states found, depth 10.

Confidence in the fixes: high for the citation and transition corrections
(checked line by line); medium for the Postgres half of Finding 3 (static
reading of `accounts.rs` and the manifest path, not run).
