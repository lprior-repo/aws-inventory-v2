---------------------------- MODULE SweepPage ----------------------------
EXTENDS Naturals

CONSTANTS
  MaxPages,
  HasTruncatedPath

ASSUME MaxPages \in Nat /\ MaxPages >= 1
ASSUME HasTruncatedPath \in BOOLEAN

VARIABLES
  scope,
  cursor,
  history,
  stage,
  cancelled,
  outcome,
  cause,
  finishes,
  rowsReported,
  pagesCommitted,
  mode,
  pendingAtStart,
  resumeOutcome

constVars == <<mode, pendingAtStart, resumeOutcome>>
vars == <<scope, cursor, history, stage, cancelled, outcome, cause, finishes,
          rowsReported, pagesCommitted, mode, pendingAtStart, resumeOutcome>>

Toks       == {"A", "B", "C"}
TokVals    == {"NONE"} \cup Toks
ErrKinds   == {"Denied", "Prerequisite", "EndpointAbsent", "Absent", "Unsupported", "Other"}
Outcomes   == {"None", "Complete", "Partial", "Failed", "Inaccessible",
               "Unsupported", "Unobserved"}
Causes     == {"None", "Done", "Repeated", "Limit", "AbsentEmpty",
               "AbsentPrefix", "Error"}
StageKinds == {"none", "Commit", "Finalize", "Failure", "Cancel"}
TruncVals  == IF HasTruncatedPath THEN {"TRUE", "FALSE", "BAD"} ELSE {"NA"}
Modes      == {"Fresh", "IfPresent", "Required"}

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

DoneStage(rows) ==
  MkStage("Commit", TRUE, "NONE", cursor.pages, cursor.partial, rows, "None", "None")

ContStage(k, rows) ==
  MkStage("Commit", FALSE, k, cursor.pages + 1,
          (cursor.pages + 1 >= MaxPages), rows, "None", "None")

ErrStage(e) ==
  IF e = "Absent" THEN
    (IF cursor.pages > 0 THEN FailStage("Partial", "AbsentPrefix")
                         ELSE FailStage("Complete", "AbsentEmpty"))
  ELSE IF e = "EndpointAbsent" THEN FailStage("Unobserved", "Error")
  ELSE IF e \in {"Denied", "Prerequisite"} THEN FailStage("Inaccessible", "Error")
  ELSE IF e = "Unsupported"    THEN FailStage("Unsupported", "Error")
  ELSE FailStage("Failed", "Error")

Respond(r) ==
  IF r.kind = "err" THEN ErrStage(r.err)
  ELSE IF r.trunc = "BAD" THEN FailStage("Failed", "Error")
  ELSE IF r.trunc = "FALSE" THEN DoneStage(r.rows)
  ELSE IF r.tok = "NONE" THEN
    (IF r.trunc = "TRUE" THEN FailStage("Failed", "Error")
                         ELSE DoneStage(r.rows))
  ELSE ContStage(r.tok, r.rows)

StageChoices ==
  IF cancelled THEN
    {MkStage("Cancel", FALSE, "NONE", cursor.pages, cursor.partial, 0, "None", "None")}
  ELSE
    {FailStage("Failed", "Error")} \cup
    (IF (cursor.partial) \/ (cursor.pages >= MaxPages) THEN
       {MkStage("Finalize", FALSE, "NONE", 0, FALSE, 0, "Partial", "Limit")}
     ELSE
       {Respond(r) : r \in Responses})

ResumeOutcome(m, p) ==
  IF m = "Fresh" THEN "Created"
  ELSE IF p THEN "Resumed"
  ELSE IF m = "IfPresent" THEN "Created"
  ELSE "Error"

FreshCursor == [pages |-> 0, partial |-> FALSE, token |-> "NONE"]
MidCursor   == [pages |-> 1, partial |-> (1 >= MaxPages), token |-> "A"]

InitialCheckpoints(ro) ==
  {<<FreshCursor, {}>>} \cup (IF ro = "Resumed" THEN {<<MidCursor, {"A"}>>} ELSE {})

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

Cancel ==
  /\ scope = "Pending" /\ ~cancelled
  /\ cancelled' = TRUE
  /\ UNCHANGED <<scope, cursor, history, stage, outcome, cause, finishes,
                 rowsReported, pagesCommitted, constVars>>

CancelDuringCall ==
  /\ scope = "Pending" /\ stage.kind = "none" /\ ~cancelled
  /\ ~((cursor.partial) \/ (cursor.pages >= MaxPages))
  /\ cancelled' = TRUE
  /\ stage' \in {MkStage("Cancel", FALSE, "NONE", cursor.pages, cursor.partial, 0, "None", "None")}
                \cup {ErrStage(e) : e \in ErrKinds}
  /\ UNCHANGED <<scope, cursor, history, outcome, cause, finishes,
                 rowsReported, pagesCommitted, constVars>>

StageLease ==
  /\ scope = "Pending"
  /\ stage.kind = "none"
  /\ stage' \in StageChoices
  /\ UNCHANGED <<scope, cursor, history, cancelled, outcome, cause, finishes,
                 rowsReported, pagesCommitted, constVars>>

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

FinalizeStage ==
  /\ scope = "Pending" /\ stage.kind = "Finalize"
  /\ FinishWith(stage.outcome, stage.cause)
  /\ stage' = NoStage
  /\ UNCHANGED <<cursor, history, cancelled, rowsReported, pagesCommitted, constVars>>

FailureStage ==
  /\ scope = "Pending" /\ stage.kind = "Failure"
  /\ FinishWith(stage.outcome, stage.cause)
  /\ stage' = NoStage
  /\ UNCHANGED <<cursor, history, cancelled, rowsReported, pagesCommitted, constVars>>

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

FinalizeOnce == finishes <= 1

ScopeCoherent ==
  /\ (scope = "Finished") => (finishes = 1 /\ outcome \in Outcomes \ {"None"})
  /\ (scope \in {"Pending", "Released", "NotStarted"}) => (finishes = 0 /\ outcome = "None")
  /\ (scope = "NotStarted") => (stage.kind = "none" /\ pagesCommitted = 0)

CursorBounded ==
  /\ cursor.pages <= MaxPages
  /\ cursor.partial = (cursor.pages >= MaxPages)

CauseMatchesOutcome ==
  /\ (cause = "Done") => (outcome = "Complete")
  /\ (cause = "Repeated") => (outcome = "Partial")
  /\ (cause = "Limit") => (outcome = "Partial" /\ cursor.pages = MaxPages)
  /\ (cause = "AbsentEmpty") => (outcome = "Complete")
  /\ (cause = "AbsentPrefix") => (outcome = "Partial")
  /\ (cause = "Error") => (outcome \in {"Failed", "Inaccessible", "Unsupported", "Unobserved"})

RowCountsConsistent == rowsReported <= pagesCommitted

ResumeConsistent ==
  /\ (mode = "Fresh") => (resumeOutcome = "Created")
  /\ (mode # "Fresh" /\ pendingAtStart) => (resumeOutcome = "Resumed")
  /\ (mode = "Required" /\ ~pendingAtStart) => (resumeOutcome = "Error")
  /\ (resumeOutcome = "Error") => (scope = "NotStarted")
  /\ (resumeOutcome # "Error") => (scope \in {"Pending", "Finished", "Released"})

FailureNeverCommits ==
  [][(stage.kind = "Failure") => (stage'.kind # "Commit")]_vars

FinishedAbsorbing ==
  [][(scope = "Finished") => (scope' = "Finished")]_vars

Termination == <>(scope \in {"Finished", "Released", "NotStarted"})

=============================================================================
