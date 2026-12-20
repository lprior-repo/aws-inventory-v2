---- MODULE AssessmentAiv11 ----
EXTENDS Naturals, FiniteSets

VARIABLES phase, published, first
vars == <<phase, published, first>>

Absent == [present |-> FALSE]
ResolvedAndUnknown == [present |-> TRUE,
    groups |-> {"ownerA"}, owned |-> {"rA"}, unresolved |-> {"rB"},
    provenance |-> {"reviewed-rule-rA", "model-unresolved-rB"}]
MissingEvidence == [present |-> TRUE,
    groups |-> {}, owned |-> {}, unresolved |-> {"rA", "rB"}, provenance |-> {}]
PositiveEmptyOwner == [present |-> TRUE,
    groups |-> {"ownerB"}, owned |-> {}, unresolved |-> {"rA", "rB"},
    provenance |-> {"reviewed-owner-ownerB"}]

Init == /\ phase = 0 /\ published = Absent /\ first = Absent
Accept == /\ phase = 0 /\ phase' = 1 /\ published' = ResolvedAndUnknown /\ first' = ResolvedAndUnknown
Repeat == /\ phase = 1 /\ phase' = 2 /\ published' = ResolvedAndUnknown /\ first' = first
RejectMissing == /\ phase = 2 /\ phase' = 3 /\ published' = MissingEvidence /\ first' = first
Recover == /\ phase = 3 /\ phase' = 4 /\ published' = ResolvedAndUnknown /\ first' = first
Boundary == /\ phase = 4 /\ phase' = 5 /\ published' = PositiveEmptyOwner /\ first' = first
Terminal == /\ phase = 5 /\ UNCHANGED vars
Next == Accept \/ Repeat \/ RejectMissing \/ Recover \/ Boundary \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK == /\ phase \in 0..5 /\ published \in {Absent, ResolvedAndUnknown, MissingEvidence, PositiveEmptyOwner}
    /\ first \in {Absent, ResolvedAndUnknown}
AcceptedGrouping == phase \in {1, 2, 4, 5} =>
    /\ first = ResolvedAndUnknown
    /\ first.groups = {"ownerA"}
    /\ first.owned = {"rA"}
    /\ first.unresolved = {"rB"}
    /\ first.provenance = {"reviewed-rule-rA", "model-unresolved-rB"}
RepeatedResultPreserved == phase \in {2, 3, 4, 5} => first = ResolvedAndUnknown
MissingIsUnknown == phase = 3 =>
    /\ published = MissingEvidence /\ published.groups = {}
    /\ published.owned = {} /\ published.unresolved = {"rA", "rB"}
    /\ published.provenance = {}
NoStaleSuccess == phase = 3 => published # ResolvedAndUnknown
PositiveEvidenceForEmptyGroup == phase = 5 =>
    /\ published = PositiveEmptyOwner /\ published.groups = {"ownerB"}
    /\ published.owned = {} /\ published.provenance = {"reviewed-owner-ownerB"}
Safety == TypeOK /\ AcceptedGrouping /\ RepeatedResultPreserved
    /\ MissingIsUnknown /\ NoStaleSuccess /\ PositiveEvidenceForEmptyGroup

HappyReached == phase = 2 /\ published = ResolvedAndUnknown /\ first = ResolvedAndUnknown
AdverseReached == phase = 3 /\ published = MissingEvidence /\ published.unresolved = {"rA", "rB"}
BoundaryReached == phase = 5 /\ published = PositiveEmptyOwner /\ published.groups = {"ownerB"}
NotReachedHappy == ~HappyReached
NotReachedAdverse == ~AdverseReached
NotReachedBoundary == ~BoundaryReached
====
