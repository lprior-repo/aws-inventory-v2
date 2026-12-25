---- MODULE AssessmentAiv14 ----
EXTENDS Naturals, FiniteSets
CONSTANTS MaxCalls, Threshold, TargetAccount, TargetRegion, TargetKind,
    Nodes1, Nodes2, Edges1, Edges2, Evidence1, Evidence2, Coverage1, Coverage2
VARIABLES calls, consumed, apiResult, firstResult, observed
vars == <<calls, consumed, apiResult, firstResult, observed>>

NodeIds == {"node-a", "node-b", "node-c", "node-outsider", "node-other-kind", "missing-target"}
AccountIds == {"123456789012", "210987654321"}
Regions == {"us-east-1", "us-west-2"}
Kinds == {"aws::ec2::instance", "aws::s3::bucket"}
AllTuples == AccountIds \X Regions \X Kinds \X NodeIds
ResourceIdentities == {<<t[1], t[2], t[3], t[4]>> : t \in AllTuples}
EvidenceStates == {"Fresh", "Stale", "Partial", "NoCoverage", "Unreadable"}
SnapshotCoverages == {"Complete", "Partial"}
EdgeIds == {"edge-resolved", "edge-unresolved"}
EvidenceIds == {"fact-a", "fact-b", "fact-c"}
NotCalled == [variant |-> "NotCalled"]
TargetScope == [account |-> TargetAccount, region |-> TargetRegion, kind |-> TargetKind]

NodeIdentity(node) == <<node.account, node.region, node.kind, node.id>>
NodeIdentitySet(nodes) == {NodeIdentity(node) : node \in nodes}
TargetMembers(nodes) == {node \in nodes :
    node.account = TargetAccount /\ node.region = TargetRegion /\
        node.kind = TargetKind}
MemberIds(nodes) == NodeIdentitySet(TargetMembers(nodes))
PassthroughIds(nodes) == NodeIdentitySet(nodes \ TargetMembers(nodes))
EdgeIdSet(edges) == {edge.id : edge \in edges}
EvidenceIdSet(rows) == {row.id : row \in rows}
EvidenceIdsFor(rows, status) == {row.id : row \in {r \in rows : r.coverage = status}}
EvidenceSummary(rows) ==
    [fresh |-> Cardinality(EvidenceIdsFor(rows, "Fresh")),
     stale |-> Cardinality(EvidenceIdsFor(rows, "Stale")),
     partial |-> Cardinality(EvidenceIdsFor(rows, "Partial")),
     no_coverage |-> Cardinality(EvidenceIdsFor(rows, "NoCoverage")),
     unreadable |-> Cardinality(EvidenceIdsFor(rows, "Unreadable"))]
UnresolvedEdges(edges) == {edge \in edges : edge.resolution = "Unresolved"}
UnresolvedEdgeIds(edges) == {edge.id : edge \in UnresolvedEdges(edges)}
NonFreshEvidenceIds(rows) == {row.id : row \in {r \in rows : r.coverage # "Fresh"}}

AggregateResult(nodes, edges, rows, coverage) ==
    LET members == TargetMembers(nodes)
        memberIds == NodeIdentitySet(members)
        unresolved == UnresolvedEdges(edges)
        nonFresh == NonFreshEvidenceIds(rows)
        incomplete == coverage # "Complete" \/ nonFresh # {}
        qualified == incomplete \/ unresolved # {}
    IN IF Cardinality(members) > Threshold
       THEN [variant |-> "Aggregate",
             status |-> IF qualified THEN "Qualified" ELSE "Success",
             aggregate_id |-> TargetScope,
             snapshot_coverage |-> coverage,
             member_ids |-> memberIds,
             member_count |-> Cardinality(members),
             passthrough_node_ids |-> PassthroughIds(nodes),
             evidence_ids |-> EvidenceIdSet(rows),
             evidence_rows |-> rows,
             evidence_summary |-> EvidenceSummary(rows),
             incomplete_evidence_ids |-> nonFresh,
             incomplete_evidence |-> incomplete,
             edge_ids |-> EdgeIdSet(edges),
             edges |-> edges,
             unresolved_edge_ids |-> UnresolvedEdgeIds(edges),
             unresolved_edges |-> unresolved]
       ELSE [variant |-> "Identity",
             status |-> "Identity",
             snapshot_coverage |-> coverage,
             node_ids |-> NodeIdentitySet(nodes),
             evidence_ids |-> EvidenceIdSet(rows),
             evidence_rows |-> rows,
             edge_ids |-> EdgeIdSet(edges),
             edges |-> edges]

Result1 == AggregateResult(Nodes1, Edges1, Evidence1, Coverage1)
Result2 == AggregateResult(Nodes2, Edges2, Evidence2, Coverage2)
ResultDomain == {NotCalled, Result1, Result2}

NodeShape(node) == node \in [id : NodeIds,
    account : AccountIds, region : Regions, kind : Kinds]
EdgeShape(edge) == edge \in [id : EdgeIds, source : ResourceIdentities,
    target : ResourceIdentities, resolution : {"Resolved", "Unresolved"}]
EvidenceShape(row) == row \in [id : EvidenceIds, coverage : EvidenceStates]
InputOK(nodes, edges, rows, coverage) ==
    /\ coverage \in SnapshotCoverages
    /\ Cardinality(nodes) <= 5
    /\ \A node \in nodes : NodeShape(node)
    /\ Cardinality(NodeIdentitySet(nodes)) = Cardinality(nodes)
    /\ Cardinality(edges) <= 2
    /\ \A edge \in edges :
        /\ EdgeShape(edge)
        /\ edge.source \in NodeIdentitySet(nodes)
        /\ (edge.resolution = "Resolved" => edge.target \in NodeIdentitySet(nodes))
    /\ Cardinality(EdgeIdSet(edges)) = Cardinality(edges)
    /\ Cardinality(rows) <= 3
    /\ \A row \in rows : EvidenceShape(row)
    /\ Cardinality(EvidenceIdSet(rows)) = Cardinality(rows)

Init ==
    /\ calls = 0
    /\ consumed = 0
    /\ apiResult = NotCalled
    /\ firstResult = NotCalled
    /\ observed = NotCalled

EvaluateFirst ==
    /\ calls = 0
    /\ consumed = 0
    /\ calls' = 1
    /\ apiResult' = Result1
    /\ firstResult' = Result1
    /\ UNCHANGED <<consumed, observed>>

ConsumeFirst ==
    /\ calls = 1
    /\ consumed = 0
    /\ consumed' = 1
    /\ observed' = apiResult
    /\ UNCHANGED <<calls, apiResult, firstResult>>

EvaluateSecond ==
    /\ MaxCalls = 2
    /\ calls = 1
    /\ consumed = 1
    /\ calls' = 2
    /\ apiResult' = Result2
    /\ UNCHANGED <<consumed, firstResult, observed>>

ConsumeSecond ==
    /\ calls = 2
    /\ consumed = 1
    /\ consumed' = 2
    /\ observed' = apiResult
    /\ UNCHANGED <<calls, apiResult, firstResult>>

Done == calls > 0 /\ consumed = calls /\ UNCHANGED vars
Next == EvaluateFirst \/ ConsumeFirst \/ EvaluateSecond \/ ConsumeSecond \/ Done
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ MaxCalls \in {1, 2}
    /\ Threshold \in 1..3
    /\ TargetAccount \in AccountIds
    /\ TargetRegion \in Regions
    /\ TargetKind \in Kinds
    /\ InputOK(Nodes1, Edges1, Evidence1, Coverage1)
    /\ InputOK(Nodes2, Edges2, Evidence2, Coverage2)
    /\ calls \in 0..MaxCalls
    /\ consumed \in 0..calls
    /\ apiResult \in ResultDomain
    /\ firstResult \in ResultDomain
    /\ observed \in ResultDomain

ResultMatchesCallHistory ==
    /\ (calls = 0 =>
        apiResult = NotCalled /\ firstResult = NotCalled /\ observed = NotCalled)
    /\ (calls = 1 =>
        /\ firstResult = Result1
        /\ apiResult = Result1
        /\ (consumed = 0 => observed = NotCalled)
        /\ (consumed = 1 => observed = Result1))
    /\ (calls = 2 =>
        /\ firstResult = Result1
        /\ apiResult = Result2
        /\ (consumed = 1 => observed = Result1)
        /\ (consumed = 2 => observed = Result2))

AggregateFaithful(result, nodes, edges, rows, coverage) ==
    IF Cardinality(TargetMembers(nodes)) > Threshold
    THEN
        LET members == NodeIdentitySet(TargetMembers(nodes))
            nonFresh == NonFreshEvidenceIds(rows)
            unresolved == UnresolvedEdges(edges)
            incomplete == coverage # "Complete" \/ nonFresh # {}
            qualified == incomplete \/ unresolved # {}
        IN /\ result.variant = "Aggregate"
           /\ result.aggregate_id = TargetScope
           /\ result.snapshot_coverage = coverage
           /\ result.member_ids = members
           /\ result.member_count = Cardinality(members)
           /\ result.passthrough_node_ids = PassthroughIds(nodes)
           /\ result.evidence_ids = EvidenceIdSet(rows)
           /\ result.evidence_rows = rows
           /\ result.evidence_summary = EvidenceSummary(rows)
           /\ result.incomplete_evidence_ids = nonFresh
           /\ result.incomplete_evidence = incomplete
           /\ result.edge_ids = EdgeIdSet(edges)
           /\ result.edges = edges
           /\ result.unresolved_edge_ids = UnresolvedEdgeIds(edges)
           /\ result.unresolved_edges = unresolved
           /\ result.status = IF qualified THEN "Qualified" ELSE "Success"
    ELSE
        /\ result.variant = "Identity"
        /\ result.status = "Identity"
        /\ result.snapshot_coverage = coverage
        /\ result.node_ids = NodeIdentitySet(nodes)
        /\ result.evidence_ids = EvidenceIdSet(rows)
        /\ result.evidence_rows = rows
        /\ result.edge_ids = EdgeIdSet(edges)
        /\ result.edges = edges

PublishedResultFaithful ==
    /\ (calls = 1 => AggregateFaithful(apiResult, Nodes1, Edges1, Evidence1, Coverage1))
    /\ (calls = 2 => AggregateFaithful(apiResult, Nodes2, Edges2, Evidence2, Coverage2))
ObservedResultFaithful ==
    /\ (consumed = 1 => AggregateFaithful(observed, Nodes1, Edges1, Evidence1, Coverage1))
    /\ (consumed = 2 => AggregateFaithful(observed, Nodes2, Edges2, Evidence2, Coverage2))

NoUnverifiedSuccess ==
    /\ (calls = 1 /\ apiResult.variant = "Aggregate" /\ apiResult.status = "Success" =>
        /\ apiResult.unresolved_edges = {}
        /\ apiResult.incomplete_evidence = FALSE)
    /\ (calls = 2 /\ apiResult.variant = "Aggregate" /\ apiResult.status = "Success" =>
        /\ apiResult.unresolved_edges = {}
        /\ apiResult.incomplete_evidence = FALSE)
    /\ (consumed = 1 /\ observed.variant = "Aggregate" /\ observed.status = "Success" =>
        /\ observed.unresolved_edges = {}
        /\ observed.incomplete_evidence = FALSE)
    /\ (consumed = 2 /\ observed.variant = "Aggregate" /\ observed.status = "Success" =>
        /\ observed.unresolved_edges = {}
        /\ observed.incomplete_evidence = FALSE)

BelowThresholdIsIdentity ==
    /\ (calls = 1 /\ Cardinality(TargetMembers(Nodes1)) <= Threshold =>
        AggregateFaithful(apiResult, Nodes1, Edges1, Evidence1, Coverage1))
    /\ (calls = 2 /\ Cardinality(TargetMembers(Nodes2)) <= Threshold =>
        AggregateFaithful(apiResult, Nodes2, Edges2, Evidence2, Coverage2))
    /\ (consumed = 1 /\ Cardinality(TargetMembers(Nodes1)) <= Threshold =>
        AggregateFaithful(observed, Nodes1, Edges1, Evidence1, Coverage1))
    /\ (consumed = 2 /\ Cardinality(TargetMembers(Nodes2)) <= Threshold =>
        AggregateFaithful(observed, Nodes2, Edges2, Evidence2, Coverage2))

ExpectedMemberIds == {
    <<TargetAccount, TargetRegion, "aws::ec2::instance", "node-a">>,
    <<TargetAccount, TargetRegion, "aws::ec2::instance", "node-b">>,
    <<TargetAccount, TargetRegion, "aws::ec2::instance", "node-c">>}
ExpectedOutsiderIds == {
    <<"210987654321", TargetRegion, "aws::s3::bucket", "node-outsider">>,
    <<TargetAccount, TargetRegion, "aws::s3::bucket", "node-other-kind">>}
ReachedHappy ==
    /\ MaxCalls = 1
    /\ calls = 1
    /\ consumed = 1
    /\ TargetMembers(Nodes1) # {}
    /\ MemberIds(Nodes1) = ExpectedMemberIds
    /\ firstResult.variant = "Aggregate"
    /\ firstResult.status = "Success"
    /\ firstResult.aggregate_id = TargetScope
    /\ firstResult.snapshot_coverage = "Complete"
    /\ firstResult.member_ids = ExpectedMemberIds
    /\ firstResult.member_count = 3
    /\ firstResult.passthrough_node_ids = ExpectedOutsiderIds
    /\ firstResult.evidence_summary =
        [fresh |-> 3, stale |-> 0, partial |-> 0, no_coverage |-> 0, unreadable |-> 0]
    /\ firstResult.evidence_ids = {"fact-a", "fact-b", "fact-c"}
    /\ firstResult.edge_ids = {"edge-resolved"}
    /\ firstResult.unresolved_edge_ids = {}
    /\ observed = Result1

ReachedFailure ==
    /\ MaxCalls = 2
    /\ calls = 2
    /\ consumed = 2
    /\ firstResult.variant = "Aggregate"
    /\ firstResult.status = "Success"
    /\ apiResult = Result2
    /\ apiResult.variant = "Aggregate"
    /\ apiResult.status = "Qualified"
    /\ apiResult.member_ids = ExpectedMemberIds
    /\ apiResult.snapshot_coverage = "Partial"
    /\ apiResult.evidence_summary =
        [fresh |-> 1, stale |-> 0, partial |-> 1, no_coverage |-> 1, unreadable |-> 0]
    /\ apiResult.incomplete_evidence_ids = {"fact-a", "fact-b"}
    /\ apiResult.incomplete_evidence = TRUE
    /\ apiResult.unresolved_edge_ids = {"edge-unresolved"}
    /\ apiResult.unresolved_edges = UnresolvedEdges(Edges2)
    /\ observed = Result2
    /\ observed.status # "Success"

ReachedEdge ==
    /\ MaxCalls = 1
    /\ calls = 1
    /\ consumed = 1
    /\ Cardinality(TargetMembers(Nodes1)) < Threshold
    /\ MemberIds(Nodes1) = {<<TargetAccount, TargetRegion, TargetKind, "node-a">>}
    /\ observed.variant = "Identity"
    /\ observed.status = "Identity"
    /\ observed.node_ids = {<<TargetAccount, TargetRegion, TargetKind, "node-a">>}
    /\ observed.evidence_ids = EvidenceIdSet(Evidence1)
    /\ observed.evidence_rows = Evidence1
    /\ observed.snapshot_coverage = Coverage1
    /\ observed.edge_ids = EdgeIdSet(Edges1)
    /\ observed.edges = Edges1
    /\ observed.edge_ids = {"edge-resolved", "edge-unresolved"}

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

HappyNodes1 == { [id |-> "node-a", account |-> "123456789012", region |-> "us-east-1", kind |-> "aws::ec2::instance"],
                 [id |-> "node-b", account |-> "123456789012", region |-> "us-east-1", kind |-> "aws::ec2::instance"],
                 [id |-> "node-c", account |-> "123456789012", region |-> "us-east-1", kind |-> "aws::ec2::instance"],
                 [id |-> "node-outsider", account |-> "210987654321", region |-> "us-east-1", kind |-> "aws::s3::bucket"],
                 [id |-> "node-other-kind", account |-> "123456789012", region |-> "us-east-1", kind |-> "aws::s3::bucket"] }
HappyEdges1 == { [id |-> "edge-resolved",
                  source |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "node-a">>,
                  target |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "node-b">>,
                  resolution |-> "Resolved"] }
HappyEvidence1 == { [id |-> "fact-a", coverage |-> "Fresh"],
                     [id |-> "fact-b", coverage |-> "Fresh"],
                     [id |-> "fact-c", coverage |-> "Fresh"] }

EdgeNodes1 == { [id |-> "node-a", account |-> "123456789012", region |-> "us-east-1", kind |-> "aws::ec2::instance"] }
EdgeEdges1 == { [id |-> "edge-resolved",
                 source |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "node-a">>,
                 target |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "node-a">>,
                 resolution |-> "Resolved"],
                [id |-> "edge-unresolved",
                 source |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "node-a">>,
                 target |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "missing-target">>,
                 resolution |-> "Unresolved"] }
EdgeEvidence1 == { [id |-> "fact-a", coverage |-> "Fresh"],
                    [id |-> "fact-b", coverage |-> "Partial"] }

FailureNodes1 == { [id |-> "node-a", account |-> "123456789012", region |-> "us-east-1", kind |-> "aws::ec2::instance"],
                   [id |-> "node-b", account |-> "123456789012", region |-> "us-east-1", kind |-> "aws::ec2::instance"],
                   [id |-> "node-c", account |-> "123456789012", region |-> "us-east-1", kind |-> "aws::ec2::instance"] }
FailureNodes2 == FailureNodes1
FailureEdges1 == { [id |-> "edge-resolved",
                     source |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "node-a">>,
                     target |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "node-b">>,
                     resolution |-> "Resolved"] }
FailureEdges2 == { [id |-> "edge-resolved",
                     source |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "node-a">>,
                     target |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "node-c">>,
                     resolution |-> "Resolved"],
                    [id |-> "edge-unresolved",
                     source |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "node-c">>,
                     target |-> <<"123456789012", "us-east-1", "aws::ec2::instance", "missing-target">>,
                     resolution |-> "Unresolved"] }
FailureEvidence1 == { [id |-> "fact-a", coverage |-> "Fresh"],
                       [id |-> "fact-b", coverage |-> "Fresh"],
                       [id |-> "fact-c", coverage |-> "Fresh"] }
FailureEvidence2 == { [id |-> "fact-a", coverage |-> "Partial"],
                       [id |-> "fact-b", coverage |-> "NoCoverage"],
                       [id |-> "fact-c", coverage |-> "Fresh"] }
====
