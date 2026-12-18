---- MODULE AssessmentAiq03 ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS MaxRows, MaxBytes, MaxWork, MaxAstNodes, MaxJoins, MaxCtes, InitialQuery, InitialCancel
ASSUME MaxRows \in Nat /\ MaxRows > 0 /\ MaxBytes \in Nat /\ MaxBytes > 0
ASSUME MaxWork \in Nat /\ MaxWork > 0 /\ MaxAstNodes \in Nat /\ MaxAstNodes > 0 /\ MaxJoins \in Nat
ASSUME MaxCtes \in Nat /\ MaxCtes > 0
ASSUME InitialQuery \in {"select", "delete", "external", "wide", "cte", "wide-cte"}
ASSUME InitialCancel \in BOOLEAN

Rows == {"r1", "r2", "r3"}
RowSet(s) == {s[i] : i \in 1..Len(s)}
Queries == {"select", "delete", "external", "wide", "cte", "wide-cte"}
Statuses == {"idle", "valid", "rejected", "running", "complete", "truncated", "cancelled"}
Reasons == {"none", "rows", "bytes", "work", "elapsed"}

CteCount(q) == IF q = "cte" THEN MaxCtes ELSE IF q = "wide-cte" THEN MaxCtes + 1 ELSE 0

VARIABLES query, status, astNodes, joins, matched, emitted, byteCount, work,
          reason, cancelRequested, cancelled, cancelledOnce, published, revision,
          effects, recoveryPending, failureRecoveryPending, recovered, recoveredFromFailure
vars == <<query, status, astNodes, joins, matched, emitted, byteCount, work,
          reason, cancelRequested, cancelled, cancelledOnce, published, revision,
          effects, recoveryPending, failureRecoveryPending, recovered, recoveredFromFailure>>

Init == /\ query = InitialQuery
        /\ status = "idle"
        /\ astNodes = 0
        /\ joins = 0
        /\ matched = {}
        /\ emitted = <<>>
        /\ byteCount = 0
        /\ work = 0
        /\ reason = "none"
        /\ cancelRequested = InitialCancel
        /\ cancelled = FALSE
        /\ cancelledOnce = FALSE
        /\ published = FALSE
        /\ revision = "rev-1"
        /\ effects = 0
        /\ recoveryPending = FALSE
        /\ failureRecoveryPending = FALSE
        /\ recovered = FALSE
        /\ recoveredFromFailure = FALSE

SetCancellationRequest(value) ==
    /\ cancelRequested # value
    /\ cancelRequested' = value
    /\ UNCHANGED <<query, status, astNodes, joins, matched, emitted, byteCount, work,
                    reason, cancelled, cancelledOnce, published, revision, effects,
                    recoveryPending, failureRecoveryPending, recovered, recoveredFromFailure>>

ValidateSelect ==
    /\ status = "idle" /\ query \in {"select", "cte"}
    /\ CteCount(query) <= MaxCtes
    /\ status' = "valid" /\ astNodes' = 3 /\ joins' = 1
    /\ UNCHANGED <<query, matched, emitted, byteCount, work, reason,
                    cancelRequested, cancelled, cancelledOnce, published,
                    revision, effects, recoveryPending, failureRecoveryPending,
                    recovered, recoveredFromFailure>>

RejectNonSelect ==
    /\ status = "idle" /\ query \in {"delete", "external"}
    /\ status' = "rejected" /\ astNodes' = 2 /\ joins' = 0
    /\ UNCHANGED <<query, matched, emitted, byteCount, work, reason,
                    cancelRequested, cancelled, cancelledOnce, published,
                    revision, effects, recoveryPending, failureRecoveryPending,
                    recovered, recoveredFromFailure>>

RejectOverAstBudget ==
    /\ status = "idle" /\ query = "wide" /\ astNodes = 0
    /\ status' = "rejected" /\ astNodes' = MaxAstNodes + 1 /\ joins' = 0
    /\ UNCHANGED <<query, matched, emitted, byteCount, work, reason,
                    cancelRequested, cancelled, cancelledOnce, published, revision, effects,
                    recoveryPending, failureRecoveryPending, recovered, recoveredFromFailure>>

RejectOverCteBudget ==
    /\ status = "idle" /\ query = "wide-cte" /\ CteCount(query) = MaxCtes + 1
    /\ status' = "rejected" /\ astNodes' = 3 /\ joins' = 0
    /\ effects' = 0
    /\ UNCHANGED <<query, matched, emitted, byteCount, work, reason,
                    cancelRequested, cancelled, cancelledOnce, published, revision,
                    recoveryPending, failureRecoveryPending, recovered, recoveredFromFailure>>

StartRead ==
    /\ status = "valid" /\ ~cancelRequested /\ status' = "running"
    /\ effects' = effects + 1
    /\ UNCHANGED <<query, astNodes, joins, matched, emitted, byteCount, work, reason,
                    cancelRequested, cancelled, cancelledOnce, published, revision,
                    recoveryPending, failureRecoveryPending, recovered, recoveredFromFailure>>

EvaluateRow(row) ==
    /\ status = "running" /\ ~cancelled /\ row \in Rows /\ ~(row \in RowSet(emitted))
    /\ Len(emitted) < MaxRows /\ byteCount < MaxBytes /\ work < MaxWork
    /\ matched' = matched \cup {row}
    /\ emitted' = Append(emitted, row)
    /\ byteCount' = byteCount + 1
    /\ work' = work + 1
    /\ UNCHANGED <<query, status, astNodes, joins, reason, cancelRequested,
                    cancelled, cancelledOnce, published, revision, effects,
                    recoveryPending, failureRecoveryPending, recovered, recoveredFromFailure>>

RejectWorkBudget ==
    /\ status = "running" /\ matched # Rows
    /\ (Len(emitted) + 1 > MaxRows \/ byteCount + 1 > MaxBytes \/ work >= MaxWork)
    /\ status' = "truncated" /\ published' = TRUE
    /\ reason' = IF work >= MaxWork THEN "work" ELSE IF Len(emitted) + 1 > MaxRows THEN "rows" ELSE "bytes"
    /\ UNCHANGED <<query, astNodes, joins, matched, emitted, byteCount, work,
                    cancelRequested, cancelled, cancelledOnce, revision, effects,
                    recoveryPending, failureRecoveryPending, recovered, recoveredFromFailure>>

PublishComplete ==
    /\ status = "running" /\ ~cancelled /\ matched = Rows
    /\ Len(emitted) <= MaxRows /\ byteCount <= MaxBytes
    /\ status' = "complete" /\ published' = TRUE
    /\ recovered' = (recovered \/ recoveryPending)
    /\ recoveredFromFailure' = (recoveredFromFailure \/ failureRecoveryPending)
    /\ recoveryPending' = FALSE /\ failureRecoveryPending' = FALSE
    /\ UNCHANGED <<query, astNodes, joins, matched, emitted, byteCount, work,
                    reason, cancelRequested, cancelled, cancelledOnce, revision, effects>>

CancelBeforeRead ==
    /\ status = "valid" /\ cancelRequested
    /\ status' = "cancelled" /\ cancelled' = TRUE /\ cancelledOnce' = TRUE
    /\ published' = FALSE /\ emitted' = <<>> /\ reason' = "none"
    /\ UNCHANGED <<query, astNodes, joins, matched, byteCount, work,
                    cancelRequested, revision, effects, recoveryPending,
                    failureRecoveryPending, recovered, recoveredFromFailure>>

CancelRead ==
    /\ status = "running" /\ cancelRequested
    /\ status' = "cancelled" /\ cancelled' = TRUE /\ cancelledOnce' = TRUE
    /\ published' = FALSE /\ emitted' = <<>> /\ reason' = "none"
    /\ UNCHANGED <<query, astNodes, joins, matched, byteCount, work,
                    cancelRequested, revision, effects, recoveryPending,
                    failureRecoveryPending, recovered, recoveredFromFailure>>

RecoverRead ==
    /\ status \in {"rejected", "truncated", "cancelled", "complete"}
    /\ ~recovered
    /\ query' = "select" /\ status' = "valid" /\ recoveryPending' = TRUE
    /\ failureRecoveryPending' = (failureRecoveryPending \/ (status = "rejected"))
    /\ astNodes' = 3 /\ joins' = 1 /\ matched' = {} /\ emitted' = <<>>
    /\ byteCount' = 0 /\ work' = 0 /\ reason' = "none"
    /\ cancelRequested' = FALSE /\ cancelled' = FALSE /\ published' = FALSE
    /\ revision' = "rev-1" /\ effects' = 0
    /\ UNCHANGED <<cancelledOnce, recovered, recoveredFromFailure>>

Next == ValidateSelect \/ RejectNonSelect \/ RejectOverAstBudget \/ RejectOverCteBudget \/ StartRead
        \/ \E row \in Rows : EvaluateRow(row)
        \/ RejectWorkBudget \/ PublishComplete \/ CancelBeforeRead \/ CancelRead \/ RecoverRead
        \/ SetCancellationRequest(TRUE) \/ SetCancellationRequest(FALSE)

TypeOK ==
    /\ query \in Queries /\ status \in Statuses
    /\ astNodes \in Nat /\ joins \in Nat /\ matched \subseteq Rows
    /\ emitted \in Seq(Rows) /\ byteCount \in Nat /\ work \in Nat
    /\ reason \in Reasons /\ cancelRequested \in BOOLEAN
    /\ cancelled \in BOOLEAN /\ cancelledOnce \in BOOLEAN /\ published \in BOOLEAN
    /\ revision = "rev-1" /\ effects \in 0..1
    /\ recoveryPending \in BOOLEAN /\ failureRecoveryPending \in BOOLEAN
    /\ recovered \in BOOLEAN /\ recoveredFromFailure \in BOOLEAN

RejectedHasNoReadEffect == status = "rejected" => effects = 0
CancelledHasNoPublication == status = "cancelled" => ~published /\ Len(emitted) = 0
PublishedIsBounded == published => Len(emitted) <= MaxRows /\ byteCount <= MaxBytes
CompleteMeansAllRows == status = "complete" => matched = Rows /\ reason = "none"
CompleteEmitsEveryRow == status = "complete" => RowSet(emitted) = Rows
TruncationIsExplicit == status = "truncated" => reason # "none"
AstJoinBounds == status = "valid" => astNodes <= MaxAstNodes /\ joins <= MaxJoins
CteBoundForRead == status \in {"valid", "running", "complete"} => CteCount(query) <= MaxCtes
CteRejectedBeforeRead == status = "rejected" /\ query = "wide-cte" => effects = 0
CteBudgetRejected == query = "wide-cte" /\ status = "rejected" /\ CteCount(query) = MaxCtes + 1
NotReachedHappy == status # "complete"
NotReachedFailure == status # "rejected"
NotReachedEdge == status # "truncated"
NotReachedFailureRecovery == ~recoveredFromFailure
NotReachedCancellationRecovery == ~(cancelledOnce /\ recovered)
NotReachedCteCompletion == ~(query = "cte" /\ status = "complete" /\ CteCount(query) = MaxCtes)
NotReachedCteBudgetReject == ~(query = "wide-cte" /\ status = "rejected" /\ CteCount(query) = MaxCtes + 1)

Spec == Init /\ [][Next]_vars
====
