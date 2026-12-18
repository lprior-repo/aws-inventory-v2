---- MODULE AssessmentAiv03 ----
EXTENDS Naturals, Integers, FiniteSets, Sequences

CONSTANTS MaxNodes, MaxEdges

VARIABLES phase, published, coverage, graphNodes, graphEdges, graphTopology,
          graphTypedEdges, happyReceipt, failureReceipt, unresolvedReceipt,
          boundaryReceipt, recoveryReceipt
vars == <<phase, published, coverage, graphNodes, graphEdges, graphTopology,
         graphTypedEdges, happyReceipt, failureReceipt, unresolvedReceipt,
         boundaryReceipt, recoveryReceipt>>

Node(account, region, kind, id) == <<account, region, kind, id>>
WestNode == Node("123456789012", "us-west-2", "aws::ec2::instance", "source")
EastNode == Node("210987654321", "us-east-1", "aws::ec2::volume", "target")
UnconnectedNode == Node("333333333333", "eu-west-1", "aws::s3::bucket", "unconnected")
RecoveredSingleRegionNodes == <<Node("333333333333", "us-east-1", "aws::s3::bucket", "bucket"), Node("333333333333", "us-east-1", "aws::s3::bucket", "second-bucket")>>
MissingNode == Node("222222222222", "eu-west-1", "aws::ec2::volume", "missing")

Edge(source, target, relation, provenance, evidence, claim, status) ==
    [source |-> source,
     target |-> target,
     relation |-> relation,
     provenance |-> provenance,
     evidence |-> evidence,
     claim |-> claim,
     status |-> status]
CrossEdge == Edge(WestNode, EastNode, "attaches", "ReviewedRule", "e7", "Resolved", "VerifiedResolved")
UnknownEdge == Edge(WestNode, MissingNode, "attaches", "Model", "e8", "Unresolved", "Unresolved")
InvalidEdge == Edge(WestNode, MissingNode, "attaches", "ReviewedRule", "e9", "Resolved", "VerifiedResolved")
UnknownResolvedClaimEdge == Edge(WestNode, MissingNode, "attaches", "Model", "e11", "Resolved", "UnverifiedClaim")

Topology(edge) ==
    IF edge.claim = "Unresolved" THEN "Unresolved"
    ELSE IF edge.claim = "Ambiguous" THEN "Ambiguous"
    ELSE IF edge.status = "VerifiedResolved" THEN
        IF edge.source[2] = edge.target[2] THEN "SameRegion" ELSE "CrossRegion"
    ELSE "UnverifiedClaim"
TopologyRows(edges) == [i \in 1..Len(edges) |-> <<edges[i], Topology(edges[i])>>]
TypedEdge(edge) ==
    IF edge.status = "VerifiedResolved"
    THEN [tag |-> "Verified", from |-> edge.source, to |-> edge.target,
          relation |-> edge.relation, provenance |-> edge.provenance,
          evidence |-> edge.evidence]
    ELSE [tag |-> "None"]
TypedRows(edges) == [i \in 1..Len(edges) |-> TypedEdge(edges[i])]

Canonical(nodes) ==
    IF Len(nodes) = 3
    THEN <<WestNode, EastNode, UnconnectedNode>>
    ELSE nodes
Contains(nodes, node) == \E i \in 1..Len(nodes) : nodes[i] = node
SourcesPresent(edges, nodes) ==
    \A i \in 1..Len(edges) : Contains(nodes, edges[i].source)
ResolvedTargetsPresent(edges, nodes) ==
    \A i \in 1..Len(edges) : edges[i].status = "VerifiedResolved" => Contains(nodes, edges[i].target)

CrossEdges == <<CrossEdge, CrossEdge>>
MissingClaimEdges == <<UnknownResolvedClaimEdge>>
UnknownEdges == <<UnknownEdge>>
Init ==
    /\ phase = "start"
    /\ published = FALSE
    /\ coverage = "None"
    /\ graphNodes = <<>>
    /\ graphEdges = <<>>
    /\ graphTopology = <<>>
    /\ graphTypedEdges = <<>>
    /\ happyReceipt = FALSE
    /\ failureReceipt = FALSE
    /\ unresolvedReceipt = FALSE
    /\ boundaryReceipt = FALSE
    /\ recoveryReceipt = FALSE

InstallCross(nextPhase) ==
    /\ published' = TRUE
    /\ coverage' = "Complete"
    /\ graphNodes' = Canonical(<<WestNode, EastNode, UnconnectedNode>>)
    /\ graphEdges' = CrossEdges
    /\ graphTopology' = TopologyRows(CrossEdges)
    /\ graphTypedEdges' = TypedRows(CrossEdges)
    /\ phase' = nextPhase

AcceptCross ==
    /\ phase = "start"
    /\ MaxNodes >= 3
    /\ MaxEdges >= 2
    /\ InstallCross("accepted")
    /\ happyReceipt' = TRUE
    /\ UNCHANGED <<failureReceipt, unresolvedReceipt, boundaryReceipt, recoveryReceipt>>

InstallUnknown ==
    /\ phase = "accepted"
    /\ MaxNodes >= 1
    /\ MaxEdges >= 1
    /\ published' = TRUE
    /\ coverage' = "Partial"
    /\ graphNodes' = <<WestNode>>
    /\ graphEdges' = UnknownEdges
    /\ graphTopology' = TopologyRows(UnknownEdges)
    /\ graphTypedEdges' = TypedRows(UnknownEdges)
    /\ phase' = "unresolved"
    /\ unresolvedReceipt' = TRUE
    /\ UNCHANGED <<happyReceipt, failureReceipt, boundaryReceipt, recoveryReceipt>>

InstallMissingResolvedClaim ==
    /\ phase = "unresolved"
    /\ MaxNodes >= 1
    /\ MaxEdges >= 1
    /\ published' = TRUE
    /\ coverage' = "Partial"
    /\ graphNodes' = <<WestNode>>
    /\ graphEdges' = MissingClaimEdges
    /\ graphTopology' = TopologyRows(MissingClaimEdges)
    /\ graphTypedEdges' = TypedRows(MissingClaimEdges)
    /\ phase' = "partial-claim"
    /\ UNCHANGED <<happyReceipt, failureReceipt, unresolvedReceipt, boundaryReceipt, recoveryReceipt>>

RejectInvalidResolvedTarget ==
    /\ phase = "partial-claim"
    /\ published
    /\ coverage = "Partial"
    /\ graphEdges = MissingClaimEdges
    /\ UnknownResolvedClaimEdge.claim = "Resolved"
    /\ InvalidEdge.claim = "Resolved"
    /\ InvalidEdge.status = "VerifiedResolved"
    /\ ~Contains(<<WestNode>>, InvalidEdge.target)
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ coverage' = "None"
    /\ graphNodes' = <<>>
    /\ graphEdges' = <<>>
    /\ graphTopology' = <<>>
    /\ graphTypedEdges' = <<>>
    /\ failureReceipt' = TRUE
    /\ UNCHANGED <<happyReceipt, unresolvedReceipt, boundaryReceipt, recoveryReceipt>>

RecoverCross ==
    /\ phase = "rejected"
    /\ InstallCross("recovered")
    /\ recoveryReceipt' = TRUE
    /\ UNCHANGED <<happyReceipt, failureReceipt, unresolvedReceipt, boundaryReceipt>>

InstallSingleRegion ==
    /\ phase = "recovered"
    /\ MaxNodes >= 2
    /\ published' = TRUE
    /\ coverage' = "Complete"
    /\ graphNodes' = RecoveredSingleRegionNodes
    /\ graphEdges' = <<>>
    /\ graphTopology' = <<>>
    /\ graphTypedEdges' = <<>>
    /\ phase' = "boundary"
    /\ boundaryReceipt' = TRUE
    /\ UNCHANGED <<happyReceipt, failureReceipt, unresolvedReceipt, recoveryReceipt>>

Terminal ==
    /\ phase = "boundary"
    /\ UNCHANGED vars
Next == AcceptCross \/ InstallUnknown \/ InstallMissingResolvedClaim \/ RejectInvalidResolvedTarget \/ RecoverCross \/ InstallSingleRegion \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"start", "accepted", "unresolved", "partial-claim", "rejected", "recovered", "boundary"}
    /\ published \in BOOLEAN
    /\ coverage \in {"None", "Complete", "Partial"}
    /\ graphNodes \in Seq({WestNode, EastNode, UnconnectedNode, Node("333333333333", "us-east-1", "aws::s3::bucket", "bucket"), Node("333333333333", "us-east-1", "aws::s3::bucket", "second-bucket")})
    /\ Len(graphNodes) <= MaxNodes
    /\ (phase = "partial-claim" => ~Contains(graphNodes, UnknownResolvedClaimEdge.target))
    /\ (phase = "unresolved" => ~Contains(graphNodes, UnknownEdge.target))
    /\ graphEdges \in Seq({CrossEdge, UnknownEdge, UnknownResolvedClaimEdge})
    /\ Len(graphEdges) <= MaxEdges
    /\ graphTopology \in Seq({<<CrossEdge, "CrossRegion">>, <<UnknownEdge, "Unresolved">>, <<UnknownResolvedClaimEdge, "UnverifiedClaim">>})
    /\ graphTypedEdges \in Seq({TypedEdge(CrossEdge), TypedEdge(UnknownEdge), TypedEdge(UnknownResolvedClaimEdge)})
    /\ happyReceipt \in BOOLEAN
    /\ failureReceipt \in BOOLEAN
    /\ unresolvedReceipt \in BOOLEAN
    /\ boundaryReceipt \in BOOLEAN
    /\ recoveryReceipt \in BOOLEAN

ProjectionCoherent ==
    /\ (published =>
         /\ coverage \in {"Complete", "Partial"}
         /\ Len(graphNodes) <= MaxNodes
         /\ Len(graphEdges) <= MaxEdges
         /\ graphTopology = TopologyRows(graphEdges)
         /\ graphTypedEdges = TypedRows(graphEdges))
    /\ (~published =>
         /\ coverage = "None"
         /\ graphNodes = <<>>
         /\ graphEdges = <<>>
         /\ graphTopology = <<>>
         /\ graphTypedEdges = <<>>)
MembershipExact ==
    /\ SourcesPresent(graphEdges, graphNodes)
    /\ ResolvedTargetsPresent(graphEdges, graphNodes)
CrossRegionIdentityAndDuplicates ==
    phase \in {"accepted", "rejected", "recovered"} =>
        /\ (phase # "rejected" => coverage = "Complete")
        /\ (phase # "rejected" => graphNodes = <<WestNode, EastNode, UnconnectedNode>>)
        /\ (phase # "rejected" => graphEdges = CrossEdges)
        /\ (phase # "rejected" => Len(graphEdges) = 2)
        /\ (phase # "rejected" => graphEdges[1] = graphEdges[2])
        /\ (phase # "rejected" => Len(graphTopology) = 2)
        /\ (phase # "rejected" => graphTopology[1] = <<CrossEdge, "CrossRegion">>)
        /\ (phase # "rejected" => graphTopology[2] = <<CrossEdge, "CrossRegion">>)
UnresolvedIsNotSuccess ==
    phase = "unresolved" =>
        /\ coverage = "Partial"
        /\ graphEdges = UnknownEdges
        /\ graphEdges[1].claim = "Unresolved"
        /\ graphEdges[1].status = "Unresolved"
        /\ Len(graphTopology) = 1
        /\ graphTopology[1] = <<UnknownEdge, "Unresolved">>
        /\ graphTypedEdges = <<[tag |-> "None"]>>
        /\ graphNodes = <<WestNode>>
        /\ ~Contains(graphNodes, UnknownEdge.target)
PartialResolvedClaimIsNotSuccess ==
    phase = "partial-claim" =>
        /\ coverage = "Partial"
        /\ graphEdges = MissingClaimEdges
        /\ graphEdges[1].claim = "Resolved"
        /\ graphEdges[1].status = "UnverifiedClaim"
        /\ Len(graphTopology) = 1
        /\ graphTopology[1] = <<UnknownResolvedClaimEdge, "UnverifiedClaim">>
        /\ graphTypedEdges = <<[tag |-> "None"]>>
        /\ graphNodes = <<WestNode>>
        /\ ~Contains(graphNodes, UnknownResolvedClaimEdge.target)
RejectedPublicationIsEmpty ==
    phase = "rejected" =>
        /\ ~published
        /\ graphNodes = <<>>
        /\ graphEdges = <<>>
        /\ failureReceipt
SingleRegionIdentityExact ==
    phase = "boundary" =>
        /\ coverage = "Complete"
        /\ graphNodes = RecoveredSingleRegionNodes
        /\ graphNodes[1][1] = graphNodes[2][1]
        /\ graphNodes[1][2] = graphNodes[2][2]
        /\ graphNodes[1][3] = graphNodes[2][3]
        /\ graphNodes[1][4] = "bucket"
        /\ graphNodes[2][4] = "second-bucket"
        /\ graphNodes[1][4] # graphNodes[2][4]
        /\ Len(graphEdges) = 0
ResourceIdentityCanonical ==
    \A i \in 1..Len(graphNodes) :
        \A j \in 1..Len(graphNodes) : i < j => graphNodes[i] # graphNodes[j]
NoFabricatedResources ==
    \A i \in 1..Len(graphNodes) : graphNodes[i] \in {WestNode, EastNode, UnconnectedNode, Node("333333333333", "us-east-1", "aws::s3::bucket", "bucket"), Node("333333333333", "us-east-1", "aws::s3::bucket", "second-bucket")}

ReachedHappy == happyReceipt /\ phase \in {"accepted", "unresolved", "partial-claim", "rejected", "recovered", "boundary"}
ReachedFailure == failureReceipt /\ phase \in {"rejected", "recovered", "boundary"}
ReachedUnresolved == unresolvedReceipt /\ phase \in {"unresolved", "partial-claim", "rejected", "recovered", "boundary"}
ReachedBoundary == boundaryReceipt /\ phase = "boundary"
ReachedRecovery == recoveryReceipt /\ phase \in {"recovered", "boundary"}
NotReachedRecovery == ~ReachedRecovery
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedUnresolved
NotReachedBoundary == ~ReachedBoundary
====
