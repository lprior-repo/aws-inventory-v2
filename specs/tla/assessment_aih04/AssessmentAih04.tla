---- MODULE AssessmentAih04 ----
EXTENDS FiniteSets, Naturals

CONSTANT StopAfter

EdgeForward == [from |-> "source", to |-> "target", relation |-> "attached-to", source |-> "Model"]
EdgeReverse == [from |-> "target", to |-> "source", relation |-> "attached-to", source |-> "Model"]
EdgeIdentity(edge) == <<edge.from, edge.to, edge.relation, edge.source>>
NoEdge == [from |-> "no-edge", to |-> "no-edge", relation |-> "no-edge", source |-> "no-edge"]
EdgeValues == {NoEdge, EdgeForward, EdgeReverse}
Phases == {"ready", "success", "adverse-ready", "adverse", "recovery-ready", "recovery", "repeat-ready", "repeated", "removal-ready", "removal", "partial-ready", "partial", "done"}
Results == {"none", "added", "removed", "uncertain-removal"}
StopCases == {"success", "adverse", "edge", "recovery", "repeat", "confirmed", "partial"}

VARIABLES phase, beforeEdges, afterEdges, unresolved, headComplete, result,
          resultEdge, reverseAdded, reverseBaseEdges, reverseHeadEdges,
          successResult, successResultEdge, recoveryResult, recoveryResultEdge,
          recoveryInputValid, basePresent, headPresent, candidatePreserved,
          successInputValid, successObserved, adverseObserved, adverseCandidatePreserved,
          recoveryObserved, confirmedRemovalObserved, partialObserved,
          repeatedObservation
vars == <<phase, beforeEdges, afterEdges, unresolved, headComplete, result,
          resultEdge, reverseAdded, reverseBaseEdges, reverseHeadEdges,
          successResult, successResultEdge, recoveryResult, recoveryResultEdge,
          recoveryInputValid, basePresent, headPresent, candidatePreserved,
          successInputValid, successObserved, adverseObserved, adverseCandidatePreserved,
          recoveryObserved, confirmedRemovalObserved, partialObserved,
          repeatedObservation>>

Init ==
    /\ StopAfter \in StopCases
    /\ phase = "ready"
    /\ beforeEdges = {}
    /\ afterEdges = {EdgeForward}
    /\ unresolved = FALSE
    /\ headComplete = TRUE
    /\ result = "none"
    /\ resultEdge = NoEdge
    /\ reverseAdded = FALSE
    /\ reverseBaseEdges = {}
    /\ reverseHeadEdges = {}
    /\ successResult = "none"
    /\ successResultEdge = NoEdge
    /\ recoveryResult = "none"
    /\ recoveryResultEdge = NoEdge
    /\ recoveryInputValid = FALSE
    /\ basePresent = FALSE
    /\ headPresent = FALSE
    /\ candidatePreserved = FALSE
    /\ successInputValid = FALSE
    /\ successObserved = FALSE
    /\ adverseObserved = FALSE
    /\ adverseCandidatePreserved = FALSE
    /\ recoveryObserved = FALSE
    /\ confirmedRemovalObserved = FALSE
    /\ partialObserved = FALSE
    /\ repeatedObservation = FALSE

CompareSuccess ==
    /\ phase = "ready"
    /\ result' = IF StopAfter = "success" THEN "added" ELSE "none"
    /\ resultEdge' = IF StopAfter = "success" THEN EdgeForward ELSE NoEdge
    /\ basePresent' = FALSE
    /\ headPresent' = (StopAfter = "success")
    /\ candidatePreserved' = FALSE
    /\ successInputValid' = (beforeEdges = {} /\ afterEdges = {EdgeForward})
    /\ successResult' = "added"
    /\ successResultEdge' = EdgeForward
    /\ successObserved' = TRUE
    /\ phase' = IF StopAfter = "success" THEN "done" ELSE "adverse-ready"
    /\ UNCHANGED <<beforeEdges, afterEdges, unresolved, headComplete, reverseAdded,
                    reverseBaseEdges, reverseHeadEdges, recoveryResult,
                    recoveryResultEdge, recoveryInputValid, adverseObserved,
                    adverseCandidatePreserved, recoveryObserved,
                    confirmedRemovalObserved, partialObserved, repeatedObservation>>

PrepareAdverse ==
    /\ phase = "adverse-ready"
    /\ successObserved
    /\ beforeEdges' = {EdgeForward}
    /\ afterEdges' = {EdgeReverse}
    /\ reverseAdded' = FALSE
    /\ unresolved' = TRUE
    /\ headComplete' = TRUE
    /\ result' = "none"
    /\ resultEdge' = NoEdge
    /\ basePresent' = FALSE
    /\ headPresent' = FALSE
    /\ candidatePreserved' = FALSE
    /\ adverseCandidatePreserved' = FALSE
    /\ phase' = "adverse"
    /\ UNCHANGED <<successInputValid, successResult, successResultEdge,
                    reverseBaseEdges, reverseHeadEdges, recoveryResult,
                    recoveryResultEdge, recoveryInputValid, successObserved,
                    adverseObserved, recoveryObserved,
                    confirmedRemovalObserved, partialObserved, repeatedObservation>>

CompareAdverse ==
    /\ phase = "adverse"
    /\ result' = IF StopAfter \in {"adverse", "edge"} THEN "uncertain-removal" ELSE "none"
    /\ resultEdge' = IF StopAfter \in {"adverse", "edge"} THEN EdgeForward ELSE NoEdge
    /\ basePresent' = (StopAfter \in {"adverse", "edge"})
    /\ headPresent' = FALSE
    /\ candidatePreserved' = unresolved
    /\ reverseAdded' = \E edge \in afterEdges :
        edge = EdgeReverse
        /\ ~\E oldEdge \in beforeEdges : EdgeIdentity(edge) = EdgeIdentity(oldEdge)
    /\ reverseBaseEdges' = beforeEdges
    /\ reverseHeadEdges' = afterEdges
    /\ adverseObserved' = TRUE
    /\ adverseCandidatePreserved' = unresolved
    /\ phase' = IF StopAfter \in {"adverse", "edge"} THEN "done" ELSE "recovery-ready"
    /\ UNCHANGED <<beforeEdges, afterEdges, unresolved, headComplete,
                    successInputValid, successResult, successResultEdge,
                    recoveryResult, recoveryResultEdge, recoveryInputValid,
                    successObserved, recoveryObserved,
                    confirmedRemovalObserved, partialObserved, repeatedObservation>>

PrepareRecovery ==
    /\ phase = "recovery-ready"
    /\ adverseObserved
    /\ beforeEdges' = {}
    /\ afterEdges' = {EdgeForward}
    /\ unresolved' = FALSE
    /\ headComplete' = TRUE
    /\ result' = "none"
    /\ resultEdge' = NoEdge
    /\ candidatePreserved' = FALSE
    /\ basePresent' = FALSE
    /\ headPresent' = FALSE
    /\ phase' = "recovery"
    /\ UNCHANGED <<reverseAdded, reverseBaseEdges, reverseHeadEdges,
                    successInputValid, successResult,
                    successResultEdge, recoveryResult, recoveryResultEdge,
                    recoveryInputValid, successObserved, adverseObserved,
                    adverseCandidatePreserved, recoveryObserved,
                    confirmedRemovalObserved, partialObserved, repeatedObservation>>

CompareRecovery ==
    /\ phase = "recovery"
    /\ result' = IF StopAfter = "recovery" THEN "added" ELSE "none"
    /\ resultEdge' = IF StopAfter = "recovery" THEN EdgeForward ELSE NoEdge
    /\ basePresent' = FALSE
    /\ headPresent' = (StopAfter = "recovery")
    /\ recoveryObserved' = TRUE
    /\ recoveryResult' = "added"
    /\ recoveryResultEdge' = EdgeForward
    /\ recoveryInputValid' = (beforeEdges = {} /\ afterEdges = {EdgeForward})
    /\ phase' = IF StopAfter = "recovery" THEN "done"
        ELSE IF StopAfter = "partial" THEN "partial-ready"
        ELSE IF StopAfter = "repeat" THEN "repeat-ready" ELSE "removal-ready"
    /\ UNCHANGED <<beforeEdges, afterEdges, unresolved, headComplete,
                    reverseAdded, reverseBaseEdges, reverseHeadEdges,
                    candidatePreserved, successInputValid, successResult,
                    successResultEdge, successObserved, adverseObserved,
                    adverseCandidatePreserved,
                    confirmedRemovalObserved, partialObserved, repeatedObservation>>

PrepareRepeat ==
    /\ phase = "repeat-ready"
    /\ recoveryObserved
    /\ beforeEdges' = afterEdges
    /\ afterEdges' = afterEdges
    /\ result' = "none"
    /\ resultEdge' = NoEdge
    /\ basePresent' = TRUE
    /\ headPresent' = TRUE
    /\ phase' = "repeated"
    /\ UNCHANGED <<unresolved, headComplete, reverseAdded, reverseBaseEdges,
                    reverseHeadEdges, successResult, successResultEdge,
                    recoveryResult, recoveryResultEdge, recoveryInputValid,
                    candidatePreserved, successInputValid, successObserved,
                    adverseObserved, adverseCandidatePreserved, recoveryObserved,
                    confirmedRemovalObserved, partialObserved, repeatedObservation>>

CompareRepeat ==
    /\ phase = "repeated"
    /\ beforeEdges = afterEdges
    /\ beforeEdges = {EdgeForward}
    /\ result' = "none"
    /\ resultEdge' = NoEdge
    /\ repeatedObservation' = TRUE
    /\ phase' = "done"
    /\ UNCHANGED <<beforeEdges, afterEdges, unresolved, headComplete,
                    reverseAdded, reverseBaseEdges, reverseHeadEdges,
                    successResult, successResultEdge, recoveryResult,
                    recoveryResultEdge, recoveryInputValid, basePresent,
                    headPresent, candidatePreserved, successInputValid,
                    successObserved, adverseObserved, adverseCandidatePreserved,
                    recoveryObserved, confirmedRemovalObserved, partialObserved>>

PrepareRemoval ==
    /\ phase = "removal-ready"
    /\ recoveryObserved
    /\ beforeEdges' = {EdgeForward}
    /\ afterEdges' = {}
    /\ unresolved' = FALSE
    /\ headComplete' = TRUE
    /\ result' = "none"
    /\ resultEdge' = NoEdge
    /\ basePresent' = FALSE
    /\ headPresent' = FALSE
    /\ phase' = "removal"
    /\ UNCHANGED <<candidatePreserved, reverseAdded, reverseBaseEdges,
                    reverseHeadEdges, successInputValid, successResult, successResultEdge,
                    recoveryResult,
                    recoveryResultEdge, recoveryInputValid, successObserved,
                    adverseObserved, adverseCandidatePreserved, recoveryObserved,
                    confirmedRemovalObserved, partialObserved, repeatedObservation>>

CompareRemoval ==
    /\ phase = "removal"
    /\ result' = IF StopAfter = "confirmed" THEN "removed" ELSE "none"
    /\ resultEdge' = IF StopAfter = "confirmed" THEN EdgeForward ELSE NoEdge
    /\ basePresent' = (StopAfter = "confirmed")
    /\ headPresent' = FALSE
    /\ confirmedRemovalObserved' = (StopAfter = "confirmed")
    /\ candidatePreserved' = FALSE
    /\ phase' = IF StopAfter = "confirmed" THEN "done" ELSE "partial-ready"
    /\ UNCHANGED <<beforeEdges, afterEdges, unresolved, headComplete,
                    reverseAdded, reverseBaseEdges, reverseHeadEdges,
                    successInputValid, successResult, successResultEdge,
                    recoveryResult, recoveryResultEdge, recoveryInputValid,
                    successObserved, adverseObserved, adverseCandidatePreserved,
                    recoveryObserved, partialObserved, repeatedObservation>>

PreparePartial ==
    /\ phase = "partial-ready"
    /\ recoveryObserved
    /\ beforeEdges' = {EdgeForward}
    /\ afterEdges' = {}
    /\ unresolved' = FALSE
    /\ headComplete' = FALSE
    /\ result' = "none"
    /\ resultEdge' = NoEdge
    /\ confirmedRemovalObserved' = FALSE
    /\ candidatePreserved' = FALSE
    /\ basePresent' = FALSE
    /\ headPresent' = FALSE
    /\ phase' = "partial"
    /\ UNCHANGED <<reverseAdded, reverseBaseEdges, reverseHeadEdges,
                    successResult, successResultEdge,
                    recoveryResult, recoveryResultEdge, recoveryInputValid,
                    successInputValid, successObserved, adverseObserved,
                    adverseCandidatePreserved, recoveryObserved, partialObserved, repeatedObservation>>

ComparePartial ==
    /\ phase = "partial"
    /\ result' = "uncertain-removal"
    /\ resultEdge' = EdgeForward
    /\ basePresent' = TRUE
    /\ headPresent' = FALSE
    /\ partialObserved' = TRUE
    /\ phase' = "done"
    /\ UNCHANGED <<beforeEdges, afterEdges, unresolved, headComplete,
                    reverseAdded, reverseBaseEdges, reverseHeadEdges,
                    candidatePreserved, successResult, successResultEdge,
                    recoveryResult, recoveryResultEdge, recoveryInputValid,
                    successInputValid, successObserved, adverseObserved,
                    adverseCandidatePreserved,
                    recoveryObserved, confirmedRemovalObserved, repeatedObservation>>

Finish ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == CompareSuccess \/ PrepareAdverse \/ CompareAdverse \/ PrepareRecovery
    \/ CompareRecovery \/ PrepareRepeat \/ CompareRepeat \/ PrepareRemoval
    \/ CompareRemoval \/ PreparePartial \/ ComparePartial \/ Finish
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ beforeEdges \subseteq EdgeValues
    /\ afterEdges \subseteq EdgeValues
    /\ unresolved \in BOOLEAN
    /\ headComplete \in BOOLEAN
    /\ result \in Results
    /\ resultEdge \in EdgeValues
    /\ basePresent \in BOOLEAN
    /\ headPresent \in BOOLEAN
    /\ candidatePreserved \in BOOLEAN
    /\ reverseAdded \in BOOLEAN
    /\ successInputValid \in BOOLEAN
    /\ successObserved \in BOOLEAN
    /\ adverseObserved \in BOOLEAN
    /\ adverseCandidatePreserved \in BOOLEAN
    /\ recoveryObserved \in BOOLEAN
    /\ confirmedRemovalObserved \in BOOLEAN
    /\ partialObserved \in BOOLEAN
    /\ repeatedObservation \in BOOLEAN
    /\ successResult \in Results
    /\ successResultEdge \in EdgeValues
    /\ recoveryResult \in Results
    /\ recoveryResultEdge \in EdgeValues
    /\ recoveryInputValid \in BOOLEAN

RepeatedObservationHasNoChange == repeatedObservation => phase = "done"
    /\ beforeEdges = afterEdges
    /\ result = "none" /\ resultEdge = NoEdge

ResultsMatchPresence ==
    result = "added" => ~basePresent /\ headPresent /\ resultEdge # NoEdge

ConfirmedRemovalNeedsHeadEvidence ==
    result = "removed" => basePresent /\ ~headPresent /\ headComplete /\ ~unresolved

UnresolvedAbsenceIsNotRemoval ==
    unresolved /\ result = "uncertain-removal" => resultEdge = EdgeForward
        /\ basePresent /\ ~headPresent /\ candidatePreserved

DirectionalAbsenceIsChange ==
    reverseAdded => EdgeReverse \in reverseHeadEdges
        /\ ~\E oldEdge \in reverseBaseEdges :
            EdgeIdentity(EdgeReverse) = EdgeIdentity(oldEdge)
        /\ adverseObserved /\ adverseCandidatePreserved

SuccessfulAdditionHasInput ==
    successObserved => successInputValid /\ successResult = "added"
        /\ successResultEdge = EdgeForward

AdverseAbsenceIsConservative ==
    adverseObserved => adverseCandidatePreserved


NoConfirmedRemovalWithUnresolvedCandidate ==
    result = "removed" => ~unresolved

PartialAbsenceIsNotRemoval ==
    ~headComplete /\ result = "uncertain-removal" => resultEdge = EdgeForward
        /\ basePresent /\ ~headPresent

ConfirmedRemovalHasEvidence ==
    confirmedRemovalObserved => result = "removed" /\ basePresent /\ ~headPresent
        /\ headComplete /\ ~unresolved

NoConfirmedRemovalWithPartialHead ==
    result = "removed" => headComplete

ReadyHasNoStaleResult ==
    phase \in {"adverse-ready", "recovery-ready", "removal-ready", "partial-ready"} =>
        result = "none" /\ resultEdge = NoEdge

NoResultOutsideWitness ==
    phase = "done" =>
        (StopAfter = "success" => result = "added" /\ headPresent)
        /\ (StopAfter = "adverse" => result = "uncertain-removal" /\ candidatePreserved)
        /\ (StopAfter = "edge" => result = "uncertain-removal" /\ candidatePreserved)
        /\ (StopAfter = "recovery" => result = "added" /\ headPresent)
        /\ (StopAfter = "confirmed" => result = "removed" /\ confirmedRemovalObserved)
        /\ (StopAfter = "partial" => result = "uncertain-removal" /\ ~headComplete)
        /\ (StopAfter = "repeat" => result = "none" /\ resultEdge = NoEdge)

RecoveryEqualsSuccessfulOutput ==
    recoveryObserved => successInputValid /\ recoveryInputValid
        /\ recoveryResult = successResult /\ recoveryResultEdge = successResultEdge
        /\ recoveryResult = "added" /\ recoveryResultEdge = EdgeForward

CompletionWitnesses ==
    phase = "done" =>
        successObserved
        /\ (StopAfter = "success" \/ adverseObserved)
        /\ (StopAfter \in {"success", "adverse", "edge"} \/ recoveryObserved)
        /\ (StopAfter # "confirmed" \/ confirmedRemovalObserved)
        /\ (StopAfter # "partial" \/ partialObserved)
        /\ (StopAfter # "partial" \/ (recoveryObserved /\ recoveryInputValid))
        /\ (StopAfter # "edge" \/ (reverseAdded /\ candidatePreserved))
        /\ (StopAfter # "repeat" \/ (repeatedObservation
            /\ beforeEdges = afterEdges /\ result = "none" /\ resultEdge = NoEdge))

WitnessHappy == successObserved => successInputValid /\ successResult = "added"
    /\ successResultEdge = EdgeForward

WitnessAdverse == adverseObserved => adverseCandidatePreserved

WitnessEdge == (phase = "done" /\ StopAfter = "edge") => reverseAdded
    /\ EdgeReverse \in reverseHeadEdges
    /\ ~\E oldEdge \in reverseBaseEdges :
        EdgeIdentity(EdgeReverse) = EdgeIdentity(oldEdge)
    /\ adverseObserved /\ adverseCandidatePreserved /\ candidatePreserved
    /\ result = "uncertain-removal" /\ resultEdge = EdgeForward
    /\ basePresent /\ ~headPresent

WitnessRecovery == recoveryObserved => successInputValid /\ recoveryInputValid
    /\ recoveryResult = successResult /\ recoveryResultEdge = successResultEdge
    /\ recoveryResult = "added" /\ recoveryResultEdge = EdgeForward

WitnessConfirmedRemoval == confirmedRemovalObserved => result = "removed"
    /\ resultEdge = EdgeForward /\ basePresent /\ ~headPresent
    /\ headComplete /\ ~unresolved

WitnessPartial == partialObserved => phase = "done"
    /\ result = "uncertain-removal" /\ ~headComplete
    /\ recoveryObserved /\ recoveryInputValid
    /\ recoveryResult = successResult /\ recoveryResultEdge = successResultEdge

WitnessRepeatedObservation == repeatedObservation => phase = "done"
    /\ StopAfter = "repeat" /\ beforeEdges = {EdgeForward}
    /\ afterEdges = beforeEdges /\ result = "none" /\ resultEdge = NoEdge
    /\ basePresent /\ headPresent

ReachedHappy == StopAfter = "success" /\ successObserved
    /\ result = "added" /\ resultEdge = EdgeForward /\ successInputValid
ReachedAdverse == StopAfter = "adverse" /\ adverseObserved
    /\ result = "uncertain-removal" /\ candidatePreserved /\ reverseAdded
ReachedRecovery == StopAfter = "recovery" /\ recoveryObserved
    /\ recoveryInputValid /\ recoveryResult = successResult
    /\ recoveryResultEdge = successResultEdge /\ recoveryResult = "added"
ReachedPartial == StopAfter = "partial" /\ partialObserved
    /\ result = "uncertain-removal" /\ ~headComplete
    /\ recoveryObserved /\ recoveryInputValid
    /\ recoveryResult = successResult /\ recoveryResultEdge = successResultEdge
ReachedRepeatedObservation == StopAfter = "repeat" /\ repeatedObservation
    /\ beforeEdges = {EdgeForward} /\ afterEdges = beforeEdges
    /\ result = "none" /\ resultEdge = NoEdge /\ basePresent /\ headPresent
ReachedConfirmedRemoval == StopAfter = "confirmed" /\ confirmedRemovalObserved
    /\ result = "removed" /\ resultEdge = EdgeForward
    /\ basePresent /\ ~headPresent /\ headComplete /\ ~unresolved
NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
ReachedEdge == StopAfter = "edge" /\ reverseAdded
    /\ EdgeReverse \in reverseHeadEdges
    /\ ~\E oldEdge \in reverseBaseEdges :
        EdgeIdentity(EdgeReverse) = EdgeIdentity(oldEdge)
    /\ candidatePreserved /\ adverseObserved /\ adverseCandidatePreserved
    /\ result = "uncertain-removal" /\ resultEdge = EdgeForward
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
NotReachedPartial == ~ReachedPartial
NotReachedConfirmedRemoval == ~ReachedConfirmedRemoval
NotReachedRepeatedObservation == ~ReachedRepeatedObservation

====
