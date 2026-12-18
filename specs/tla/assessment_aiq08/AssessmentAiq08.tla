---------------------------- MODULE AssessmentAiq08 ----------------------------
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS KnownIds, SampleId, UnknownId, NoneId, MaxCatalog, MaxSteps
ASSUME SampleId \in KnownIds
ASSUME UnknownId \notin KnownIds
ASSUME NoneId \notin KnownIds
ASSUME Cardinality(KnownIds) <= MaxCatalog

VARIABLES selected, status, rows, provenance, effectCount, effectAtReject, recovered, steps, loadedCount
vars == <<selected, status, rows, provenance, effectCount, effectAtReject, recovered, steps, loadedCount>>

Init ==
    /\ selected = NoneId
    /\ status = "idle"
    /\ rows = <<>>
    /\ provenance = "none"
    /\ effectCount = 0
    /\ effectAtReject = 0
    /\ recovered = FALSE
    /\ steps = 0
    /\ loadedCount = 0

LoadLocalCatalog ==
    /\ status = "idle"
    /\ steps < MaxSteps
    /\ loadedCount' = Cardinality(KnownIds)
    /\ status' = "listed"
    /\ steps' = steps + 1
    /\ UNCHANGED <<selected, rows, provenance, effectCount, effectAtReject, recovered>>

ListQueries ==
    /\ status = "idle"
    /\ steps < MaxSteps
    /\ status' = "listed"
    /\ steps' = steps + 1
    /\ UNCHANGED <<selected, rows, provenance, effectCount, effectAtReject, recovered, loadedCount>>

ResolveKnown ==
    /\ status \in {"idle", "listed", "shown", "complete", "rejected"}
    /\ steps < MaxSteps
    /\ selected' = SampleId
    /\ status' = "resolved"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ recovered' = (recovered \/ (status = "rejected"))
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, effectAtReject, loadedCount>>

ShowResolved ==
    /\ status = "resolved"
    /\ steps < MaxSteps
    /\ status' = "shown"
    /\ steps' = steps + 1
    /\ UNCHANGED <<selected, rows, provenance, effectCount, effectAtReject, recovered, loadedCount>>

ExecuteSample ==
    /\ status = "resolved"
    /\ selected = SampleId
    /\ steps < MaxSteps
    /\ status' = "complete"
    /\ rows' = <<"i-1", "i-2">>
    /\ provenance' = "revision-1:digest-7"
    /\ effectCount' = effectCount + 1
    /\ steps' = steps + 1
    /\ UNCHANGED <<selected, effectAtReject, recovered, loadedCount>>

RejectUnknown ==
    /\ status \in {"idle", "listed", "shown", "complete", "rejected"}
    /\ steps < MaxSteps
    /\ selected' = UnknownId
    /\ status' = "rejected"
    /\ rows' = <<>>
    /\ provenance' = "none"
    /\ effectAtReject' = effectCount
    /\ steps' = steps + 1
    /\ UNCHANGED <<effectCount, recovered, loadedCount>>

Finished ==
    \/ (steps = MaxSteps /\ UNCHANGED vars)
    \/ (status = "shown" /\ UNCHANGED vars)
    \/ (status = "rejected" /\ UNCHANGED vars)
    \/ (status = "complete" /\ UNCHANGED vars)
Next == LoadLocalCatalog \/ ListQueries \/ ResolveKnown \/ ShowResolved \/ ExecuteSample \/ RejectUnknown \/ Finished

TypeOK ==
    /\ selected \in KnownIds \cup {UnknownId, NoneId}
    /\ status \in {"idle", "listed", "resolved", "shown", "complete", "rejected"}
    /\ rows \in Seq({"i-1", "i-2"})
    /\ provenance \in {"none", "revision-1:digest-7"}
    /\ effectCount \in Nat
    /\ effectAtReject \in Nat
    /\ recovered \in BOOLEAN
    /\ steps \in 0..MaxSteps
    /\ loadedCount \in 0..MaxCatalog

UnknownHasNoPublication == (status = "rejected") =>
    /\ rows = <<>>
    /\ provenance = "none"
    /\ effectCount = effectAtReject
    /\ selected = UnknownId

CompleteHasObservedEvidence == (status = "complete") =>
    /\ selected = SampleId
    /\ rows = <<"i-1", "i-2">>
    /\ provenance = "revision-1:digest-7"
    /\ effectCount > 0

CatalogBounded == loadedCount <= MaxCatalog

NotReachedHappy == ~(status = "complete" /\ selected = SampleId /\ rows = <<"i-1", "i-2">>)
NotReachedUnknown == ~(status = "rejected" /\ selected = UnknownId /\ rows = <<>> /\ provenance = "none")
NotReachedRecovery == ~(recovered /\ status = "complete" /\ selected = SampleId /\ rows = <<"i-1", "i-2">>)
NotReachedBoundary == ~(loadedCount = MaxCatalog)

Spec == Init /\ [][Next]_vars
=============================================================================
