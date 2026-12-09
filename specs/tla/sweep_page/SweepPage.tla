---------------------------- MODULE SweepPage ----------------------------
(*****************************************************************************)
(* One account-region-operation scope's page sequence in the sweep executor. *)
(*                                                                           *)
(* Source (crates/sweep/src/execution/...):                                  *)
(*  - page.rs:82-98    stage_page: cancel check, account check               *)
(*  - page.rs:102-115  stage_lease: preflight (lookup, decode) -> Failure    *)
(*  - page.rs:126-131  cursor.partial or pages >= max_pages -> Finalize      *)
(*  - page.rs:157-166  API call error -> Failure (output_shape)              *)
(*  - page.rs:365-395  stage_response -> assembly::prepare                   *)
(*  - assembly.rs:34-36, 49; page.rs:416  checkpoints after a response:      *)
(*    cancelled -> Failure(Cancelled) -> release (no commit)                 *)
(*  - page.rs:410-450  stage_parts: checkpoint cancel, done = next.is_none() *)
(*  - page.rs:452-475  commit_stage: Commit / Finalize / Failure dispatch    *)
(*  - page.rs:496-521  commit_page: store commit, StaleLease -> no-op        *)
(*  - page.rs:537-560  report_commit: repeated -> Partial, done -> Complete   *)
(*  - page/cursor.rs:62-80          Cursor::advance: pages+1, partial=limit   *)
(*  - page/cursor/tokens.rs:56-66   truncated flag (missing/non-bool -> err)  *)
(*  - page/cursor/tokens.rs:3-23    request_record: None when not continued   *)
(*  - page/cursor/tokens.rs:38-54   validate_tuple (required-token rule)      *)
(*  - page/settlement.rs:3-48       finish_error mapping                      *)
(*  - page/settlement.rs:50-57      absence_outcome                           *)
(*  - page/settlement.rs:20-23      Cancelled -> release lease                *)
(*  - engine/.../postgres/commit/queue.rs:10 (ADVANCE SQL), 12-33 (advance):  *)
(*    repeated digest = digest already in work_tokens; repeated or done      *)
(*    -> terminal                                                            *)
(*  - engine/.../memory_queue.rs:242-319          advance (same semantics)    *)
(*  - sweep/src/execution/shared.rs:36-44          ResumeMode                *)
(*  - sweep/src/execution/collection/fleet.rs:59-76  resume decision         *)
(*                                                                           *)
(* Abstractions: rows is 0/1 per page; skipped_child_requests, children,    *)
(* the EndpointAbsent known-absence skip, the MAX_TOKEN_RECORD byte limit,  *)
(* lease expiry / StaleLease and the keep-lease fast path are not modelled. *)
(*****************************************************************************)
EXTENDS Naturals

CONSTANTS
  MaxPages,           \* max_pages (cursor page limit), >= 1
  HasTruncatedPath    \* plan.truncated_path present?

ASSUME MaxPages \in Nat /\ MaxPages >= 1
ASSUME HasTruncatedPath \in BOOLEAN

VARIABLES
  scope,         \* "NotStarted" | "Pending" | "Finished" | "Released"
  cursor,        \* durable checkpoint: [pages, partial, token]
  history,       \* store digest history (work_tokens): continuation tokens seen
  stage,         \* staged PageStage, consumed by the next commit/finish step
  cancelled,     \* executor cancellation flag
  outcome,       \* stored scope outcome
  cause,         \* ghost: why the scope ended
  finishes,      \* ghost: number of store finish_scope effects on this scope
  rowsReported,  \* sum of rows reported by committed pages
  pagesCommitted,
  mode,          \* ResumeMode (fixed at Init)
  pendingAtStart,
  resumeOutcome  \* "Created" | "Resumed" | "Error" (fixed at Init)

constVars == <<mode, pendingAtStart, resumeOutcome>>
vars == <<scope, cursor, history, stage, cancelled, outcome, cause, finishes,
          rowsReported, pagesCommitted, mode, pendingAtStart, resumeOutcome>>

(*****************************************************************************)
(* Domains                                                                   *)
(*****************************************************************************)
Toks       == {"A", "B", "C"}            \* continuation tokens (repeats possible)
TokVals    == {"NONE"} \cup Toks         \* "NONE" = absent or empty string
ErrKinds   == {"Denied", "Prerequisite", "EndpointAbsent", "Absent", "Unsupported", "Other"}
Outcomes   == {"None", "Complete", "Partial", "Failed", "Inaccessible",
               "Unsupported", "Unobserved"}
Causes     == {"None", "Done", "Repeated", "Limit", "AbsentEmpty",
               "AbsentPrefix", "Error"}
StageKinds == {"none", "Commit", "Finalize", "Failure", "Cancel"}
TruncVals  == IF HasTruncatedPath THEN {"TRUE", "FALSE", "BAD"} ELSE {"NA"}
Modes      == {"Fresh", "IfPresent", "Required"}

\* Responder: any AWS response (page or error) the API may return.
Responses ==
  {[kind |-> "ok", trunc |-> t, tok |-> k, rows |-> r, err |-> "none"]
     : t \in TruncVals, k \in TokVals, r \in {0, 1}}
  \cup
  {[kind |-> "err", trunc |-> "NA", tok |-> "NONE", rows |-> 0, err |-> e]
     : e \in ErrKinds}

MkStage(kind, done, digest, npages, npartial, rows, oc, cz) ==
  [kind |-> kind, done |-> done, digest |-> digest, npages |-> npages,
   npartial |-> npartial, rows |-> rows, outcome |-> oc, cause |-> cz]

NoStage == MkStage("none", FALSE, "NONE", 0, FALSE, 0, "None", "None")

FailStage(o, c) == MkStage("Failure", FALSE, "NONE", 0, FALSE, 0, o, c)

\* Commit with no continuation (done = next.is_none()), page.rs:435-438.
DoneStage(rows) ==
  MkStage("Commit", TRUE, "NONE", cursor.pages, cursor.partial, rows, "None", "None")

\* Commit with continuation; Cursor::advance (cursor.rs:62-80).
ContStage(k, rows) ==
  MkStage("Commit", FALSE, k, cursor.pages + 1,
          (cursor.pages + 1 >= MaxPages), rows, "None", "None")

\* finish_error mapping (settlement.rs:9-34), absence_outcome (settlement.rs:50-57).
ErrStage(e) ==
  IF e = "Absent" THEN
    (IF cursor.pages > 0 THEN FailStage("Partial", "AbsentPrefix")
                         ELSE FailStage("Complete", "AbsentEmpty"))
  ELSE IF e = "EndpointAbsent" THEN FailStage("Unobserved", "Error")
  ELSE IF e \in {"Denied", "Prerequisite"} THEN FailStage("Inaccessible", "Error")
  ELSE IF e = "Unsupported"    THEN FailStage("Unsupported", "Error")
  ELSE FailStage("Failed", "Error")

\* Assembly / cursor decision for one response (tokens.rs:56-66 truncated flag,
\* tokens.rs:3-23 request_record, tokens.rs:38-54 required-token rule).
\* A successful response passes the checkpoint at assembly.rs:49 before any
\* parsing, so a cancel that arrived during the call wins (see CancelDuringCall).
Respond(r) ==
  IF r.kind = "err" THEN ErrStage(r.err)
  ELSE IF r.trunc = "BAD" THEN FailStage("Failed", "Error")
  ELSE IF r.trunc = "FALSE" THEN DoneStage(r.rows)
  ELSE IF r.tok = "NONE" THEN
    (IF r.trunc = "TRUE" THEN FailStage("Failed", "Error")   \* omitted continuation
                         ELSE DoneStage(r.rows))
  ELSE ContStage(r.tok, r.rows)

\* page.rs:87-92 cancel, then preflight (page.rs:107, cursor decode failure ->
\* Failed, no output_shape), then page.rs:126-131 limit, then the API call.
StageChoices ==
  IF cancelled THEN
    {MkStage("Cancel", FALSE, "NONE", cursor.pages, cursor.partial, 0, "None", "None")}
  ELSE
    {FailStage("Failed", "Error")} \cup
    (IF (cursor.partial) \/ (cursor.pages >= MaxPages) THEN
       {MkStage("Finalize", FALSE, "NONE", 0, FALSE, 0, "Partial", "Limit")}
     ELSE
       {Respond(r) : r \in Responses})

(*****************************************************************************)
(* ResumeMode decision, fleet.rs:59-76                                       *)
(*   Fresh: pending ignored, new sweep.                                      *)
(*   IfPresent: resume pending if any, else new.                             *)
(*   Required: resume pending, else error (no sweep created).                *)
(*****************************************************************************)
ResumeOutcome(m, p) ==
  IF m = "Fresh" THEN "Created"
  ELSE IF p THEN "Resumed"
  ELSE IF m = "IfPresent" THEN "Created"
  ELSE "Error"

FreshCursor == [pages |-> 0, partial |-> FALSE, token |-> "NONE"]
MidCursor   == [pages |-> 1, partial |-> (1 >= MaxPages), token |-> "A"]

\* A resumed scope may start from a checkpoint with one committed page whose
\* continuation token A is already recorded in the digest history.
InitialCheckpoints(ro) ==
  {<<FreshCursor, {}>>} \cup (IF ro = "Resumed" THEN {<<MidCursor, {"A"}>>} ELSE {})

(*****************************************************************************)
(* Actions                                                                   *)
(*****************************************************************************)
Init ==
  /\ mode \in Modes
  /\ pendingAtStart \in BOOLEAN
  /\ resumeOutcome = ResumeOutcome(mode, pendingAtStart)
  /\ scope = IF resumeOutcome = "Error" THEN "NotStarted" ELSE "Pending"
  /\ \E ch \in InitialCheckpoints(resumeOutcome) : cursor = ch[1] /\ history = ch[2]
  /\ stage = NoStage
  /\ cancelled = FALSE
  /\ outcome = "None"
  /\ cause = "None"
  /\ finishes = 0
  /\ rowsReported = 0
  /\ pagesCommitted = 0

\* Executor cancellation (any time while pending; one-shot), e.g. between
\* staging and commit. A commit already staged after its checkpoint still commits.
Cancel ==
  /\ scope = "Pending" /\ ~cancelled
  /\ cancelled' = TRUE
  /\ UNCHANGED <<scope, cursor, history, stage, outcome, cause, finishes,
                 rowsReported, pagesCommitted, constVars>>

\* Cancellation while the API call is in flight (lease started, not cancelled
\* at page.rs:87). A call that errors takes its error path; a call that returns
\* a response hits the checkpoint at assembly.rs:49 (and page.rs:416) and becomes
\* Failure(Cancelled) -> release. Only reachable on the call path (not the
\* limit path, which makes no call).
CancelDuringCall ==
  /\ scope = "Pending" /\ stage.kind = "none" /\ ~cancelled
  /\ ~((cursor.partial) \/ (cursor.pages >= MaxPages))
  /\ cancelled' = TRUE
  /\ stage' \in {MkStage("Cancel", FALSE, "NONE", cursor.pages, cursor.partial, 0, "None", "None")}
                \cup {ErrStage(e) : e \in ErrKinds}
  /\ UNCHANGED <<scope, cursor, history, outcome, cause, finishes,
                 rowsReported, pagesCommitted, constVars>>

\* stage_page / stage_lease: one lease yields exactly one PageStage (page.rs:82-166).
StageLease ==
  /\ scope = "Pending"
  /\ stage.kind = "none"
  /\ stage' \in StageChoices
  /\ UNCHANGED <<scope, cursor, history, cancelled, outcome, cause, finishes,
                 rowsReported, pagesCommitted, constVars>>

\* PageStage::Commit -> store commit (page.rs:496-521) with the store's advance
\* (queue.rs ADVANCE / memory_queue.rs advance).
CommitStage ==
  /\ scope = "Pending" /\ stage.kind = "Commit"
  /\ pagesCommitted' = pagesCommitted + 1
  /\ rowsReported' = rowsReported + stage.rows
  /\ stage' = NoStage
  /\ IF stage.done THEN
       /\ scope' = "Finished" /\ outcome' = "Complete" /\ cause' = "Done"
       /\ finishes' = finishes + 1
       /\ UNCHANGED <<cursor, history, cancelled>>
     ELSE IF stage.digest \in history THEN
       /\ scope' = "Finished" /\ outcome' = "Partial" /\ cause' = "Repeated"
       /\ finishes' = finishes + 1
       /\ UNCHANGED <<cursor, history, cancelled>>
     ELSE
       /\ history' = history \cup {stage.digest}
       /\ cursor' = [pages |-> stage.npages, partial |-> stage.npartial,
                     token |-> stage.digest]
       /\ UNCHANGED <<scope, outcome, cause, finishes, cancelled>>
  /\ UNCHANGED constVars

FinishWith(o, c) ==
  /\ scope' = "Finished" /\ outcome' = o /\ cause' = c
  /\ finishes' = finishes + 1

\* PageStage::Finalize -> settled(finalize(...)) (page.rs:467-469).
FinalizeStage ==
  /\ scope = "Pending" /\ stage.kind = "Finalize"
  /\ FinishWith(stage.outcome, stage.cause)
  /\ stage' = NoStage
  /\ UNCHANGED <<cursor, history, cancelled, rowsReported, pagesCommitted, constVars>>

\* PageStage::Failure -> finish_error (page.rs:470-473, settlement.rs:3-48).
FailureStage ==
  /\ scope = "Pending" /\ stage.kind = "Failure"
  /\ FinishWith(stage.outcome, stage.cause)
  /\ stage' = NoStage
  /\ UNCHANGED <<cursor, history, cancelled, rowsReported, pagesCommitted, constVars>>

\* Cancelled error -> release(store, lease); error returned (settlement.rs:20-23).
ReleaseStage ==
  /\ scope = "Pending" /\ stage.kind = "Cancel"
  /\ scope' = "Released"
  /\ stage' = NoStage
  /\ UNCHANGED <<cursor, history, cancelled, outcome, cause, finishes,
                 rowsReported, pagesCommitted, constVars>>

Progress == StageLease \/ CommitStage \/ FinalizeStage \/ FailureStage \/ ReleaseStage

Halted ==
  /\ scope \in {"NotStarted", "Finished", "Released"}
  /\ UNCHANGED vars

Next == Progress \/ Cancel \/ CancelDuringCall \/ Halted

Spec == Init /\ [][Next]_vars /\ WF_vars(Progress)

(*****************************************************************************)
(* Invariants                                                                *)
(*****************************************************************************)
TypeOK ==
  /\ scope \in {"NotStarted", "Pending", "Finished", "Released"}
  /\ cursor \in [pages : 0..MaxPages, partial : BOOLEAN, token : TokVals]
  /\ history \subseteq Toks
  /\ stage \in [kind : StageKinds, done : BOOLEAN, digest : TokVals,
                npages : 0..MaxPages, npartial : BOOLEAN, rows : {0, 1},
                outcome : Outcomes, cause : Causes]
  /\ cancelled \in BOOLEAN
  /\ outcome \in Outcomes
  /\ cause \in Causes
  /\ finishes \in 0..2
  /\ rowsReported \in Nat
  /\ pagesCommitted \in Nat

\* Finalize happens at most once per scope (the store effect).
FinalizeOnce == finishes <= 1

\* Lifecycle coherence between scope state, finish effect and outcome.
ScopeCoherent ==
  /\ (scope = "Finished") => (finishes = 1 /\ outcome \in Outcomes \ {"None"})
  /\ (scope \in {"Pending", "Released", "NotStarted"}) => (finishes = 0 /\ outcome = "None")
  /\ (scope = "NotStarted") => (stage.kind = "none" /\ pagesCommitted = 0)

\* Cursor: page count bounded, partial exactly when the limit is reached.
CursorBounded ==
  /\ cursor.pages <= MaxPages
  /\ cursor.partial = (cursor.pages >= MaxPages)

\* Every terminal cause maps to the outcome that finish_error / report_commit /
\* the cursor limit assign to it.
CauseMatchesOutcome ==
  /\ (cause = "Done") => (outcome = "Complete")
  /\ (cause = "Repeated") => (outcome = "Partial")
  /\ (cause = "Limit") => (outcome = "Partial" /\ cursor.pages = MaxPages)
  /\ (cause = "AbsentEmpty") => (outcome = "Complete")
  /\ (cause = "AbsentPrefix") => (outcome = "Partial")
  /\ (cause = "Error") => (outcome \in {"Failed", "Inaccessible", "Unsupported", "Unobserved"})

\* Rows are only reported by committed pages (each contributes at most 1 here).
RowCountsConsistent == rowsReported <= pagesCommitted

\* ResumeMode: restates fleet.rs:59-76 and checks the resulting scope.
ResumeConsistent ==
  /\ (mode = "Fresh") => (resumeOutcome = "Created")
  /\ (mode # "Fresh" /\ pendingAtStart) => (resumeOutcome = "Resumed")
  /\ (mode = "Required" /\ ~pendingAtStart) => (resumeOutcome = "Error")
  /\ (resumeOutcome = "Error") => (scope = "NotStarted")
  /\ (resumeOutcome # "Error") => (scope \in {"Pending", "Finished", "Released"})

(*****************************************************************************)
(* Temporal properties                                                       *)
(*****************************************************************************)
\* A Failure is never followed by a Commit.
FailureNeverCommits ==
  [][(stage.kind = "Failure") => (stage'.kind # "Commit")]_vars

\* Finished is absorbing (no second finish, no re-open).
FinishedAbsorbing ==
  [][(scope = "Finished") => (scope' = "Finished")]_vars

\* Pagination always ends: the scope reaches a terminal state.
Termination == <>(scope \in {"Finished", "Released", "NotStarted"})

=============================================================================
