---------------------------- MODULE AssessmentAiq09 ----------------------------
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS MaxRows, MaxBytes, MaxSteps, AllowedMethods, HostileMethod, SampleEvidence, None
ASSUME MaxRows > 0
ASSUME MaxBytes > 0
ASSUME Cardinality(AllowedMethods) = 4
ASSUME HostileMethod \notin AllowedMethods
ASSUME SampleEvidence \notin {None}

VARIABLES method, status, evidence, dispatches, dispatchAtReject, opened, openedAtReject,
          closed, rejectedSeen, recovered, adverseAfterSuccess, successfulReply, steps, rows, bytes
vars == <<method, status, evidence, dispatches, dispatchAtReject, opened, openedAtReject,
          closed, rejectedSeen, recovered, adverseAfterSuccess, successfulReply, steps, rows, bytes>>

Init ==
    /\ method = None
    /\ status = "idle"
    /\ evidence = <<>>
    /\ dispatches = 0
    /\ dispatchAtReject = 0
    /\ opened = FALSE
    /\ openedAtReject = FALSE
    /\ closed = FALSE
    /\ rejectedSeen = FALSE
    /\ recovered = FALSE
    /\ adverseAfterSuccess = FALSE
    /\ successfulReply = FALSE
    /\ steps = 0
    /\ rows = 0
    /\ bytes = 0

ReceiveAllowed ==
    /\ status \in {"idle", "complete", "rejected", "cancelled"}
    /\ steps < MaxSteps
    /\ method' \in AllowedMethods
    /\ status' = "authorized"
    /\ evidence' = <<>>
    /\ opened' = FALSE
    /\ closed' = FALSE
    /\ rows' = 0
    /\ bytes' = 0
    /\ steps' = steps + 1
    /\ recovered' = (recovered \/ rejectedSeen)
    /\ successfulReply' = FALSE
    /\ UNCHANGED <<dispatches, dispatchAtReject, openedAtReject, rejectedSeen, adverseAfterSuccess>>

DispatchTool ==
    /\ status = "authorized"
    /\ method \in AllowedMethods
    /\ steps < MaxSteps
    /\ dispatches' = dispatches + 1
    /\ opened' = TRUE
    /\ closed' = FALSE
    /\ status' = "reading"
    /\ steps' = steps + 1
    /\ UNCHANGED <<method, evidence, dispatchAtReject, openedAtReject,
                   rejectedSeen, recovered, adverseAfterSuccess, successfulReply, rows, bytes>>

ReadBoundedEvidence ==
    /\ status = "reading"
    /\ rows < MaxRows
    /\ bytes < MaxBytes
    /\ steps < MaxSteps
    /\ evidence' = Append(evidence, <<SampleEvidence, dispatches>>)
    /\ rows' = rows + 1
    /\ bytes' = bytes + 1
    /\ status' = "complete"
    /\ opened' = FALSE
    /\ closed' = TRUE
    /\ successfulReply' = TRUE
    /\ steps' = steps + 1
    /\ UNCHANGED <<method, dispatches, dispatchAtReject, openedAtReject,
                   rejectedSeen, recovered, adverseAfterSuccess>>

RejectHostile ==
    /\ status \in {"idle", "complete", "rejected", "cancelled"}
    /\ steps < MaxSteps
    /\ method' = HostileMethod
    /\ status' = "rejected"
    /\ evidence' = <<>>
    /\ dispatchAtReject' = dispatches
    /\ openedAtReject' = opened
    /\ opened' = FALSE
    /\ closed' = TRUE
    /\ rejectedSeen' = TRUE
    /\ adverseAfterSuccess' = (adverseAfterSuccess \/ status = "complete")
    /\ successfulReply' = FALSE
    /\ steps' = steps + 1
    /\ UNCHANGED <<dispatches, recovered, rows, bytes>>

CancelRead ==
    /\ status = "reading"
    /\ steps < MaxSteps
    /\ status' = "cancelled"
    /\ evidence' = <<>>
    /\ opened' = FALSE
    /\ closed' = TRUE
    /\ successfulReply' = FALSE
    /\ steps' = steps + 1
    /\ UNCHANGED <<method, dispatches, dispatchAtReject, openedAtReject,
                   rejectedSeen, recovered, adverseAfterSuccess, rows, bytes>>

Finish ==
    /\ status \in {"complete", "rejected", "cancelled"}
    /\ steps < MaxSteps
    /\ status' = "idle"
    /\ method' = None
    /\ successfulReply' = FALSE
    /\ evidence' = <<>>
    /\ opened' = FALSE
    /\ closed' = FALSE
    /\ steps' = steps + 1
    /\ UNCHANGED <<dispatches, dispatchAtReject, openedAtReject, rejectedSeen, recovered,
                   adverseAfterSuccess, rows, bytes>>

Finished == (steps = MaxSteps) /\ UNCHANGED vars
Next == ReceiveAllowed \/ DispatchTool \/ ReadBoundedEvidence \/ RejectHostile \/ CancelRead \/ Finish \/ Finished

TypeOK ==
    /\ method \in AllowedMethods \cup {HostileMethod, None}
    /\ status \in {"idle", "authorized", "reading", "complete", "rejected", "cancelled"}
    /\ evidence \in Seq({<<SampleEvidence, attempt>> : attempt \in 1..MaxSteps})
    /\ dispatches \in 0..MaxSteps
    /\ dispatchAtReject \in 0..MaxSteps
    /\ opened \in BOOLEAN
    /\ openedAtReject \in BOOLEAN
    /\ closed \in BOOLEAN
    /\ rejectedSeen \in BOOLEAN
    /\ recovered \in BOOLEAN
    /\ adverseAfterSuccess \in BOOLEAN
    /\ successfulReply \in BOOLEAN
    /\ steps \in 0..MaxSteps
    /\ rows \in 0..MaxRows
    /\ bytes \in 0..MaxBytes

AuthorizedOnlyDispatches == (status = "reading") => /\ method \in AllowedMethods /\ dispatches > 0
RejectedHasNoEffects == (status = "rejected") =>
    /\ evidence = <<>>
    /\ dispatches = dispatchAtReject
    /\ opened = openedAtReject
    /\ closed
UnauthorizedNeverDispatches == (status = "rejected") => dispatches = dispatchAtReject
AdverseLeavesNoSuccess == (status = "rejected") => ~successfulReply
CancelledClosesAndClears == (status = "cancelled") => /\ closed /\ evidence = <<>> /\ ~opened
NoStaleEvidence == (status \in {"rejected", "cancelled", "idle", "authorized", "reading"}) => evidence = <<>>
CancelledNeverRepliesWithSuccess == status = "cancelled" => ~successfulReply
CompleteHasBoundedEvidence == (status = "complete") => /\ evidence = <<<<SampleEvidence, dispatches>>>> /\ dispatches > 0 /\ rows <= MaxRows /\ bytes <= MaxBytes /\ closed /\ successfulReply
AdverseClearsPriorEvidence == (status = "rejected" /\ adverseAfterSuccess) => /\ evidence = <<>> /\ dispatches = dispatchAtReject
RecoveredUsesFreshEvidence == (status = "complete" /\ adverseAfterSuccess) => /\ recovered /\ evidence = <<<<SampleEvidence, dispatches>>>> /\ dispatches > dispatchAtReject /\ successfulReply

NotReachedHappy == ~(status = "complete" /\ evidence = <<<<SampleEvidence, 1>>>> /\ successfulReply)
NotReachedAdverse == ~(status = "rejected" /\ method = HostileMethod /\ adverseAfterSuccess /\ evidence = <<>> /\ dispatches = dispatchAtReject)
NotReachedBoundary == ~(status = "complete" /\ rows = MaxRows /\ bytes = MaxBytes)
NotReachedRecovery == ~(recovered /\ status = "complete" /\ method \in AllowedMethods /\ Len(evidence) > 0 /\ dispatches > dispatchAtReject)
NotReachedCancel == ~(status = "cancelled" /\ closed /\ evidence = <<>>)

Spec == Init /\ [][Next]_vars
=============================================================================
