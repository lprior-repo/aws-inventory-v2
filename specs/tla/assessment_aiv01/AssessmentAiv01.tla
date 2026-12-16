---- MODULE AssessmentAiv01 ----
EXTENDS Naturals, FiniteSets
CONSTANT mode
VARIABLES phase, nodes, edges, unresolved, evidence, coverage, published, error
vars == <<phase, nodes, edges, unresolved, evidence, coverage, published, error>>
NodeIds == {"r1", "r2"}
EdgeIds == {"e7", "e8"}
EvidenceIds == {"e7", "e8"}
Init ==
    /\ phase = "unobserved"
    /\ nodes = {}
    /\ edges = {}
    /\ unresolved = {}
    /\ evidence = {}
    /\ coverage = "unobserved"
    /\ published = FALSE
    /\ error = "none"
ObserveValid ==
    /\ mode \in {"happy", "failure"}
    /\ phase = "unobserved"
    /\ phase' = "observed"
    /\ nodes' = NodeIds
    /\ edges' = EdgeIds
    /\ unresolved' = {"e8"}
    /\ evidence' = EvidenceIds
    /\ coverage' = "complete"
    /\ published' = FALSE
    /\ error' = "none"
PublishValid ==
    /\ mode \in {"happy", "failure"}
    /\ phase = "observed"
    /\ phase' = "published"
    /\ published' = TRUE
    /\ UNCHANGED <<nodes, edges, unresolved, evidence, coverage, error>>
RejectDuplicate ==
    /\ mode = "failure"
    /\ phase = "published"
    /\ phase' = "rejected"
    /\ nodes' = {}
    /\ edges' = {}
    /\ unresolved' = {}
    /\ evidence' = {}
    /\ coverage' = "complete"
    /\ published' = FALSE
    /\ error' = "duplicate-node-id"
ObserveEmpty ==
    /\ mode = "edge"
    /\ phase = "unobserved"
    /\ phase' = "observed-empty"
    /\ nodes' = {}
    /\ edges' = {}
    /\ unresolved' = {}
    /\ evidence' = {}
    /\ coverage' = "complete"
    /\ published' = FALSE
    /\ error' = "none"
PublishEmpty ==
    /\ mode = "edge"
    /\ phase = "observed-empty"
    /\ phase' = "empty-published"
    /\ published' = TRUE
    /\ UNCHANGED <<nodes, edges, unresolved, evidence, coverage, error>>
Next == ObserveValid \/ PublishValid \/ RejectDuplicate \/ ObserveEmpty \/ PublishEmpty
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"unobserved", "observed", "published", "rejected", "observed-empty", "empty-published"}
    /\ nodes \subseteq NodeIds
    /\ edges \subseteq EdgeIds
    /\ unresolved \subseteq edges
    /\ evidence \subseteq EvidenceIds
    /\ coverage \in {"complete", "failed", "unobserved"}
    /\ published \in BOOLEAN
    /\ error \in {"none", "duplicate-node-id"}
EvidenceForEdges == edges \subseteq evidence
AtomicPublication == published => (phase \in {"published", "empty-published"} /\ error = "none")
DuplicateIsEmptyRejection == phase = "rejected" => (nodes = {} /\ edges = {} /\ evidence = {} /\ ~published /\ error = "duplicate-node-id")
EmptyCompleteIsPublished == phase = "empty-published" => (coverage = "complete" /\ nodes = {} /\ edges = {} /\ published)
NotReachedHappy == ~(mode = "happy" /\ phase = "published" /\ nodes = NodeIds /\ edges = EdgeIds /\ unresolved = {"e8"} /\ evidence = EvidenceIds)
NotReachedFailure == ~(mode = "failure" /\ phase = "rejected" /\ nodes = {} /\ edges = {} /\ ~published /\ error = "duplicate-node-id")
NotReachedEdge == ~(mode = "edge" /\ phase = "empty-published" /\ coverage = "complete" /\ nodes = {} /\ edges = {} /\ published)
====
