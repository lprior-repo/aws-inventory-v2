---- MODULE AssessmentAiv05 ----
EXTENDS FiniteSets, Sequences

CONSTANT Scenario
VARIABLES phase, nodes, edges, projected, routes, routeCoverage, published, history
vars == <<phase, nodes, edges, projected, routes, routeCoverage, published, history>>
Scenarios == {"all", "happy", "adverse", "boundary"}
Vpcs == {"vpc-a", "vpc-b"}
Resources == {"vpc-a", "vpc-b", "subnet-a", "subnet-b", "eni-a", "eni-unresolved", "subnet-free"}
Edges == {"subnet-a-vpc-a", "subnet-b-vpc-a", "subnet-a-vpc-b", "eni-a-subnet-a", "eni-unresolved-subnet-a"}
Source(e) == CASE e = "subnet-a-vpc-a" -> "subnet-a"
    [] e = "subnet-b-vpc-a" -> "subnet-b"
    [] e = "subnet-a-vpc-b" -> "subnet-a"
    [] e = "eni-a-subnet-a" -> "eni-a"
    [] OTHER -> "eni-unresolved"
Target(e) == CASE e = "subnet-a-vpc-a" -> "vpc-a"
    [] e = "subnet-b-vpc-a" -> "vpc-a"
    [] e = "subnet-a-vpc-b" -> "vpc-b"
    [] OTHER -> "subnet-a"
Relation(e) == IF e \in {"eni-a-subnet-a", "eni-unresolved-subnet-a"} THEN "IN_SUBNET" ELSE "IN_VPC"
Resolved(e) == e # "eni-unresolved-subnet-a"
EndpointEvidenceAdmissible(e, n) == Source(e) \in n /\ Target(e) \in n
SelectedProjection(n, es) == {e \in es : e \in es /\ Resolved(e)
    /\ Relation(e) \in {"IN_VPC", "IN_SUBNET"}
    /\ Source(e) \in n /\ Target(e) \in n
    /\ EndpointEvidenceAdmissible(e, n)
    /\ (Target(e) = "vpc-a" \/ Target(e) \in {"subnet-a", "subnet-b"})}
HappyNodes == {"vpc-a", "vpc-b", "subnet-a", "subnet-b", "eni-a", "eni-unresolved", "subnet-free"}
HappyEdges == {"subnet-a-vpc-a", "subnet-b-vpc-a", "subnet-a-vpc-b", "eni-a-subnet-a", "eni-unresolved-subnet-a"}
Init == Scenario \in Scenarios /\ phase = "ready" /\ nodes = {} /\ edges = {} /\ projected = {}
    /\ routes = {} /\ routeCoverage = "Unobserved" /\ published = FALSE /\ history = <<>>
Accept == Scenario \in {"all", "happy", "adverse"} /\ phase = "ready"
    /\ nodes' = HappyNodes /\ edges' = HappyEdges
    /\ projected' = SelectedProjection(HappyNodes, HappyEdges)
    /\ routes' = (IF Scenario = "adverse" THEN {} ELSE {"explicit-route"})
    /\ routeCoverage' = (IF Scenario = "adverse" THEN "Unobserved" ELSE "Partial")
    /\ published' = TRUE /\ phase' = (IF Scenario = "adverse" THEN "valid-first" ELSE "done")
    /\ history' = Append(history, "accepted")
RejectMissingRoute == Scenario = "adverse" /\ phase = "valid-first"
    /\ nodes' = HappyNodes /\ edges' = ({}) /\ projected' = ({}) /\ routes' = ({})
    /\ routeCoverage' = "Unobserved" /\ published' = FALSE /\ phase' = "rejected"
    /\ history' = Append(history, "missing-route-rejected")
Recover == Scenario = "adverse" /\ phase = "rejected"
    /\ nodes' = HappyNodes /\ edges' = HappyEdges
    /\ projected' = SelectedProjection(HappyNodes, HappyEdges) /\ routes' = ({})
    /\ routeCoverage' = "Unobserved" /\ published' = TRUE /\ phase' = "done"
    /\ history' = Append(history, "recovered")
IsolatedVpc == Scenario = "boundary" /\ phase = "ready"     /\ nodes' = {"vpc-a"}
    /\ edges' = ({}) /\ projected' = ({}) /\ routes' = ({}) /\ routeCoverage' = "Unobserved"
    /\ published' = TRUE /\ phase' = "done" /\ history' = Append(history, "isolated-vpc")
Finish == phase \in {"valid-first", "rejected"} /\ phase' = "done"
    /\ UNCHANGED <<nodes, edges, projected, routes, routeCoverage, published, history>>
Terminal == phase = "done" /\ UNCHANGED vars
Next == Accept \/ RejectMissingRoute \/ Recover \/ IsolatedVpc \/ Finish \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK == phase \in {"ready", "valid-first", "rejected", "done"}
    /\ nodes \subseteq Resources /\ edges \subseteq Edges /\ projected \subseteq Edges
    /\ routes \subseteq {"explicit-route"} /\ routeCoverage \in {"Unobserved", "Partial"}
    /\ published \in BOOLEAN /\ history \in Seq({"accepted", "missing-route-rejected", "recovered", "isolated-vpc"})
ProjectionIsRecorded == projected \subseteq edges
ProjectionHasMembershipAndEvidence == \A e \in projected :
    e \in edges /\ Resolved(e) /\ EndpointEvidenceAdmissible(e, nodes)
ProjectionKindsAreAdmitted == \A e \in projected : Relation(e) \in {"IN_VPC", "IN_SUBNET"}
ProjectionIsObservedAndScoped == \A e \in projected : Source(e) \in nodes /\ Target(e) \in nodes
    /\ (Target(e) = "vpc-a" \/ Target(e) \in {"subnet-a", "subnet-b"})
NoUnverifiedEdges == "eni-unresolved-subnet-a" \notin projected
RouteCoverageUnknownWithoutFacts == routes = {} => routeCoverage = "Unobserved"
AtomicReplacement == ~published => projected = {} /\ routes = {} /\ routeCoverage = "Unobserved"
VpcsDoNotBleed == "subnet-a-vpc-b" \notin projected
HappyWitness == Scenario = "happy" /\ phase = "done" /\ projected = {"subnet-a-vpc-a", "subnet-b-vpc-a", "eni-a-subnet-a"}
    /\ "subnet-a-vpc-b" \notin projected /\ "eni-unresolved-subnet-a" \notin projected
NotReachedHappy == ~HappyWitness
AdverseWitness == Scenario = "adverse" /\ phase = "done" /\ history = <<"accepted", "missing-route-rejected", "recovered">>
    /\ published /\ routes = {} /\ routeCoverage = "Unobserved"
NotReachedAdverse == ~AdverseWitness
FailureWitness == Scenario = "adverse" /\ phase = "rejected" /\ history = <<"accepted", "missing-route-rejected">>
    /\ ~published /\ projected = {} /\ routes = {} /\ routeCoverage = "Unobserved"
NotReachedFailure == ~FailureWitness
BoundaryWitness == Scenario = "boundary" /\ phase = "done" /\ nodes = {"vpc-a"}
    /\ projected = {} /\ published /\ routeCoverage = "Unobserved"
NotReachedBoundary == ~BoundaryWitness
====
