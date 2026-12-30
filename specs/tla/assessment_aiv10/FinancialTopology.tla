---------------- MODULE FinancialTopology ----------------
EXTENDS FiniteSets, Naturals, Integers

CONSTANTS Scenarios, MaxCalls
ASSUME /\ Scenarios \subseteq {"accepted", "adverse", "boundary", "recovery", "signed"}
       /\ Scenarios # {}
       /\ MaxCalls = 4

VARIABLES scenario, inputRows, phase, nodes, availability, attributed,
          unattributed, projectionError, calls
vars == <<scenario, inputRows, phase, nodes, availability, attributed,
          unattributed, projectionError, calls>>

Row == [resource: {"resource-a", "none"},
        amount: {"valid", "missing", "invalid"}, value: -20..20]
AcceptedRows == {
    [resource |-> "resource-a", amount |-> "valid", value |-> 10],
    [resource |-> "none", amount |-> "valid", value |-> 5]
}
SignedRows == {
    [resource |-> "resource-a", amount |-> "valid", value |-> 10],
    [resource |-> "resource-a", amount |-> "valid", value |-> -15],
    [resource |-> "none", amount |-> "valid", value |-> 5],
    [resource |-> "none", amount |-> "valid", value |-> -5]
}
RECURSIVE AmountSum(_, _)
AmountSum(rows, resource) ==
    IF rows = {} THEN 0
    ELSE LET row == CHOOSE item \in rows : TRUE
         IN (IF row.resource = resource THEN row.value ELSE 0) +
            AmountSum(rows \ {row}, resource)

InvalidRows == {
    [resource |-> "resource-a", amount |-> "missing", value |-> 10],
    [resource |-> "none", amount |-> "invalid", value |-> 5]
}
InitialRows(s) ==
    CASE s = "boundary" -> {}
      [] s = "adverse" -> InvalidRows
      [] s = "signed" -> SignedRows
      [] OTHER -> AcceptedRows

Init ==
    /\ scenario \in Scenarios
    /\ inputRows = InitialRows(scenario)
    /\ phase = "ready"
    /\ nodes = {}
    /\ availability = "unavailable"
    /\ attributed = 0
    /\ unattributed = 0
    /\ projectionError = "none"
    /\ calls = 0

ProjectValid ==
    /\ phase = "ready"
    /\ calls < MaxCalls
    /\ inputRows \in {AcceptedRows, SignedRows}
    /\ phase' = "published"
    /\ nodes' = {"resource-a", "unattributed"}
    /\ availability' = "available"
    /\ attributed' = AmountSum(inputRows, "resource-a")
    /\ unattributed' = AmountSum(inputRows, "none")
    /\ projectionError' = "none"
    /\ calls' = calls + 1
    /\ UNCHANGED <<scenario, inputRows>>

ProjectEmpty ==
    /\ phase = "ready"
    /\ calls < MaxCalls
    /\ inputRows = {}
    /\ phase' = "published"
    /\ nodes' = {}
    /\ availability' = "unavailable"
    /\ attributed' = 0
    /\ unattributed' = 0
    /\ projectionError' = "none"
    /\ calls' = calls + 1
    /\ UNCHANGED <<scenario, inputRows>>

RejectInvalid ==
    /\ phase = "ready"
    /\ calls < MaxCalls
    /\ inputRows = InvalidRows
    /\ phase' = "rejected"
    /\ nodes' = {}
    /\ availability' = "unavailable"
    /\ attributed' = 0
    /\ unattributed' = 0
    /\ projectionError' = "typed-projection-error"
    /\ calls' = calls + 1
    /\ UNCHANGED <<scenario, inputRows>>

RejectAfterValid ==
    /\ scenario = "recovery"
    /\ phase = "published"
    /\ calls < MaxCalls
    /\ inputRows = AcceptedRows
    /\ inputRows' = InvalidRows
    /\ phase' = "rejected"
    /\ nodes' = {}
    /\ availability' = "unavailable"
    /\ attributed' = 0
    /\ unattributed' = 0
    /\ projectionError' = "typed-projection-error"
    /\ calls' = calls + 1
    /\ UNCHANGED scenario

Recover ==
    /\ scenario = "recovery"
    /\ phase = "rejected"
    /\ calls < MaxCalls
    /\ inputRows = InvalidRows
    /\ inputRows' = AcceptedRows
    /\ phase' = "ready"
    /\ projectionError' = "none"
    /\ calls' = calls + 1
    /\ UNCHANGED <<scenario, nodes, availability, attributed, unattributed>>

Next == ProjectValid \/ ProjectEmpty \/ RejectInvalid \/ RejectAfterValid \/ Recover
    \/ UNCHANGED vars
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ scenario \in Scenarios
    /\ inputRows \subseteq Row
    /\ phase \in {"ready", "published", "rejected"}
    /\ nodes \subseteq {"resource-a", "unattributed"}
    /\ availability \in {"available", "unavailable"}
    /\ attributed \in -20..20
    /\ unattributed \in -20..20
    /\ projectionError \in {"none", "typed-projection-error"}
    /\ calls \in 0..MaxCalls

NoStaleOrPartialPublication ==
    /\ (phase = "rejected" =>
        nodes = {} /\ availability = "unavailable" /\
        attributed = 0 /\ unattributed = 0 /\
        projectionError = "typed-projection-error")
    /\ (projectionError = "typed-projection-error" => phase = "rejected")
    /\ (availability = "available" =>
        phase = "published" /\ nodes = {"resource-a", "unattributed"} /\
        projectionError = "none" /\
        ((inputRows = AcceptedRows /\ attributed = 10 /\ unattributed = 5) \/
         (inputRows = SignedRows /\ attributed = -5 /\ unattributed = 0)))
    /\ (phase = "published" /\ inputRows = {} =>
        availability = "unavailable" /\ nodes = {} /\
        attributed = 0 /\ unattributed = 0)
    /\ (availability = "unavailable" => nodes = {})

AcceptedWitness ==
    scenario = "accepted" /\ phase = "published" /\
    nodes = {"resource-a", "unattributed"} /\ availability = "available" /\
    attributed = 10 /\ unattributed = 5
AdverseWitness ==
    scenario = "adverse" /\ phase = "rejected" /\ nodes = {} /\
    availability = "unavailable" /\ projectionError = "typed-projection-error"
BoundaryWitness ==
    scenario = "boundary" /\ phase = "published" /\ inputRows = {} /\
    nodes = {} /\ availability = "unavailable" /\
    attributed = 0 /\ unattributed = 0
RejectedAfterValidWitness ==
    scenario = "recovery" /\ phase = "rejected" /\ calls = 2 /\
    inputRows = InvalidRows /\ nodes = {} /\
    availability = "unavailable" /\ projectionError = "typed-projection-error"

SignedWitness ==
    scenario = "signed" /\ phase = "published" /\ availability = "available" /\
    nodes = {"resource-a", "unattributed"} /\ attributed = -5 /\ unattributed = 0
NotReachedSigned == ~SignedWitness

NotReachedAccepted == ~AcceptedWitness
NotReachedAdverse == ~AdverseWitness
NotReachedBoundary == ~BoundaryWitness
NotReachedRejectedAfterValid == ~RejectedAfterValidWitness

====
