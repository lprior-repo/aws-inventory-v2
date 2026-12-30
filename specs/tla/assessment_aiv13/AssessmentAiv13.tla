---- MODULE AssessmentAiv13 ----
EXTENDS Naturals, FiniteSets, Sequences
CONSTANTS MaxCalls, MaxInputNodes, MaxInputEdges, MaxInputEvidence,
    NodeLimit, EdgeLimit, EvidenceLimit, LayoutColumns,
    Input1Code, Input2Code, Input3Code, Input4Code,
    Edges1Code, Edges2Code, Edges3Code, Edges4Code,
    Evidence1Code, Evidence2Code, Evidence3Code, Evidence4Code,
    Coverage1, Coverage2, Coverage3, Coverage4,
    IdentityA, IdentityB, IdentityC
VARIABLES calls, consumed, results, observed, graphPublication
vars == <<calls, consumed, results, observed, graphPublication>>

NodeSequence(code) ==
    CASE code = 0 -> <<>>
      [] code = 1 -> <<"node-a">>
      [] code = 2 -> <<"node-a", "node-b">>
      [] code = 3 -> <<"node-c", "node-b", "node-a">>
      [] code = 4 -> <<"node-b", "node-c">>
      [] code = 5 -> <<"node-a", "node-c", "node-b">>
      [] code = 6 -> <<"node-b", "node-a", "node-c">>
      [] code = 7 -> <<"node-b", "node-a">>
EdgeSequence(code) ==
    CASE code = 0 -> <<>>
      [] code = 1 -> <<"edge-ab">>
      [] code = 2 -> <<"edge-ab", "edge-aa", "edge-bb">>
      [] code = 3 -> <<"edge-bb">>
      [] code = 4 -> <<"edge-bb", "edge-ab">>
      [] code = 5 -> <<"edge-ab", "edge-bb">>
EvidenceSequence(code) ==
    CASE code = 0 -> <<>>
      [] code = 1 -> <<"observation-a", "observation-b">>
      [] code = 2 -> <<"observation-a", "observation-b", "observation-c">>
      [] code = 3 -> <<"observation-a", "observation-a-duplicate">>
Input1 == NodeSequence(Input1Code)
Input2 == NodeSequence(Input2Code)
Input3 == NodeSequence(Input3Code)
Input4 == NodeSequence(Input4Code)
Input5 == NodeSequence(2)
Input6 == NodeSequence(2)
Input7 == NodeSequence(2)
Input8 == NodeSequence(2)
Input9 == NodeSequence(2)
Input10 == NodeSequence(0)
Edges1 == EdgeSequence(Edges1Code)
Edges2 == EdgeSequence(Edges2Code)
Edges3 == EdgeSequence(Edges3Code)
Edges4 == EdgeSequence(Edges4Code)
Edges5 == EdgeSequence(1)
Edges6 == EdgeSequence(1)
Edges7 == EdgeSequence(1)
Edges8 == EdgeSequence(1)
Edges9 == EdgeSequence(1)
Edges10 == EdgeSequence(0)
Evidence1 == EvidenceSequence(Evidence1Code)
Evidence2 == EvidenceSequence(Evidence2Code)
Evidence3 == EvidenceSequence(Evidence3Code)
Evidence4 == EvidenceSequence(Evidence4Code)
Evidence5 == EvidenceSequence(2)
Evidence6 == EvidenceSequence(3)
Evidence7 == EvidenceSequence(0)
Evidence8 == EvidenceSequence(0)
Evidence9 == EvidenceSequence(0)
Evidence10 == EvidenceSequence(0)
Coverage5 == "Complete"
Coverage6 == "Complete"
Coverage7 == "Failed"
Coverage8 == "Partial"
Coverage9 == "Unobserved"
Coverage10 == "Complete"
NodeDomain == {"node-a", "node-b", "node-c"}
ResourceKey(id) ==
    CASE id = "node-a" -> [account |-> IdentityA, region |-> 0, kind |-> 0, id |-> 0]
      [] id = "node-b" -> [account |-> IdentityB, region |-> 0, kind |-> 0, id |-> 0]
      [] OTHER -> [account |-> IdentityC, region |-> 0, kind |-> 0, id |-> 0]
KeyLess(left, right) ==
    \/ left.account < right.account
    \/ left.account = right.account /\ left.region < right.region
    \/ left.account = right.account /\ left.region = right.region
        /\ left.kind < right.kind
    \/ left.account = right.account /\ left.region = right.region
        /\ left.kind = right.kind /\ left.id < right.id
NodeKeySet(nodes) == {ResourceKey(nodes[i]) : i \in DOMAIN nodes}
NodesAsSet(nodes) == {nodes[i] : i \in DOMAIN nodes}
NodeRank(nodes, id) ==
    Cardinality({other \in NodeKeySet(nodes) : KeyLess(other, ResourceKey(id))})
CanonicalNodes(nodes) == [i \in 1..Len(nodes) |->
    CHOOSE id \in NodesAsSet(nodes) : NodeRank(nodes, id) = i - 1]

EdgeDomain == {"edge-ab", "edge-aa", "edge-bb"}
EdgeRecord(id) ==
    CASE id = "edge-ab" -> [source |-> ResourceKey("node-a"),
                             relation |-> "depends-on", provenance |-> "direct",
                             target |-> ResourceKey("node-b")]
      [] id = "edge-aa" -> [source |-> ResourceKey("node-a"),
                             relation |-> "contains", provenance |-> "direct",
                             target |-> ResourceKey("node-a")]
      [] OTHER -> [source |-> ResourceKey("node-b"),
                   relation |-> "references", provenance |-> "inferred",
                   target |-> ResourceKey("node-b")]
EdgesAsSet(edges) == {edges[i] : i \in DOMAIN edges}
RelationRank(relation) ==
    CASE relation = "contains" -> 0
      [] relation = "depends-on" -> 1
      [] OTHER -> 2
ProvenanceRank(provenance) ==
    CASE provenance = "direct" -> 0
      [] OTHER -> 1
EdgeLess(left, right) ==
    LET leftRecord == EdgeRecord(left)
        rightRecord == EdgeRecord(right)
    IN \/ KeyLess(leftRecord.source, rightRecord.source)
       \/ leftRecord.source = rightRecord.source
            /\ RelationRank(leftRecord.relation) < RelationRank(rightRecord.relation)
       \/ leftRecord.source = rightRecord.source
            /\ leftRecord.relation = rightRecord.relation
            /\ ProvenanceRank(leftRecord.provenance) < ProvenanceRank(rightRecord.provenance)
       \/ leftRecord.source = rightRecord.source
            /\ leftRecord.relation = rightRecord.relation
            /\ leftRecord.provenance = rightRecord.provenance
            /\ KeyLess(leftRecord.target, rightRecord.target)
EdgeRank(edges, edge) ==
    Cardinality({other \in EdgesAsSet(edges) : EdgeLess(other, edge)})
CanonicalEdges(edges) == [i \in 1..Len(edges) |->
    CHOOSE edge \in EdgesAsSet(edges) : EdgeRank(edges, edge) = i - 1]

EvidenceDomain == {"observation-a", "observation-a-duplicate", "observation-b", "observation-c"}
EvidenceAsSet(evidence) == {evidence[i] : i \in DOMAIN evidence}
EvidenceIdentity(id) ==
    CASE id = "observation-a" -> [stableId |-> "finding-a", period |-> "period-a"]
      [] id = "observation-a-duplicate" -> [stableId |-> "finding-a", period |-> "period-a"]
      [] id = "observation-b" -> [stableId |-> "finding-b", period |-> "period-b"]
      [] OTHER -> [stableId |-> "finding-c", period |-> "period-c"]
EvidenceIdentitySet(evidence) == {EvidenceIdentity(evidence[i]) : i \in DOMAIN evidence}
EvidenceUnique(evidence) == Len(evidence) = Cardinality(EvidenceIdentitySet(evidence))
StableIdRank(stableId) ==
    CASE stableId = "finding-a" -> 0
      [] stableId = "finding-b" -> 1
      [] OTHER -> 2
PeriodRank(period) ==
    CASE period = "period-a" -> 0
      [] period = "period-b" -> 1
      [] OTHER -> 2
EvidenceTokenRank(item) ==
    CASE item = "observation-a" -> 0
      [] item = "observation-a-duplicate" -> 1
      [] item = "observation-b" -> 2
      [] OTHER -> 3
EvidenceLess(left, right) ==
    LET leftIdentity == EvidenceIdentity(left)
        rightIdentity == EvidenceIdentity(right)
    IN \/ StableIdRank(leftIdentity.stableId) < StableIdRank(rightIdentity.stableId)
       \/ leftIdentity.stableId = rightIdentity.stableId
            /\ PeriodRank(leftIdentity.period) < PeriodRank(rightIdentity.period)
       \/ leftIdentity = rightIdentity
            /\ EvidenceTokenRank(left) < EvidenceTokenRank(right)
EvidenceRank(evidence, item) ==
    Cardinality({other \in EvidenceAsSet(evidence) : EvidenceLess(other, item)})
CanonicalEvidence(evidence) == [i \in 1..Len(evidence) |->
    CHOOSE item \in EvidenceAsSet(evidence) : EvidenceRank(evidence, item) = i - 1]

PointForIndex(index) == <<index % LayoutColumns, index \div LayoutColumns>>
PositionFor(key, index) ==
    [node |-> key, x |-> PointForIndex(index)[1], y |-> PointForIndex(index)[2]]
LayoutPositions(nodes) == [i \in 1..Len(nodes) |->
    PositionFor(ResourceKey(CanonicalNodes(nodes)[i]), i - 1)]

NotCalled == [variant |-> "NotCalled"]
LayoutOk(nodes, edges) == [variant |-> "Ok", positions |-> LayoutPositions(nodes)]
NodeLimitError(actual, limit) ==
    [variant |-> "Err",
     error |-> [variant |-> "NodeLimitExceeded", actual |-> actual, limit |-> limit]]
EdgeLimitError(actual, limit) ==
    [variant |-> "Err",
     error |-> [variant |-> "EdgeLimitExceeded", actual |-> actual, limit |-> limit]]
CoverageError(coverage) ==
    [variant |-> "Err",
     error |-> [variant |-> "CoverageUnavailable", coverage |-> coverage]]
GraphRejectedError == [variant |-> "Err", error |-> [variant |-> "GraphRejected"]]
LayoutResult(nodes, edges, evidence, coverage) ==
    IF Len(nodes) > NodeLimit
    THEN NodeLimitError(Len(nodes), NodeLimit)
    ELSE IF Len(edges) > EdgeLimit
         THEN EdgeLimitError(Len(edges), EdgeLimit)
         ELSE IF coverage # "Complete"
              THEN CoverageError(coverage)
              ELSE IF Len(evidence) > EvidenceLimit \/ ~EvidenceUnique(evidence)
                   THEN GraphRejectedError
                   ELSE LayoutOk(nodes, edges)

NoGraph == [variant |-> "NoGraph"]
GraphOk(nodes, edges, evidence, coverage) ==
    [variant |-> "Ok",
     nodes |-> [i \in 1..Len(nodes) |-> ResourceKey(CanonicalNodes(nodes)[i])],
     edges |-> CanonicalEdges(edges),
     evidence |-> CanonicalEvidence(evidence), coverage |-> coverage]
GraphProjectionResult(nodes, edges, evidence, coverage) ==
    IF Len(nodes) > NodeLimit
    THEN NodeLimitError(Len(nodes), NodeLimit)
    ELSE IF Len(edges) > EdgeLimit
         THEN EdgeLimitError(Len(edges), EdgeLimit)
         ELSE IF coverage \notin {"Complete", "Partial"}
              THEN CoverageError(coverage)
              ELSE IF Len(evidence) > EvidenceLimit \/ ~EvidenceUnique(evidence)
                   THEN GraphRejectedError
                   ELSE GraphOk(nodes, edges, evidence, coverage)
PublishGraph(result) ==
    IF result.variant = "Ok"
    THEN [variant |-> "Published", graph |-> result]
    ELSE NoGraph

InputNodes(index) ==
    CASE index = 1 -> Input1
      [] index = 2 -> Input2
      [] index = 3 -> Input3
      [] index = 4 -> Input4
      [] index = 5 -> Input5
      [] index = 6 -> Input6
      [] index = 7 -> Input7
      [] index = 8 -> Input8
      [] index = 9 -> Input9
      [] OTHER -> Input10
InputEdges(index) ==
    CASE index = 1 -> Edges1
      [] index = 2 -> Edges2
      [] index = 3 -> Edges3
      [] index = 4 -> Edges4
      [] index = 5 -> Edges5
      [] index = 6 -> Edges6
      [] index = 7 -> Edges7
      [] index = 8 -> Edges8
      [] index = 9 -> Edges9
      [] OTHER -> Edges10
InputEvidence(index) ==
    CASE index = 1 -> Evidence1
      [] index = 2 -> Evidence2
      [] index = 3 -> Evidence3
      [] index = 4 -> Evidence4
      [] index = 5 -> Evidence5
      [] index = 6 -> Evidence6
      [] index = 7 -> Evidence7
      [] index = 8 -> Evidence8
      [] index = 9 -> Evidence9
      [] OTHER -> Evidence10
InputCoverage(index) ==
    CASE index = 1 -> Coverage1
      [] index = 2 -> Coverage2
      [] index = 3 -> Coverage3
      [] index = 4 -> Coverage4
      [] index = 5 -> Coverage5
      [] index = 6 -> Coverage6
      [] index = 7 -> Coverage7
      [] index = 8 -> Coverage8
      [] index = 9 -> Coverage9
      [] OTHER -> Coverage10
ResultAt(index) == LayoutResult(InputNodes(index), InputEdges(index),
    InputEvidence(index), InputCoverage(index))
GraphAt(index) == GraphProjectionResult(InputNodes(index), InputEdges(index),
    InputEvidence(index), InputCoverage(index))

Init ==
    /\ calls = 0
    /\ consumed = 0
    /\ results = <<>>
    /\ observed = NotCalled
    /\ graphPublication = NoGraph
Evaluate ==
    /\ calls < MaxCalls
    /\ calls = consumed
    /\ calls' = calls + 1
    /\ results' = Append(results, ResultAt(calls + 1))
    /\ UNCHANGED <<consumed, observed, graphPublication>>
Consume ==
    /\ consumed < calls
    /\ consumed' = consumed + 1
    /\ observed' = results[consumed + 1]
    /\ graphPublication' = PublishGraph(GraphAt(consumed + 1))
    /\ UNCHANGED <<calls, results>>
Done == calls > 0 /\ consumed = calls /\ UNCHANGED vars
Next == Evaluate \/ Consume \/ Done
Spec == Init /\ [][Next]_vars

InputOK(nodes, edges, evidence) ==
    /\ Len(nodes) <= MaxInputNodes
    /\ NodesAsSet(nodes) \subseteq NodeDomain
    /\ Len(nodes) = Cardinality(NodesAsSet(nodes))
    /\ Cardinality(NodeKeySet(nodes)) = Len(nodes)
    /\ Len(edges) <= MaxInputEdges
    /\ EdgesAsSet(edges) \subseteq EdgeDomain
    /\ Len(edges) = Cardinality(EdgesAsSet(edges))
    /\ \A edge \in EdgesAsSet(edges) :
        /\ EdgeRecord(edge).source \in NodeKeySet(nodes)
        /\ EdgeRecord(edge).target \in NodeKeySet(nodes)
    /\ Len(evidence) <= MaxInputEvidence
    /\ EvidenceAsSet(evidence) \subseteq EvidenceDomain
CoverageDomain == {"Complete", "Partial", "Failed", "Unobserved"}
ResultDomain == {NotCalled, ResultAt(1), ResultAt(2), ResultAt(3), ResultAt(4),
    ResultAt(5), ResultAt(6), ResultAt(7), ResultAt(8), ResultAt(9), ResultAt(10)}
GraphDomain == {NoGraph, PublishGraph(GraphAt(1)), PublishGraph(GraphAt(2)),
    PublishGraph(GraphAt(3)), PublishGraph(GraphAt(4)), PublishGraph(GraphAt(5)),
    PublishGraph(GraphAt(6)), PublishGraph(GraphAt(7)), PublishGraph(GraphAt(8)),
    PublishGraph(GraphAt(9)), PublishGraph(GraphAt(10))}
TypeOK ==
    /\ MaxCalls \in 1..10
    /\ MaxInputNodes \in 1..3
    /\ MaxInputEdges \in 0..3
    /\ MaxInputEvidence \in 0..3
    /\ NodeLimit \in 0..MaxInputNodes
    /\ EdgeLimit \in 0..MaxInputEdges
    /\ EvidenceLimit \in 0..MaxInputEvidence
    /\ LayoutColumns = 64
    /\ IdentityA \in 1..3
    /\ IdentityB \in 1..3
    /\ IdentityC \in 1..3
    /\ IdentityA # IdentityB /\ IdentityA # IdentityC /\ IdentityB # IdentityC
    /\ Coverage1 \in CoverageDomain
    /\ Coverage2 \in CoverageDomain
    /\ Coverage3 \in CoverageDomain
    /\ Coverage4 \in CoverageDomain
    /\ Coverage5 \in CoverageDomain /\ Coverage6 \in CoverageDomain
    /\ Coverage7 \in CoverageDomain /\ Coverage8 \in CoverageDomain
    /\ Coverage9 \in CoverageDomain
    /\ Coverage10 \in CoverageDomain
    /\ Input1Code \in 0..7 /\ Input2Code \in 0..7
    /\ Input3Code \in 0..7 /\ Input4Code \in 0..7
    /\ Edges1Code \in 0..5 /\ Edges2Code \in 0..5
    /\ Edges3Code \in 0..5 /\ Edges4Code \in 0..5
    /\ Evidence1Code \in 0..3 /\ Evidence2Code \in 0..3
    /\ Evidence3Code \in 0..3 /\ Evidence4Code \in 0..3
    /\ InputOK(Input1, Edges1, Evidence1)
    /\ InputOK(Input2, Edges2, Evidence2)
    /\ InputOK(Input3, Edges3, Evidence3)
    /\ InputOK(Input4, Edges4, Evidence4)
    /\ InputOK(Input5, Edges5, Evidence5)
    /\ InputOK(Input6, Edges6, Evidence6)
    /\ InputOK(Input7, Edges7, Evidence7)
    /\ InputOK(Input8, Edges8, Evidence8)
    /\ InputOK(Input9, Edges9, Evidence9)
    /\ InputOK(Input10, Edges10, Evidence10)
    /\ calls \in 0..MaxCalls
    /\ consumed \in 0..calls
    /\ calls = consumed \/ calls = consumed + 1
    /\ results \in Seq(ResultDomain)
    /\ Len(results) = calls
    /\ observed \in ResultDomain
    /\ graphPublication \in GraphDomain

ResultHistoryConsistent == results = [i \in 1..calls |-> ResultAt(i)]
ObservedResultIsLatest ==
    IF consumed = 0 THEN observed = NotCalled
    ELSE observed = results[consumed]
GraphPublicationIsLatest ==
    IF consumed = 0 THEN graphPublication = NoGraph
    ELSE graphPublication = PublishGraph(GraphAt(consumed))
ResultMatchesCallHistory == ResultHistoryConsistent
LayoutResultRespectsPriority == consumed > 0 => observed = ResultAt(consumed)
GraphProjectionResultRespectsPriority ==
    consumed > 0 => graphPublication = PublishGraph(GraphAt(consumed))
GraphPublicationMatchesConsumer == GraphPublicationIsLatest
LatestNodes == InputNodes(consumed)
LatestEdges == InputEdges(consumed)
LatestEvidence == InputEvidence(consumed)
LatestCoverage == InputCoverage(consumed)

AcceptedOnlyWithinLimits ==
    consumed > 0 /\ observed.variant = "Ok" =>
        /\ DOMAIN observed = {"variant", "positions"}
        /\ LatestCoverage = "Complete"
        /\ Len(LatestNodes) <= NodeLimit
        /\ Len(LatestEdges) <= EdgeLimit
        /\ Len(LatestEvidence) <= EvidenceLimit
        /\ EvidenceUnique(LatestEvidence)
        /\ Len(observed.positions) = Len(LatestNodes)
        /\ {observed.positions[i].node : i \in DOMAIN observed.positions}
            = NodeKeySet(LatestNodes)
        /\ Cardinality({observed.positions[i].node : i \in DOMAIN observed.positions})
            = Len(LatestNodes)
CanonicalPositionEncoding ==
    consumed > 0 /\ observed.variant = "Ok" =>
        observed.positions = LayoutPositions(LatestNodes)
CoordinateMapping ==
    consumed > 0 /\ observed.variant = "Ok" =>
        /\ \A i \in DOMAIN observed.positions :
            observed.positions[i].x = PointForIndex(i - 1)[1]
        /\ \A i \in DOMAIN observed.positions :
            observed.positions[i].y = PointForIndex(i - 1)[2]
        /\ \A i \in DOMAIN observed.positions :
            observed.positions[i].node = ResourceKey(CanonicalNodes(LatestNodes)[i])
CoordinateRefinement ==
    /\ PointForIndex(0) = <<0, 0>>
    /\ PointForIndex(LayoutColumns - 1) = <<LayoutColumns - 1, 0>>
    /\ PointForIndex(LayoutColumns) = <<0, 1>>
    /\ PointForIndex(2 * LayoutColumns - 1) = <<LayoutColumns - 1, 1>>
    /\ \A index \in 0..(2 * LayoutColumns - 1) :
        LET point == PointForIndex(index)
        IN /\ point[1] \in 0..(LayoutColumns - 1)
           /\ point[2] = index \div LayoutColumns
           /\ point[2] * LayoutColumns + point[1] = index
CanonicalIdentityOrder ==
    consumed > 0 /\ observed.variant = "Ok" =>
        Len(observed.positions) <= 1 \/
        \A i \in 1..(Len(observed.positions) - 1) :
            KeyLess(observed.positions[i].node, observed.positions[i + 1].node)
SuccessOnlyForCompleteCoverage ==
    consumed > 0 /\ observed.variant = "Ok" => LatestCoverage = "Complete"
ExplicitBoundedErrors ==
    consumed > 0 /\ observed.variant = "Err" =>
        /\ DOMAIN observed = {"variant", "error"}
        /\ "positions" \notin DOMAIN observed
        /\ (observed.error.variant = "NodeLimitExceeded" =>
            /\ DOMAIN observed.error = {"variant", "actual", "limit"}
            /\ observed.error.actual = Len(LatestNodes)
            /\ observed.error.limit = NodeLimit
            /\ observed.error.actual > observed.error.limit)
        /\ (observed.error.variant = "EdgeLimitExceeded" =>
            /\ DOMAIN observed.error = {"variant", "actual", "limit"}
            /\ Len(LatestNodes) <= NodeLimit
            /\ observed.error.actual = Len(LatestEdges)
            /\ observed.error.limit = EdgeLimit
            /\ observed.error.actual > observed.error.limit)
        /\ (observed.error.variant = "CoverageUnavailable" =>
            /\ DOMAIN observed.error = {"variant", "coverage"}
            /\ observed.error.coverage = LatestCoverage
            /\ LatestCoverage # "Complete")
        /\ (observed.error.variant = "GraphRejected" =>
            /\ DOMAIN observed.error = {"variant"}
            /\ LatestCoverage = "Complete"
            /\ Len(LatestNodes) <= NodeLimit
            /\ Len(LatestEdges) <= EdgeLimit
            /\ (Len(LatestEvidence) > EvidenceLimit \/ ~EvidenceUnique(LatestEvidence)))
        /\ observed.error.variant \in
            {"NodeLimitExceeded", "EdgeLimitExceeded", "CoverageUnavailable", "GraphRejected"}
EvidenceLimitIsRejected ==
    consumed > 0 /\ LatestCoverage = "Complete"
        /\ Len(LatestNodes) <= NodeLimit /\ Len(LatestEdges) <= EdgeLimit
        /\ Len(LatestEvidence) > EvidenceLimit => observed = GraphRejectedError
DuplicateEvidenceIsRejected ==
    consumed > 0 /\ LatestCoverage = "Complete"
        /\ Len(LatestNodes) <= NodeLimit /\ Len(LatestEdges) <= EdgeLimit
        /\ Len(LatestEvidence) = EvidenceLimit /\ ~EvidenceUnique(LatestEvidence)
        => observed = GraphRejectedError
EvidenceLimitRejectionClearsPublication ==
    consumed > 0 /\ LatestCoverage \in {"Complete", "Partial"}
        /\ Len(LatestNodes) <= NodeLimit /\ Len(LatestEdges) <= EdgeLimit
        /\ Len(LatestEvidence) > EvidenceLimit => graphPublication = NoGraph
DuplicateEvidenceRejectionClearsPublication ==
    consumed > 0 /\ LatestCoverage \in {"Complete", "Partial"}
        /\ Len(LatestNodes) <= NodeLimit /\ Len(LatestEdges) <= EdgeLimit
        /\ Len(LatestEvidence) = EvidenceLimit /\ ~EvidenceUnique(LatestEvidence)
        => graphPublication = NoGraph
UnderLimitIncompleteCoverageIsRejected ==
    consumed > 0 /\ Len(LatestNodes) <= NodeLimit /\ Len(LatestEdges) <= EdgeLimit
        /\ LatestCoverage # "Complete" =>
        /\ observed.variant = "Err"
        /\ observed.error.variant = "CoverageUnavailable"
        /\ observed.error.coverage = LatestCoverage
CoverageRejectionClearsPublication ==
    consumed > 0 /\ Len(LatestNodes) <= NodeLimit /\ Len(LatestEdges) <= EdgeLimit
        /\ LatestCoverage \in {"Failed", "Unobserved"} => graphPublication = NoGraph
PartialCoverageGraphIsPublished ==
    consumed > 0 /\ LatestCoverage = "Partial"
        /\ Len(LatestNodes) <= NodeLimit /\ Len(LatestEdges) <= EdgeLimit
        /\ Len(LatestEvidence) <= EvidenceLimit /\ EvidenceUnique(LatestEvidence) =>
        /\ graphPublication.variant = "Published"
        /\ graphPublication.graph = GraphOk(LatestNodes, LatestEdges, LatestEvidence, LatestCoverage)
GraphPublicationTracksLatestGraph ==
    consumed > 0 /\ graphPublication.variant = "Published" =>
        /\ graphPublication.graph.nodes =
            [i \in 1..Len(LatestNodes) |-> ResourceKey(CanonicalNodes(LatestNodes)[i])]
        /\ graphPublication.graph.edges = CanonicalEdges(LatestEdges)
        /\ graphPublication.graph.evidence = CanonicalEvidence(LatestEvidence)
        /\ graphPublication.graph.coverage = LatestCoverage
RejectedGraphDoesNotPublish ==
    consumed > 0 /\ GraphAt(consumed).variant = "Err" => graphPublication = NoGraph
RejectedCallIsObserved ==
    consumed > 0 /\ observed.variant = "Err" => observed = ResultAt(consumed)
ConsumerSeesLatestCall == ObservedResultIsLatest
RepeatedGraphIsDeterministic ==
    calls >= 4
        /\ NodesAsSet(Input1) = NodesAsSet(Input4)
        /\ EdgesAsSet(Edges1) = EdgesAsSet(Edges4)
        /\ EvidenceIdentitySet(Evidence1) = EvidenceIdentitySet(Evidence4)
        /\ Coverage1 = "Complete" /\ Coverage4 = "Complete"
        /\ ResultAt(1).variant = "Ok" /\ ResultAt(4).variant = "Ok"
        => ResultAt(1).positions = ResultAt(4).positions
RepeatedGraphPublicationIsDeterministic ==
    calls >= 4
        /\ NodesAsSet(Input1) = NodesAsSet(Input4)
        /\ EdgesAsSet(Edges1) = EdgesAsSet(Edges4)
        /\ EvidenceIdentitySet(Evidence1) = EvidenceIdentitySet(Evidence4)
        /\ Coverage1 = "Complete" /\ Coverage4 = "Complete"
        /\ GraphAt(1).variant = "Ok" /\ GraphAt(4).variant = "Ok"
        => PublishGraph(GraphAt(1)) = PublishGraph(GraphAt(4))
IdentityOrderWitness ==
    /\ MaxCalls = 2 /\ calls = 2 /\ consumed = 2
    /\ NodesAsSet(Input1) = NodesAsSet(Input2)
    /\ EdgesAsSet(Edges1) = EdgesAsSet(Edges2)
    /\ Input1 # Input2
    /\ KeyLess(ResourceKey("node-b"), ResourceKey("node-a"))
    /\ ResultAt(1) = LayoutOk(Input1, Edges1)
    /\ ResultAt(2) = LayoutOk(Input2, Edges2)
    /\ ResultAt(1).positions = ResultAt(2).positions
    /\ ResultAt(2).positions[1] = [node |-> ResourceKey("node-b"), x |-> 0, y |-> 0]
    /\ ResultAt(2).positions[2] = [node |-> ResourceKey("node-a"), x |-> 1, y |-> 0]
ReachedHappy == IdentityOrderWitness
ReachedFailure ==
    /\ MaxCalls = 4 /\ calls = 4 /\ consumed = 4
    /\ ResultAt(2) = NodeLimitError(Len(Input2), NodeLimit)
    /\ ResultAt(3) = EdgeLimitError(Len(Edges3), EdgeLimit)
    /\ ResultAt(4) = LayoutOk(Input4, Edges4)
    /\ observed = ResultAt(4)
ReachedEvidenceLimit ==
    /\ MaxCalls = 2 /\ calls = 2 /\ consumed = 2
    /\ Len(Evidence2) > EvidenceLimit /\ EvidenceUnique(Evidence2)
    /\ ResultAt(2) = GraphRejectedError
    /\ observed = ResultAt(2) /\ graphPublication = NoGraph
ReachedDuplicateEvidence ==
    /\ MaxCalls = 2 /\ calls = 2 /\ consumed = 2
    /\ Len(Evidence2) = EvidenceLimit /\ ~EvidenceUnique(Evidence2)
    /\ ResultAt(2) = GraphRejectedError
    /\ observed = ResultAt(2) /\ graphPublication = NoGraph
ReachedPartialCoverageFailure ==
    /\ MaxCalls = 2 /\ calls = 2 /\ consumed = 2
    /\ Coverage2 = "Partial" /\ GraphAt(2).variant = "Ok"
    /\ ResultAt(2) = CoverageError("Partial")
    /\ observed = ResultAt(2) /\ graphPublication = PublishGraph(GraphAt(2))
ReachedUnobservedCoverageFailure ==
    /\ MaxCalls = 2 /\ calls = 2 /\ consumed = 2
    /\ Coverage1 = "Complete" /\ Coverage2 = "Unobserved"
    /\ ResultAt(1) = LayoutOk(Input1, Edges1)
    /\ GraphAt(1).variant = "Ok"
    /\ ResultAt(2) = CoverageError("Unobserved")
    /\ GraphAt(2) = CoverageError("Unobserved")
    /\ observed = ResultAt(2) /\ graphPublication = NoGraph
ReachedEdge ==
    /\ MaxCalls = 1 /\ calls = 1 /\ consumed = 1
    /\ ResultAt(1) = LayoutOk(Input1, Edges1)
    /\ observed = ResultAt(1) /\ observed.positions = <<>>
    /\ graphPublication = PublishGraph(GraphAt(1))
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedEvidenceLimit == ~ReachedEvidenceLimit
NotReachedDuplicateEvidence == ~ReachedDuplicateEvidence
NotReachedPartialCoverageFailure == ~ReachedPartialCoverageFailure
NotReachedUnobservedCoverageFailure == ~ReachedUnobservedCoverageFailure
====

