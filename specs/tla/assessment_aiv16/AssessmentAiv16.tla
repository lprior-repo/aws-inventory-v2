---- MODULE AssessmentAiv16 ----
EXTENDS FiniteSets, Naturals, Sequences, TLC
CONSTANT Scenario, MaxDepth, MaxNodes, MaxEdges, MaxVisits, MaxPaths, MaxGraphNodes, MaxGraphEdges, CompleteSnapshot, HasUnresolved
Source == <<"123456789012", "us-east-1", "aws::test::resource", 0>>
VARIABLES phase, nextCandidate, replays, route, routeEdgeIds, routeRelations, routeSources, routeEvidence, depth, visits, visitedNodes, nodesVisited, results, reportedCandidates, reportedComplete, truncated, truncation, current, unresolvedSteps
vars == <<phase, nextCandidate, replays, route, routeEdgeIds, routeRelations, routeSources, routeEvidence, depth, visits, visitedNodes, nodesVisited, results, reportedCandidates, reportedComplete, truncated, truncation, current, unresolvedSteps>>
Target == <<"123456789012", "us-east-1", "aws::test::resource", 1000>>
Middle == <<"123456789012", "us-east-1", "aws::test::resource", 2>>
Outside == <<"123456789012", "us-east-1", "aws::test::resource", 3>>
ForeignTarget == <<"123456789012", "us-west-2", "aws::test::resource", 1>>
NodeOne == <<"123456789012", "us-east-1", "aws::test::resource", 4>>
NodeTwo == <<"123456789012", "us-east-1", "aws::test::resource", 5>>
NodeThree == <<"123456789012", "us-east-1", "aws::test::resource", 6>>
HappyFirst == <<Source, Middle, "depends-on", "reviewed", 17, "verified">>
HappySecond == <<Middle, Target, "contains", "inferred", 42, "verified">>
PartialMissingEdge == <<Source, Outside, "references", "model", 99, "verified">>
UnresolvedClaimEdge == <<Source, Outside, "references", "model", 99, "unresolved">>
UnverifiedClaimEdge == <<Source, Target, "references", "model", 99, "unverified">>
ForeignTargetEdge == <<Source, ForeignTarget, "references", "model", 99, "verified">>
ResultEdge(i) == <<Source, Target, "depends-on", "reviewed", i, "verified">>
EdgeFirst == <<Source, NodeOne, "contains", "reviewed", 17, "verified">>
EdgeSecond == <<NodeOne, NodeTwo, "depends-on", "inferred", 42, "verified">>
EdgeThird == <<NodeTwo, NodeThree, "contains", "reviewed", 17, "verified">>
EdgeFourth == <<NodeThree, Target, "depends-on", "inferred", 42, "verified">>
DepthTargetEdge == <<NodeTwo, Target, "contains", "reviewed", 42, "verified">>
DepthCandidate == <<EdgeFirst, EdgeSecond, DepthTargetEdge>>
NodeTargetEdge == <<Source, Target, "depends-on", "reviewed", 17, "verified">>
NodeTargetCandidate == <<NodeTargetEdge>>
BranchNode(i) == <<"123456789012", "us-east-1", "aws::test::resource", 6 + i>>
BranchEdge(i) == <<Source, BranchNode(i), "contains", "reviewed", i, "verified">>
BranchNodes == {BranchNode(i) : i \in 1..499}
BranchEdges == {BranchEdge(i) : i \in 1..499}
BranchCount == IF Scenario = "nodes-below" THEN 497 ELSE IF Scenario = "nodes-exact" THEN 498 ELSE IF Scenario = "nodes-over" THEN 499 ELSE 0
BranchGraphNodes == {BranchNode(i) : i \in 1..BranchCount}
BranchGraphEdges == {BranchEdge(i) : i \in 1..BranchCount}
HappyCandidate == <<HappyFirst, HappySecond>>
EdgeCandidate == <<EdgeFirst, EdgeSecond, EdgeThird, EdgeFourth>>
PartialCandidate == <<PartialMissingEdge>>
UnknownCandidate == <<UnresolvedClaimEdge>>
UnverifiedCandidate == <<UnverifiedClaimEdge>>
ForeignCandidate == <<ForeignTargetEdge>>
VisitsCandidate == [i \in 1..(MaxVisits + 1) |-> <<UnresolvedClaimEdge>>]
ResultCandidates == [i \in 1..17 |-> <<ResultEdge(i)>>]
HappyNodes == {Source, Middle, Target}
EdgeNodes == {Source, NodeOne, NodeTwo, NodeThree, Target}
ResultNodes == {Source, Target}
HappyEdges == {HappyFirst, HappySecond}
PartialEdges == HappyEdges \cup {PartialMissingEdge}
EdgeEdges == {EdgeFirst, EdgeSecond, EdgeThird, EdgeFourth}
DepthNodes == {Source, NodeOne, NodeTwo, Target}
DepthEdges == {EdgeFirst, EdgeSecond, DepthTargetEdge}
ResultEdges == {ResultEdge(i) : i \in 1..17}
GraphLimitEdges == {ResultEdge(i) : i \in 1..2001}
Nodes == IF Scenario = "edge" THEN EdgeNodes ELSE IF Scenario \in {"results", "graph-limit"} THEN ResultNodes ELSE IF Scenario \in {"nodes-below", "nodes-exact", "nodes-over"} THEN {Source, Target} \cup BranchGraphNodes ELSE IF Scenario = "depth-exact" THEN DepthNodes ELSE IF Scenario = "unknown" \/ Scenario = "unverified" \/ Scenario = "foreign-target" \/ Scenario = "visits" THEN {Source, Target} ELSE HappyNodes
Edges == IF Scenario = "edge" THEN EdgeEdges ELSE IF Scenario \in {"nodes-below", "nodes-exact", "nodes-over"} THEN BranchGraphEdges \cup {NodeTargetEdge} ELSE IF Scenario = "depth-exact" THEN DepthEdges ELSE IF Scenario = "results" THEN ResultEdges ELSE IF Scenario = "graph-limit" THEN GraphLimitEdges ELSE IF Scenario = "visits" THEN {UnresolvedClaimEdge} ELSE IF Scenario = "partial" THEN PartialEdges ELSE IF Scenario = "unknown" /\ HasUnresolved THEN {UnresolvedClaimEdge} ELSE IF Scenario = "unverified" /\ HasUnresolved THEN {UnverifiedClaimEdge} ELSE IF Scenario = "foreign-target" /\ HasUnresolved THEN {ForeignTargetEdge} ELSE IF Scenario = "recovery" /\ replays = 1 THEN {UnresolvedClaimEdge} ELSE IF Scenario = "recovery" THEN HappyEdges \cup {UnresolvedClaimEdge} ELSE IF Scenario = "failure" THEN {} ELSE HappyEdges
Candidates == IF Scenario = "happy" THEN <<HappyCandidate>> ELSE IF Scenario = "edge" THEN <<EdgeCandidate>> ELSE IF Scenario \in {"nodes-below", "nodes-exact", "nodes-over"} THEN <<NodeTargetCandidate>> ELSE IF Scenario = "depth-exact" THEN <<DepthCandidate>> ELSE IF Scenario = "results" THEN ResultCandidates ELSE IF Scenario = "partial" THEN <<HappyCandidate, PartialCandidate>> ELSE IF Scenario = "failure" THEN <<>> ELSE IF Scenario = "unknown" /\ HasUnresolved THEN <<UnknownCandidate>> ELSE IF Scenario = "unverified" /\ HasUnresolved THEN <<UnverifiedCandidate>> ELSE IF Scenario = "foreign-target" /\ HasUnresolved THEN <<ForeignCandidate>> ELSE IF Scenario = "visits" THEN VisitsCandidate ELSE IF Scenario = "recovery" /\ replays = 0 THEN <<HappyCandidate>> ELSE IF Scenario = "recovery" /\ replays = 1 THEN <<UnknownCandidate>> ELSE IF Scenario = "recovery" /\ replays >= 2 THEN <<HappyCandidate>> ELSE IF Scenario = "replacement" THEN <<HappyCandidate>> ELSE <<>>
SearchCandidates == IF Scenario = "replacement" /\ replays > 0 THEN <<>> ELSE Candidates
EdgeFrom(edge) == edge[1]
EdgeTo(edge) == edge[2]
EdgeRelation(edge) == edge[3]
EdgeProvenance(edge) == edge[4]
EdgeEvidence(edge) == edge[5]
EdgeStatus(edge) == edge[6]
Relations == {"depends-on", "contains", "references"}
Provenances == {"reviewed", "inferred", "model"}
Statuses == {"verified", "unresolved", "unverified", "ambiguous"}
EvidenceIds == 1..2001
CandidatePath(candidate) ==
    <<EdgeFrom(candidate[1])>> \o [i \in 1..Len(candidate) |-> EdgeTo(candidate[i])]
NodesIn(candidate) == {CandidatePath(candidate)[i] : i \in 1..Len(CandidatePath(candidate))}
NodeUniverse == {Source, Target, Middle, Outside, ForeignTarget, NodeOne, NodeTwo, NodeThree} \cup BranchNodes
EdgeUniverse == EdgeEdges \cup DepthEdges \cup GraphLimitEdges \cup BranchEdges \cup {HappyFirst, HappySecond, NodeTargetEdge, PartialMissingEdge, UnresolvedClaimEdge, UnverifiedClaimEdge, ForeignTargetEdge}
SeqToSet(sequence) == {sequence[i] : i \in 1..Len(sequence)}
NodeIdentityMatches(left, right) ==
    left[1] = right[1] /\ left[2] = right[2] /\ left[3] = right[3] /\ left[4] = right[4]
RouteEdgesValid(path) ==
    /\ Len(path) >= 2
    /\ \A i \in 1..(Len(path) - 1) :
        \E edge \in Edges :
            /\ EdgeFrom(edge) = path[i]
            /\ EdgeTo(edge) = path[i + 1]
            /\ EdgeStatus(edge) = "verified"
            /\ NodeIdentityMatches(path[i], EdgeFrom(edge))
            /\ NodeIdentityMatches(path[i + 1], EdgeTo(edge))
RouteValid(path) ==
    /\ Head(path) = Source
    /\ path[Len(path)] = Target
    /\ RouteEdgesValid(path)
    /\ \A i \in 1..Len(path) :
        \A j \in 1..Len(path) : i # j => path[i] # path[j]
UnverifiedCandidateRejected == Scenario = "unverified" => Len(Candidates) = 1 /\ EdgeStatus(Candidates[1][1]) = "unverified"
ForeignTargetRejected == Scenario = "foreign-target" => ForeignTarget[2] # Target[2] /\ EdgeStatus(ForeignCandidate[1][1]) = "verified"
CandidateEvidenceValid(candidate) ==
    /\ Len(candidate) > 0
    /\ \A i \in 1..Len(candidate) :
        candidate[i] \in Edges
        /\ EdgeRelation(candidate[i]) \in Relations
        /\ EdgeProvenance(candidate[i]) \in Provenances
        /\ EdgeEvidence(candidate[i]) \in EvidenceIds
        /\ EdgeStatus(candidate[i]) = "verified"
    /\ \A i \in 1..(Len(candidate) - 1) :
        EdgeTo(candidate[i]) = EdgeFrom(candidate[i + 1])
Phases == {"ready", "searching", "published", "unknown"}
Bounded ==
    /\ Scenario \in {"happy", "partial", "edge", "depth-exact", "nodes-below", "nodes-exact", "nodes-over", "failure", "results", "graph-limit", "unknown", "unverified", "foreign-target", "visits", "recovery", "replacement"}
    /\ CompleteSnapshot \in BOOLEAN /\ HasUnresolved \in BOOLEAN
    /\ MaxGraphNodes = 2000 /\ MaxGraphEdges = 4000
    /\ Cardinality(NodeUniverse) <= MaxGraphNodes
    /\ Cardinality(Nodes) <= MaxGraphNodes
    /\ Cardinality(EdgeUniverse) <= MaxGraphEdges
    /\ (Scenario = "graph-limit" => MaxGraphEdges >= MaxEdges + 1)
    /\ (Scenario # "graph-limit" => MaxEdges <= MaxGraphEdges)
    /\ MaxDepth = 3 /\ MaxEdges = 2000
    /\ MaxNodes = 500
    /\ (Scenario = "nodes-below" => MaxNodes = 500)
    /\ MaxVisits = 2000 /\ MaxPaths = 16
    /\ MaxGraphNodes >= 4
    /\ MaxGraphEdges >= 4
    /\ (Scenario = "nodes-below" => Cardinality(Nodes) = 499)
    /\ (Scenario = "nodes-exact" => Cardinality(Nodes) = 500)
    /\ (Scenario = "nodes-over" => Cardinality(Nodes) = 501)
Init ==
    /\ Bounded
    /\ phase = "ready" /\ nextCandidate = 1 /\ replays = 0 /\ route = <<>>
    /\ routeEdgeIds = <<>> /\ routeRelations = <<>> /\ routeSources = <<>> /\ routeEvidence = <<>>
    /\ depth = 0 /\ visits = 0 /\ visitedNodes = {} /\ nodesVisited = 0 /\ results = 0 /\ reportedCandidates = <<>>
    /\ reportedComplete = FALSE /\ truncated = FALSE /\ truncation = "none" /\ current = "empty" /\ unresolvedSteps = <<>>
Start ==
    /\ phase = "ready" /\ Cardinality(Edges) <= MaxEdges
    /\ phase' = "searching" /\ nextCandidate' = 1
    /\ route' = <<>> /\ routeEdgeIds' = <<>> /\ routeRelations' = <<>> /\ routeSources' = <<>> /\ routeEvidence' = <<>>
    /\ depth' = 0 /\ visits' = 0 /\ visitedNodes' = {Source} /\ nodesVisited' = 1 /\ results' = 0 /\ reportedCandidates' = <<>>
    /\ reportedComplete' = FALSE /\ truncated' = FALSE /\ truncation' = "none" /\ current' = "empty" /\ unresolvedSteps' = <<>>
    /\ UNCHANGED replays
AcceptCandidate ==
    /\ phase = "searching" /\ nextCandidate <= Len(SearchCandidates)
    /\ LET candidate == SearchCandidates[nextCandidate] IN
        /\ CandidateEvidenceValid(candidate)
        /\ RouteValid(CandidatePath(candidate))
        /\ (Scenario \notin {"nodes-below", "nodes-exact", "nodes-over"} \/ visits = BranchCount)
        /\ Len(candidate) <= MaxDepth
        /\ Cardinality(visitedNodes \cup NodesIn(candidate)) <= MaxNodes
        /\ visits + Len(candidate) <= MaxVisits
        /\ results < MaxPaths
        /\ phase' = "searching" /\ nextCandidate' = nextCandidate + 1
        /\ route' = CandidatePath(candidate) /\ routeEdgeIds' = candidate
        /\ routeRelations' = [i \in 1..Len(candidate) |-> EdgeRelation(candidate[i])]
        /\ routeSources' = [i \in 1..Len(candidate) |-> EdgeProvenance(candidate[i])]
        /\ routeEvidence' = [i \in 1..Len(candidate) |-> EdgeEvidence(candidate[i])]
        /\ depth' = Len(candidate) /\ visits' = visits + Len(candidate)
        /\ visitedNodes' = visitedNodes \cup NodesIn(candidate)
        /\ nodesVisited' = Cardinality(visitedNodes \cup NodesIn(candidate))
        /\ results' = results + 1 /\ reportedCandidates' = Append(reportedCandidates, candidate)
        /\ truncation' = "none"
        /\ reportedComplete' = FALSE /\ truncated' = FALSE /\ current' = "paths"
        /\ unresolvedSteps' = unresolvedSteps /\ UNCHANGED replays
ExploreBranch ==
    /\ phase = "searching" /\ Scenario \in {"nodes-below", "nodes-exact", "nodes-over"}
    /\ visits < BranchCount
    /\ BranchEdge(visits + 1) \in Edges
    /\ BranchNode(visits + 1) \notin visitedNodes
    /\ nodesVisited < MaxNodes
    /\ phase' = "searching" /\ visits' = visits + 1
    /\ visitedNodes' = visitedNodes \cup {BranchNode(visits + 1)}
    /\ nodesVisited' = Cardinality(visitedNodes')
    /\ UNCHANGED <<nextCandidate, replays, route, routeEdgeIds, routeRelations,
        routeSources, routeEvidence, depth, results, reportedCandidates, reportedComplete,
        truncated, truncation, current, unresolvedSteps>>
SkipCandidateLimit ==
    /\ phase = "searching" /\ nextCandidate <= Len(SearchCandidates) /\ visits = MaxVisits
    /\ Scenario \in {"unknown", "unverified", "foreign-target", "partial", "visits"}
    /\ LET candidate == SearchCandidates[nextCandidate] IN
        /\ Len(candidate) = 1 /\ candidate[1] \in Edges
        /\ EdgeFrom(candidate[1]) \in Nodes
        /\ EdgeStatus(candidate[1]) \in {"unresolved", "unverified", "ambiguous"}
    /\ phase' = "published" /\ truncated' = TRUE /\ truncation' = "visits"
    /\ current' = "partial" /\ reportedComplete' = FALSE
    /\ UNCHANGED <<nextCandidate, replays, route, routeEdgeIds, routeRelations,
        routeSources, routeEvidence, depth, visits, visitedNodes, nodesVisited,
        results, reportedCandidates, unresolvedSteps>>
SkipCandidate ==
    /\ phase = "searching" /\ nextCandidate <= Len(SearchCandidates) /\ visits < MaxVisits
    /\ Scenario \in {"partial", "unknown", "unverified", "foreign-target", "visits", "recovery"}
    /\ LET candidate == SearchCandidates[nextCandidate] IN
        /\ Len(candidate) = 1 /\ candidate[1] \in Edges
        /\ ((EdgeStatus(candidate[1]) = "verified" /\ EdgeFrom(candidate[1]) \in Nodes /\ EdgeTo(candidate[1]) \notin Nodes)
            \/ (EdgeStatus(candidate[1]) \in {"unresolved", "unverified", "ambiguous"} /\ EdgeFrom(candidate[1]) \in Nodes))
        /\ (Scenario = "partial" => candidate[1] \in PartialEdges)
        /\ (Scenario = "unknown" => candidate[1] = UnresolvedClaimEdge)
        /\ (Scenario = "unverified" => candidate[1] = UnverifiedClaimEdge)
        /\ (Scenario = "foreign-target" => candidate[1] = ForeignTargetEdge)
        /\ (Scenario = "recovery" => candidate[1] = UnresolvedClaimEdge)
        /\ nextCandidate' = nextCandidate + 1 /\ visits' = visits + 1
        /\ unresolvedSteps' = IF candidate[1] \in SeqToSet(unresolvedSteps) THEN unresolvedSteps ELSE Append(unresolvedSteps, candidate[1])
        /\ phase' = IF nextCandidate = Len(SearchCandidates)
            THEN IF results > 0 THEN "published"
                ELSE IF CompleteSnapshot /\ Len(unresolvedSteps') = 0 THEN "published" ELSE "unknown"
            ELSE "searching"
        /\ current' = IF nextCandidate = Len(SearchCandidates)
            THEN IF results > 0 THEN "paths"
                ELSE IF CompleteSnapshot /\ Len(unresolvedSteps') = 0 THEN "no-path" ELSE "unknown"
            ELSE current
        /\ reportedComplete' = IF nextCandidate = Len(SearchCandidates)
            THEN CompleteSnapshot /\ Len(unresolvedSteps') = 0 ELSE FALSE
        /\ UNCHANGED <<replays, route, routeEdgeIds, routeRelations, routeSources, routeEvidence, depth, visitedNodes, nodesVisited, results, reportedCandidates, truncated, truncation>>
CutDepth ==
    /\ phase = "searching" /\ nextCandidate <= Len(SearchCandidates)
    /\ LET candidate == SearchCandidates[nextCandidate] IN
        /\ CandidateEvidenceValid(candidate) /\ RouteValid(CandidatePath(candidate)) /\ Len(candidate) > MaxDepth
        /\ phase' = "published" /\ truncated' = TRUE /\ truncation' = "depth" /\ reportedComplete' = FALSE /\ current' = "partial"
        /\ UNCHANGED <<nextCandidate, replays, route, routeEdgeIds, routeRelations, routeSources, routeEvidence, depth, visits, visitedNodes, nodesVisited, results, reportedCandidates, unresolvedSteps>>
CutNodes ==
    /\ phase = "searching" /\ nextCandidate <= Len(SearchCandidates)
    /\ LET candidate == SearchCandidates[nextCandidate] IN
        /\ CandidateEvidenceValid(candidate) /\ RouteValid(CandidatePath(candidate)) /\ Len(candidate) <= MaxDepth
        /\ Cardinality(visitedNodes \cup NodesIn(candidate)) > MaxNodes
        /\ phase' = "published" /\ truncated' = TRUE /\ truncation' = "nodes" /\ reportedComplete' = FALSE /\ current' = "partial"
        /\ UNCHANGED <<nextCandidate, replays, route, routeEdgeIds, routeRelations, routeSources, routeEvidence, depth, visits, visitedNodes, nodesVisited, results, reportedCandidates, unresolvedSteps>>
CutEdges ==
    /\ phase = "ready" /\ Cardinality(Edges) > MaxEdges
    /\ phase' = "published" /\ truncated' = TRUE /\ truncation' = "edges" /\ reportedComplete' = FALSE /\ current' = "partial"
    /\ route' = <<>> /\ routeEdgeIds' = <<>> /\ routeRelations' = <<>> /\ routeSources' = <<>> /\ routeEvidence' = <<>>
    /\ depth' = 0 /\ visits' = 0 /\ visitedNodes' = {} /\ nodesVisited' = 0 /\ results' = 0 /\ reportedCandidates' = <<>>
    /\ unresolvedSteps' = <<>>
    /\ UNCHANGED <<nextCandidate, replays>>
CutVisits ==
    /\ phase = "searching" /\ nextCandidate <= Len(SearchCandidates)
    /\ LET candidate == SearchCandidates[nextCandidate] IN
        /\ ((CandidateEvidenceValid(candidate) /\ Len(candidate) <= MaxDepth /\ visits + Len(candidate) > MaxVisits)
            \/ (Len(candidate) = 1 /\ candidate[1] \in Edges /\ visits = MaxVisits))
        /\ phase' = "published" /\ truncated' = TRUE /\ truncation' = "visits" /\ reportedComplete' = FALSE /\ current' = "partial"
        /\ UNCHANGED <<nextCandidate, replays, route, routeEdgeIds, routeRelations, routeSources, routeEvidence, depth, visits, visitedNodes, nodesVisited, results, reportedCandidates, unresolvedSteps>>
CutPaths ==
    /\ phase = "searching" /\ nextCandidate <= Len(SearchCandidates) /\ results = MaxPaths
    /\ LET candidate == SearchCandidates[nextCandidate] IN
        /\ CandidateEvidenceValid(candidate)
        /\ RouteValid(CandidatePath(candidate))
        /\ Len(candidate) <= MaxDepth
        /\ Cardinality(visitedNodes \cup NodesIn(candidate)) <= MaxNodes
        /\ visits + Len(candidate) <= MaxVisits
    /\ phase' = "published" /\ truncated' = TRUE /\ truncation' = "results" /\ reportedComplete' = FALSE /\ current' = "partial"
    /\ UNCHANGED <<nextCandidate, replays, route, routeEdgeIds, routeRelations, routeSources, routeEvidence, depth, visits, visitedNodes, nodesVisited, results, reportedCandidates, unresolvedSteps>>
CompleteSearch ==
    /\ phase = "searching" /\ nextCandidate > Len(SearchCandidates)
    /\ phase' = IF results > 0 THEN "published" ELSE IF CompleteSnapshot /\ Len(unresolvedSteps) = 0 THEN "published" ELSE "unknown"
    /\ current' = IF results > 0 THEN "paths" ELSE IF CompleteSnapshot /\ Len(unresolvedSteps) = 0 THEN "no-path" ELSE "unknown"
    /\ reportedComplete' = CompleteSnapshot /\ Len(unresolvedSteps) = 0 /\ ~truncated
    /\ UNCHANGED <<nextCandidate, replays, route, routeEdgeIds, routeRelations, routeSources, routeEvidence, depth, visits, visitedNodes, nodesVisited, results, reportedCandidates, truncated, truncation, unresolvedSteps>>
Replay ==
    /\ phase \in {"published", "unknown"}
    /\ phase' = "ready" /\ nextCandidate' = 1
    /\ replays' = IF Scenario \in {"recovery", "replacement"} THEN replays + 1 ELSE replays
    /\ route' = <<>> /\ routeEdgeIds' = <<>> /\ routeRelations' = <<>> /\ routeSources' = <<>> /\ routeEvidence' = <<>>
    /\ depth' = 0 /\ visits' = 0 /\ visitedNodes' = {Source} /\ nodesVisited' = 1 /\ results' = 0 /\ reportedCandidates' = <<>>
    /\ reportedComplete' = FALSE /\ truncated' = FALSE /\ truncation' = "none" /\ current' = "empty" /\ unresolvedSteps' = <<>>
Terminal == phase \in {"published", "unknown"} /\ UNCHANGED vars
Next == Start \/ CutEdges \/ ExploreBranch \/ AcceptCandidate \/ SkipCandidate \/ SkipCandidateLimit \/ CutDepth \/ CutNodes \/ CutVisits \/ CutPaths \/ CompleteSearch \/ Replay \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in Phases /\ nextCandidate \in 1..(Len(Candidates) + 1) /\ replays \in Nat
    /\ route \in Seq(NodeUniverse) /\ Len(route) <= MaxDepth + 1
    /\ routeEdgeIds \in Seq(EdgeUniverse) /\ Len(routeEdgeIds) <= MaxDepth
    /\ depth \in 0..MaxDepth /\ visits \in 0..MaxVisits /\ visitedNodes \subseteq Nodes /\ nodesVisited = Cardinality(visitedNodes) /\ nodesVisited \in 0..MaxNodes /\ results \in 0..MaxPaths
    /\ reportedCandidates \in Seq(Seq(EdgeUniverse)) /\ Len(reportedCandidates) = results
    /\ \A i \in 1..Len(reportedCandidates) : CandidateEvidenceValid(reportedCandidates[i])
    /\ reportedComplete \in BOOLEAN
    /\ truncation \in {"none", "depth", "nodes", "edges", "visits", "results"}
    /\ routeRelations \in Seq(Relations) /\ routeSources \in Seq(Provenances) /\ routeEvidence \in Seq(EvidenceIds)
    /\ truncated \in BOOLEAN /\ current \in {"empty", "paths", "partial", "no-path", "unknown"}
    /\ unresolvedSteps \in Seq(Edges) /\ Len(unresolvedSteps) <= 1
    /\ \A i \in 1..Len(unresolvedSteps) :
        /\ unresolvedSteps[i] \in Edges
        /\ (EdgeStatus(unresolvedSteps[i]) \in {"unresolved", "unverified", "ambiguous"}
            \/ (EdgeStatus(unresolvedSteps[i]) = "verified" /\ EdgeTo(unresolvedSteps[i]) \notin Nodes))
ValidPublishedPath == current = "paths" => RouteValid(route) /\ depth = Len(route) - 1
PathEvidenceAligned == current \in {"paths", "partial"} /\ results > 0 =>
    /\ Len(route) = depth + 1
    /\ Len(routeEdgeIds) = depth /\ Len(routeRelations) = depth
    /\ Len(routeSources) = depth /\ Len(routeEvidence) = depth
    /\ RouteValid(route)
    /\ \A i \in 1..depth :
        /\ routeEdgeIds[i] \in Edges
        /\ route[i] = EdgeFrom(routeEdgeIds[i]) /\ route[i + 1] = EdgeTo(routeEdgeIds[i])
        /\ <<routeRelations[i], routeSources[i], routeEvidence[i]>>
            = <<EdgeRelation(routeEdgeIds[i]), EdgeProvenance(routeEdgeIds[i]), EdgeEvidence(routeEdgeIds[i])>>
        /\ EdgeStatus(routeEdgeIds[i]) = "verified"
ReportMatchesAcceptedEdges == results > 0 =>
    /\ Len(reportedCandidates) = results
    /\ routeEdgeIds = reportedCandidates[Len(reportedCandidates)]
    /\ \A i \in 1..Len(reportedCandidates) :
        /\ CandidateEvidenceValid(reportedCandidates[i])
        /\ RouteValid(CandidatePath(reportedCandidates[i]))
        /\ Len(reportedCandidates[i]) <= MaxDepth
NoFabricatedPath == current = "no-path" =>
    results = 0 /\ reportedCandidates = <<>> /\ route = <<>> /\ routeEdgeIds = <<>> /\ routeRelations = <<>>
    /\ routeSources = <<>> /\ routeEvidence = <<>> /\ Len(unresolvedSteps) = 0 /\ CompleteSnapshot
UnknownHasNoStalePath == current = "unknown" =>
    results = 0 /\ reportedCandidates = <<>> /\ route = <<>> /\ routeEdgeIds = <<>> /\ routeRelations = <<>>
    /\ routeSources = <<>> /\ routeEvidence = <<>> /\ ~reportedComplete
UnknownHasExplanation == current = "unknown" /\ HasUnresolved => Len(unresolvedSteps) > 0
BoundedPartial == truncated => phase = "published" /\ current = "partial" /\ ~reportedComplete /\ truncation \in {"depth", "nodes", "edges", "visits", "results"}
NoFalseCompleteness == reportedComplete =>
    CompleteSnapshot /\ Len(unresolvedSteps) = 0 /\ ~truncated /\ current \in {"paths", "no-path"}
ReportedCompletenessExact == phase \in {"published", "unknown"} =>
    reportedComplete = (CompleteSnapshot /\ Len(unresolvedSteps) = 0 /\ ~truncated /\ current \in {"paths", "no-path"})
UnknownNotNegative == (Len(unresolvedSteps) > 0 \/ ~CompleteSnapshot) => current # "no-path"
PublicationFresh == phase = "ready" => truncation = "none" /\
    current = "empty" /\ route = <<>> /\ routeEdgeIds = <<>> /\ routeRelations = <<>>
    /\ routeSources = <<>> /\ routeEvidence = <<>> /\ results = 0 /\ reportedCandidates = <<>>
    /\ ~reportedComplete /\ unresolvedSteps = <<>>
ReachSuccess == Scenario \in {"happy", "recovery"} /\ current = "paths" /\ results = 1 /\ ~truncated
ReachFailure == Scenario = "failure" /\ current = "no-path" /\ results = 0
ReachUnknown == Scenario = "unknown" /\ current = "unknown" /\ results = 0 /\ Len(unresolvedSteps) = 1
ReachUnverified == Scenario = "unverified" /\ current = "unknown" /\ results = 0 /\ Len(unresolvedSteps) = 1 /\ EdgeStatus(unresolvedSteps[1]) = "unverified"
ReachForeignTarget == Scenario = "foreign-target" /\ current = "unknown" /\ results = 0 /\ Len(unresolvedSteps) = 1 /\ EdgeTo(unresolvedSteps[1]) = ForeignTarget /\ ForeignTarget[2] # Target[2]
ReachEdge == Scenario = "edge" /\ current = "partial" /\ truncated
ReachResults == Scenario = "results" /\ current = "partial" /\ truncated /\ results = MaxPaths
ReachVisits == Scenario = "visits" /\ current = "partial" /\ truncated /\ visits = MaxVisits
ReachGraphLimit == Scenario = "graph-limit" /\ current = "partial" /\ truncated /\ truncation = "edges" /\ Cardinality(Edges) = MaxEdges + 1
ReachDepthExact == Scenario = "depth-exact" /\ current = "paths" /\ depth = MaxDepth /\ Len(route) = MaxDepth + 1
ReachNodesBelow == Scenario = "nodes-below" /\ current = "paths" /\ nodesVisited = 499 /\ ~truncated
ReachNodesExact == Scenario = "nodes-exact" /\ current = "paths" /\ nodesVisited = MaxNodes /\ ~truncated
ReachNodesOver == Scenario = "nodes-over" /\ current = "partial" /\ nodesVisited = MaxNodes /\ truncated /\ truncation = "nodes"
ReachPartialReport == Scenario = "partial" /\ current = "paths" /\ results = 1 /\ Len(unresolvedSteps) = 1 /\ ~reportedComplete
ReachRecovery == Scenario = "recovery" /\ replays = 2 /\ current = "paths" /\ results = 1 /\ Len(unresolvedSteps) = 0 /\ route = CandidatePath(HappyCandidate)
ReachRecoveryAdverse == Scenario = "recovery" /\ replays = 1 /\ current = "unknown" /\ results = 0 /\ Len(unresolvedSteps) = 1 /\ route = <<>>
ReachReplacement == Scenario = "replacement" /\ replays = 1 /\ current = "no-path" /\ results = 0 /\ reportedCandidates = <<>> /\ route = <<>> /\ routeEdgeIds = <<>> /\ routeRelations = <<>> /\ routeSources = <<>> /\ routeEvidence = <<>>
NoRouteWithoutResults == results = 0 => route = <<>> /\ routeEdgeIds = <<>> /\ routeRelations = <<>> /\ routeSources = <<>> /\ routeEvidence = <<>>
NoStaleRouteAfterReplacement == Scenario = "replacement" /\ replays > 0 /\ results = 0 /\ current = "no-path" => route = <<>> /\ routeEdgeIds = <<>> /\ reportedCandidates = <<>>
NotReachedHappy == ~ReachSuccess
NotReachedFailure == ~ReachFailure
NotReachedUnknown == ~ReachUnknown
NotReachedUnverified == ~ReachUnverified
NotReachedForeignTarget == ~ReachForeignTarget
NotReachedEdge == ~ReachEdge
NotReachedResults == ~ReachResults
NotReachedVisits == ~ReachVisits
NotReachedDepthExact == ~ReachDepthExact
NotReachedGraphLimit == ~ReachGraphLimit
NotReachedNodesBelow == ~ReachNodesBelow
NotReachedNodesExact == ~ReachNodesExact
NotReachedNodesOver == ~ReachNodesOver
NotReachedPartialReport == ~ReachPartialReport
NotReachedRecovery == ~ReachRecovery
NotReachedRecoveryAdverse == ~ReachRecoveryAdverse
NotReachedReplacement == ~ReachReplacement
====
