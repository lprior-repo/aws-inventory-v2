# Sweep page execution (pagination cursor and PageStage)

TLA+ model of one scope's page sequence in the sweep executor: how a lease
becomes a `PageStage` (Commit / Finalize / Failure), how the pagination cursor
advances, when repeated tokens and the page limit terminate, how a scope is
finished exactly once, and how `ResumeMode` selects a fresh or pending sweep.

Files:

- `SweepPage.tla`: the specification.
- `SweepPage.cfg`: TLC model, `MaxPages = 3`, `HasTruncatedPath = TRUE`.
- `SweepPage_NoTrunc.cfg`: second model, `MaxPages = 4`, `HasTruncatedPath = FALSE`
  (plan without a truncated flag, so a missing token always means done).

## Source

| Area | File |
|---|---|
| Page state machine | `crates/sweep/src/execution/page.rs` |
| Cursor advance, decode, limit | `crates/sweep/src/execution/page/cursor.rs` |
| Token extraction, truncated flag, tuple rule | `page/cursor/resume.rs`, `page/cursor/tokens.rs` |
| Error to outcome mapping, finalize, release | `page/settlement.rs` |
| Store-side repeated-token detection | `crates/engine/src/inventory/postgres/commit/queue.rs` (ADVANCE), `crates/engine/src/inventory/memory_queue.rs:242` |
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
| (Init) | Pending | `Fresh`, or `IfPresent`/`Required` with pending or a new sweep | `fleet.rs:59-73`, `shared.rs:39-44` |
| (Init) | Pending from a mid checkpoint (pages=1, digest {A}) | `IfPresent`/`Required` resumes a pending sweep | `fleet.rs:65-68` |
| Pending, stage none | stage Cancel | executor cancelled at lease start | `page.rs:87-92` |
| Pending, stage none | stage Finalize(Partial, Limit) | `cursor.partial` or `pages >= max_pages` (no API call) | `page.rs:126-131` |
| Pending, stage none | stage Failure | API error (Denied, EndpointAbsent, Absent, Unsupported, other) | `page.rs:157-166`, `settlement.rs:9-34` |
| Pending, stage none | stage Failure(Failed) | truncated flag non-boolean, or truncated=true with no token | `resume.rs:56-66`, `resume.rs:38-54` |
| Pending, stage none | stage Commit(done) | no continuation (token absent/empty, or truncated=false) | `tokens.rs:9-22`, `page.rs:435-444` |
| Pending, stage none | stage Commit(continue, pages+1, partial = pages+1 >= max) | token present | `cursor.rs:62-80`, `page.rs:438-444` |
| stage Commit (done) | Finished, Complete | store commit with `done` | `page.rs:537-560` (551-552), `queue.rs` ADVANCE |
| stage Commit (digest already in history) | Finished, Partial | repeated token | `page.rs:548-550`, `queue.rs` ADVANCE, `memory_queue.rs:242-290` |
| stage Commit (new digest) | Pending, cursor advanced | queue next page | `page.rs:496-521`, `memory_queue.rs` advance |
| stage Finalize | Finished | `finalize` (limit / unavailable / endpoint skip) | `page.rs:467-469`, `settlement.rs:77-88` |
| stage Failure | Finished, outcome by error | `finish_error`: Absent with prefix -> Partial, Absent without -> Complete, EndpointAbsent -> Unobserved, Denied -> Inaccessible, Unsupported -> Unsupported, other -> Failed | `page.rs:470-473`, `settlement.rs:3-48`, `settlement.rs:50-57` |
| stage Cancel | Released | `ApiError::Cancelled` release | `page.rs:470-473`, `settlement.rs:20-23`, `settlement.rs:70-75` |
| any stage | none | commit/finish consumed the stage | `page.rs:452-475` |

Environment action `Cancel` (one shot, any time while Pending) models
`executor.is_cancelled()` (`page.rs:87`, `assembly.rs:34-36`).

## Invariants and properties checked

Invariants:

- `TypeOK`: all variables stay in their domains.
- `FinalizeOnce`: at most one store finish effect per scope.
- `ScopeCoherent`: `Finished` implies exactly one finish and a non-None outcome;
  `Pending`, `Released`, `NotStarted` imply no finish; `NotStarted` implies no stage and no commits.
- `CursorBounded`: `pages <= MaxPages` and `partial <=> pages >= MaxPages`.
- `CauseMatchesOutcome`: each terminal cause maps to the outcome that the code
  assigns to it (Done->Complete, Repeated->Partial, Limit->Partial at the limit,
  AbsentEmpty->Complete, AbsentPrefix->Partial, Error->non-Complete).
- `RowCountsConsistent`: reported rows never exceed committed pages.
- `ResumeConsistent`: restates `fleet.rs:59-76` (Fresh always creates; resume when
  pending and not Fresh; Required without pending is an error and leaves
  `NotStarted`).

Temporal:

- `FailureNeverCommits`: `[][stage = Failure => stage' # Commit]`.
- `FinishedAbsorbing`: a finished scope never changes scope state.
- `Termination`: `<>(scope in {Finished, Released, NotStarted})`, under
  `WF` on the progress actions (stage, commit, finalize, failure, release).

## TLC result

Default model (`SweepPage.cfg`, `MaxPages = 3`, `HasTruncatedPath = TRUE`):

```
Model checking completed. No error has been found.
10383 states generated, 6721 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 10.
```

Second model (`SweepPage_NoTrunc.cfg`, `MaxPages = 4`, `HasTruncatedPath = FALSE`):

```
Model checking completed. No error has been found.
14779 states generated, 9389 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 10.
```

Reachability was checked separately on a scratch copy by temporarily asserting
that each cause is never reached. `Repeated`, `Limit`, `Error`, `AbsentPrefix`
and `Done` each produced a counterexample, so those paths are exercised. The
`Limit` cause was unreachable at first because the model had only two
continuation tokens. The page limit can only be hit by a third distinct token,
so the token set was widened to `{A, B, C}`. This was a modelling fix, not a
code finding.

## Findings

No invariant or temporal property is violated under the modelled behaviour, so
no real violation of the Rust code was found. Observations, none of which is a
correctness bug as far as the model shows:

1. **Spurious work hint after a repeated-token terminal (benign).** On a
   repeated token, the store terminates the scope, but
   `Paged::committed(summary, next=None, done=false, children=false)` at
   `page.rs:38` still computes `work_available = true`, because `done` is
   false and `next` is None. The hint calls `activity.page_committed()`
   (`draining/parallel/activity.rs:28-30`), which only notifies idle sibling
   workers. Each woken worker re-checks the queue and finds nothing, so this is
   one extra wake-up, not a livelock. The spec does not model the hint.

2. **Repeated-token detection is over the merged request, not each token.**
   The digest is taken over the full merged request record (`tokens.rs:21-22`,
   `cursor.rs:68`). For a multi-token tuple where one token cycles but another
   keeps changing, the digest never repeats and the scope runs until
   `max_pages` (bounded, so it still terminates). The model uses one token, so
   this case is not checked. It is a property of the design, not a defect.

3. **Fresh ignores a pending sweep without marking it (unverified).**
   `ResumeMode::Fresh` skips `discover_active_sweep_for` (`fleet.rs:59-60`) and
   creates a new manifest. Whatever the store does with the old pending sweep
   is not in this page state machine. In the in-memory store there is a single
   active sweep (`memory_sweep/store.rs:140-146`), so it is simply replaced.
   The Postgres behaviour was not checked. Worth confirming that a Fresh run
   cannot leave orphaned pending work that a later `IfPresent` would resume.

4. **Two different rules for absence mid-pagination.** An `Absent` error with a
   committed prefix becomes `Partial` (`settlement.rs:50-57`), but an
   `EndpointAbsent` error becomes `Unobserved` (`settlement.rs:24-26`). Both
   are non-Complete, so neither claims false completeness. The difference is
   stated in the code only for `Absent`. Noted, not flagged as a bug.

## Simplifications

- Single scope, single lease at a time. Lease expiry, `StaleLease` and the
  keep-lease fast path (`commit_page_keeping`, `page.rs:528-533`) are not
  modelled. A lost lease is treated as the commit never happening.
- Rows are 0 or 1 per page. `skipped_child_requests`, child work, tag endpoints,
  and resource emissions are not modelled.
- Tokens are abstract: `A`, `B`, `C`, plus `NONE` (absent or empty string). The
  digest is the token itself. Single-token tuples only; the optional-token and
  all-optional rules are covered only by the `NONE` branch.
- Responses are abstract: truncated flag in {TRUE, FALSE, BAD} (or NA when the
  plan has no truncated path), token in {NONE, A, B, C}, and one error kind
  from {Denied, EndpointAbsent, Absent, Unsupported, Other}.
- `MAX_TOKEN_RECORD` byte-size partial, the cursor byte bound, and the
  `EndpointAbsent` known-absence skip (`page.rs:145-156`) are not modelled.
- The region-unavailable finalize (`page.rs:117-124`) and the account-mismatch
  failure (`page.rs:93-98`) are omitted.
- `ResumeMode` is chosen nondeterministically at Init, with a pending sweep
  either present or absent. Resumed scopes may start from a checkpoint with one
  committed page.
- The keep-lease and StaleLease paths treat a stale commit as a no-op only by
  omission.
