---- MODULE AssessmentAiu03 ----
EXTENDS Naturals, Sequences

CONSTANT Scenario

Resources == {"svc", "parent", "owner"}
Relations == {"StackParent", "ApplicationParent", "ServiceOwner", "Unsupported"}
Coverage == {"Complete", "Partial", "Inaccessible", "Unsupported", "Failed", "Unobserved"}
Accounts == {"Dedicated", "Shared"}
Outcomes == {"Pending", "Owner", "Unowned", "Unknown", "Conflict", "NotAssigned"}

VARIABLES current, stack, path, hops, coverage, relation, relationAllowed,
          accountClass, appProvenance, ownerFact, optIn, directEvidence, assigned,
          outcome, witness, recovery
vars == <<current, stack, path, hops, coverage, relation, relationAllowed,
          accountClass, appProvenance, ownerFact, optIn, directEvidence, assigned,
          outcome, witness, recovery>>

Init ==
    /\ current = IF Scenario = "hop-boundary" THEN "parent" ELSE "svc"
    /\ stack = IF Scenario = "hop-boundary" THEN <<"svc", "parent">> ELSE <<"svc">>
    /\ path = IF Scenario = "hop-boundary" THEN {"svc", "parent"} ELSE {"svc"}
    /\ hops = IF Scenario = "hop-boundary" THEN 1 ELSE 0
    /\ coverage = IF Scenario \in {"incomplete", "recovery", "shared-recovery", "shared-failed", "shared-opt-in-recovery"} THEN "Partial" ELSE "Complete"
    /\ relation = IF Scenario \in {"application", "application-proven"} THEN "ApplicationParent"
                   ELSE IF Scenario \in {"unsupported", "shared-unsupported"} THEN "Unsupported"
                   ELSE IF Scenario \in {"disallowed", "hop-boundary"} THEN "StackParent"
                   ELSE "ServiceOwner"
    /\ relationAllowed = ~(Scenario = "disallowed")
    /\ accountClass = IF Scenario \in {"shared", "shared-opt-in", "shared-failed", "shared-recovery", "shared-opt-in-recovery", "shared-unsupported"} THEN "Shared" ELSE "Dedicated"
    /\ appProvenance = (Scenario = "application-proven")
    /\ ownerFact = (Scenario # "missing-owner-fact")
    /\ optIn = (Scenario \in {"shared-opt-in", "shared-opt-in-recovery"})
    /\ directEvidence = (Scenario \notin {"shared-failed", "shared-opt-in-recovery"})
    /\ assigned = FALSE
    /\ outcome = "Pending"
    /\ witness = {}
    /\ recovery = FALSE

Traverse ==
    /\ Scenario \in {"dedicated", "shared", "recovery", "shared-opt-in", "shared-recovery", "shared-opt-in-recovery", "application-proven"}
    /\ outcome = "Pending"
    /\ relationAllowed
    /\ coverage = "Complete"
    /\ ((Scenario \notin {"recovery", "shared-recovery", "shared-opt-in-recovery"}) \/ recovery)
    /\ relation \in {"ServiceOwner", "ApplicationParent"}
    /\ IF relation = "ApplicationParent" THEN appProvenance ELSE TRUE
    /\ IF relation = "ServiceOwner" THEN ownerFact ELSE TRUE
    /\ directEvidence
    /\ current' = IF relation = "ServiceOwner" THEN "owner" ELSE "parent"
    /\ stack' = Append(stack, current')
    /\ path' = path \cup {current'}
    /\ hops' = hops + 1
    /\ assigned' = (accountClass = "Dedicated" \/ optIn)
    /\ outcome' = IF ((accountClass = "Shared") /\ ~optIn) THEN "NotAssigned" ELSE "Owner"
    /\ witness' = witness \cup {"traversed"}
    /\ UNCHANGED <<coverage, relation, relationAllowed, accountClass, appProvenance,
                   ownerFact, optIn, directEvidence, recovery>>

RejectApplicationWithoutProvenance ==
    /\ Scenario = "application"
    /\ outcome = "Pending"
    /\ relation = "ApplicationParent"
    /\ relationAllowed
    /\ ~appProvenance
    /\ coverage = "Complete"
    /\ outcome' = "Unknown"
    /\ assigned' = FALSE
    /\ witness' = witness \cup {"application-unproven"}
    /\ UNCHANGED <<current, stack, path, hops, coverage, relation, relationAllowed,
                   accountClass, appProvenance, ownerFact, optIn, directEvidence, recovery>>

RejectUnsupported ==
    /\ Scenario \in {"unsupported", "disallowed", "shared-unsupported"}
    /\ outcome = "Pending"
    /\ (relation = "Unsupported" \/ ~relationAllowed)
    /\ outcome' = "Unknown"
    /\ assigned' = FALSE
    /\ witness' = witness \cup {"unsupported"}
    /\ UNCHANGED <<current, stack, path, hops, coverage, relation, relationAllowed,
                   accountClass, appProvenance, ownerFact, optIn, directEvidence, recovery>>

RejectIncomplete ==
    /\ Scenario \in {"incomplete", "recovery", "shared-failed", "shared-recovery", "shared-opt-in-recovery"}
    /\ outcome = "Pending"
    /\ ((coverage \in (Coverage \ {"Complete"})) \/ ~directEvidence)
    /\ outcome' = "Unknown"
    /\ assigned' = FALSE
    /\ witness' = witness \cup {"incomplete"}
    /\ UNCHANGED <<current, stack, path, hops, coverage, relation, relationAllowed,
                   accountClass, appProvenance, ownerFact, optIn, directEvidence, recovery>>

RecoverEvidence ==
    /\ Scenario \in {"recovery", "shared-recovery", "shared-opt-in-recovery"}
    /\ outcome = "Unknown"
    /\ ((coverage # "Complete") \/ ~directEvidence)
    /\ ((Scenario # "shared-opt-in-recovery") \/ optIn)
    /\ coverage' = "Complete"
    /\ directEvidence' = TRUE
    /\ recovery' = TRUE
    /\ outcome' = "Pending"
    /\ assigned' = FALSE
    /\ witness' = witness \cup {"recovered"}
    /\ UNCHANGED <<current, stack, path, hops, relation, relationAllowed, accountClass,
                   appProvenance, ownerFact, optIn>>


AdvanceCycle ==
    /\ Scenario = "cycle"
    /\ outcome = "Pending"
    /\ current = "svc"
    /\ current' = "owner"
    /\ stack' = Append(stack, "owner")
    /\ path' = path \cup {"owner"}
    /\ hops' = hops + 1
    /\ UNCHANGED <<coverage, relation, relationAllowed, accountClass, appProvenance,
                   ownerFact, optIn, directEvidence, assigned, outcome, witness, recovery>>

Cycle ==
    /\ Scenario = "cycle"
    /\ outcome = "Pending"
    /\ current = "owner"
    /\ "svc" \in path
    /\ outcome' = "Conflict"
    /\ assigned' = FALSE
    /\ witness' = witness \cup {"cycle"}
    /\ UNCHANGED <<current, stack, path, hops, coverage, relation, relationAllowed,
                   accountClass, appProvenance, ownerFact, optIn, directEvidence, recovery>>

AtHopBoundary ==
    /\ Scenario = "hop-boundary"
    /\ outcome = "Pending"
    /\ relation = "StackParent"
    /\ hops = 1
    /\ outcome' = "Unknown"
    /\ assigned' = FALSE
    /\ witness' = witness \cup {"hop-boundary"}
    /\ UNCHANGED <<current, stack, path, hops, coverage, relation, relationAllowed,
                   accountClass, appProvenance, ownerFact, optIn, directEvidence, recovery>>

MissingOwnerFact ==
    /\ Scenario = "missing-owner-fact"
    /\ outcome = "Pending"
    /\ relation = "ServiceOwner"
    /\ ~ownerFact
    /\ outcome' = "Unknown"
    /\ assigned' = FALSE
    /\ witness' = witness \cup {"missing-owner-fact"}
    /\ UNCHANGED <<current, stack, path, hops, coverage, relation, relationAllowed,
                   accountClass, appProvenance, ownerFact, optIn, directEvidence, recovery>>

Done ==
    /\ outcome # "Pending"
    /\ UNCHANGED vars

Next == Traverse \/ RejectApplicationWithoutProvenance \/ RejectUnsupported
        \/ RejectIncomplete \/ RecoverEvidence \/ AdvanceCycle \/ Cycle
        \/ AtHopBoundary \/ MissingOwnerFact \/ Done
Spec == Init /\ [][Next]_vars
       /\ WF_vars(RejectIncomplete)
       /\ WF_vars(RecoverEvidence)
       /\ WF_vars(Traverse)

TypeOK ==
    /\ current \in Resources
    /\ stack \in Seq(Resources)
    /\ Len(stack) <= 3
    /\ path \subseteq Resources
    /\ hops \in 0..2
    /\ coverage \in Coverage
    /\ relation \in Relations
    /\ relationAllowed \in BOOLEAN
    /\ accountClass \in Accounts
    /\ appProvenance \in BOOLEAN
    /\ ownerFact \in BOOLEAN
    /\ optIn \in BOOLEAN
    /\ directEvidence \in BOOLEAN
    /\ assigned \in BOOLEAN
    /\ outcome \in Outcomes
    /\ witness \subseteq {"traversed", "application-unproven", "unsupported",
                           "incomplete", "recovered", "cycle", "hop-boundary",
                           "missing-owner-fact"}
    /\ recovery \in BOOLEAN

NoUnsupportedTraversal == ((relation = "Unsupported") \/ ~relationAllowed) => (outcome # "Owner")
NoIncompleteAssignment == (coverage # "Complete") => (outcome # "Owner")
DirectEvidenceRequiresCompleteness == ~directEvidence => (outcome # "Owner")
ApplicationRequiresProvenance == ((relation = "ApplicationParent") /\ (outcome = "Owner")) => appProvenance
ServiceOwnerRequiresFact == ((outcome = "Owner") /\ (relation = "ServiceOwner")) => ownerFact
SharedRequiresOptIn == ((accountClass = "Shared") /\ (outcome = "Owner")) => optIn
CycleIsConflict == (outcome = "Conflict") => ~assigned
EventuallyOwner == <> (outcome = "Owner")
EventuallyRecoveryOwner == <> ("incomplete" \in witness /\ "recovered" \in witness
                           /\ "traversed" \in witness /\ outcome = "Owner")
EventuallySharedRecovery == <> ("incomplete" \in witness /\ "recovered" \in witness
                              /\ "traversed" \in witness /\ outcome = "NotAssigned")
NotReachedSharedRecovery == ~("incomplete" \in witness /\ "recovered" \in witness
                              /\ "traversed" \in witness /\ outcome = "NotAssigned")
EventuallyUnknown == <> (outcome = "Unknown")
NotReachedAdverse == ~("incomplete" \in witness /\ (outcome = "Unknown"))
NotReachedOwner == ~("traversed" \in witness /\ (outcome = "Owner"))
NotReachedApplication == ~("application-unproven" \in witness /\ (outcome = "Unknown"))
NotReachedSharedFailure == ~("incomplete" \in witness /\ (outcome = "Unknown"))
NotReachedSharedOptIn == ~("traversed" \in witness /\ optIn /\ (outcome = "Owner"))
NotReachedRecovery == ~("incomplete" \in witness /\ "recovered" \in witness
                       /\ "traversed" \in witness /\ recovery /\ (outcome = "Owner"))
NotReachedSharedOwner == ~("traversed" \in witness /\ (outcome = "NotAssigned"))
NotReachedShared == ~("traversed" \in witness /\ (accountClass = "Shared") /\ (outcome = "NotAssigned"))
NotReachedCycle == ~("cycle" \in witness /\ (outcome = "Conflict"))
NotReachedBoundary == ~("hop-boundary" \in witness /\ (outcome = "Unknown"))
NotReachedUnsupported == ~("unsupported" \in witness /\ (outcome = "Unknown"))
NotReachedMissingOwnerFact == ~("missing-owner-fact" \in witness /\ (outcome = "Unknown"))
====
