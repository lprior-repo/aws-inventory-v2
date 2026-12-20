---- MODULE AssessmentAiv11 ----
EXTENDS Naturals, FiniteSets

VARIABLES phase, published, first
vars == <<phase, published, first>>

Absent == [present |-> FALSE]
ResolvedAndUnknown == [present |-> TRUE,
    groups |-> {"ownerA"}, owned |-> {"rA"}, unresolved |-> {"rB"},
    provenance |-> {"reviewed-rule-rA", "model-unresolved-rB"}]
MissingEvidence == [present |-> TRUE,
    groups |-> {"ownerA"}, owned |-> {"rA"}, unresolved |-> {"rB"},
    provenance |-> {"reviewed-rule-rA"}]
PositiveEmptyOwner == [present |-> TRUE,
    groups |-> {"ownerB"}, owned |-> {}, unresolved |-> {"rA", "rB"},
    provenance |-> {"reviewed-owner-ownerB"}]

Init == /\ phase = 0 /\ published = Absent /\ first = Absent
Accept == /\ phase = 0 /\ phase' = 1 /\ published' = ResolvedAndUnknown /\ first' = ResolvedAndUnknown
Repeat == /\ phase = 1 /\ phase' = 2 /\ published' = ResolvedAndUnknown /\ first' = first
ValidMissing == /\ phase = 2 /\ phase' = 3 /\ published' = MissingEvidence /\ first' = first
RejectDuplicate == /\ phase = 3 /\ phase' = 4 /\ published' = Absent /\ first' = first
Recover == /\ phase = 4 /\ phase' = 5 /\ published' = ResolvedAndUnknown /\ first' = first
Boundary == /\ phase = 5 /\ phase' = 6 /\ published' = PositiveEmptyOwner /\ first' = first
Terminal == /\ phase = 6 /\ UNCHANGED vars
Next == Accept \/ Repeat \/ ValidMissing \/ RejectDuplicate \/ Recover \/ Boundary \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK == /\ phase \in 0..6 /\ published \in {Absent, ResolvedAndUnknown, MissingEvidence, PositiveEmptyOwner}
    /\ first \in {Absent, ResolvedAndUnknown}
AcceptedGrouping == phase \in {1, 2, 5} =>
    /\ first = ResolvedAndUnknown
    /\ first.groups = {"ownerA"}
    /\ first.owned = {"rA"}
    /\ first.unresolved = {"rB"}
    /\ first.provenance = {"reviewed-rule-rA", "model-unresolved-rB"}
    /\ published = ResolvedAndUnknown
    /\ published.groups = {"ownerA"}
    /\ published.owned = {"rA"}
    /\ published.unresolved = {"rB"}
    /\ published.provenance = {"reviewed-rule-rA", "model-unresolved-rB"}
RepeatedResultPreserved == phase \in {2, 3, 4, 5, 6} => first = ResolvedAndUnknown
MissingIsUnknown == phase = 3 =>
    /\ published = MissingEvidence /\ published.groups = {"ownerA"}
    /\ published.owned = {"rA"} /\ published.unresolved = {"rB"}
    /\ published.provenance = {"reviewed-rule-rA"}
RejectedReplacementClearsPublication == phase = 4 => published = Absent
NoStaleSuccess == phase \in {3, 4} => published # ResolvedAndUnknown
RecoveryRepublishes == phase = 5 => published = ResolvedAndUnknown
PositiveEvidenceForEmptyGroup == phase = 6 =>
    /\ published = PositiveEmptyOwner /\ published.groups = {"ownerB"}
    /\ published.owned = {} /\ published.provenance = {"reviewed-owner-ownerB"}
Safety == TypeOK /\ AcceptedGrouping /\ RepeatedResultPreserved
    /\ MissingIsUnknown /\ RejectedReplacementClearsPublication /\ NoStaleSuccess
    /\ RecoveryRepublishes /\ PositiveEvidenceForEmptyGroup

HappyReached == phase = 2 /\ published = ResolvedAndUnknown /\ first = ResolvedAndUnknown
    /\ published.groups = {"ownerA"} /\ published.owned = {"rA"}
    /\ published.unresolved = {"rB"}
    /\ published.provenance = {"reviewed-rule-rA", "model-unresolved-rB"}
AdverseReached == phase = 4 /\ published = Absent /\ first = ResolvedAndUnknown
BoundaryReached == phase = 6 /\ published = PositiveEmptyOwner /\ published.groups = {"ownerB"}
NotReachedHappy == ~HappyReached
NotReachedAdverse == ~AdverseReached
NotReachedBoundary == ~BoundaryReached
====
