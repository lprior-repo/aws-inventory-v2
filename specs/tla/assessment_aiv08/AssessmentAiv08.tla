---- MODULE AssessmentAiv08 ----
EXTENDS FiniteSets, Naturals

ResourceIds == {"function", "trigger", "target", "decoy"}
EvidenceIds == {
    "happy-trigger", "happy-target",
    "retry-trigger", "retry-target-unresolved",
    "repair-trigger", "repair-target"
}
ResolutionStates == {"Resolved", "Ambiguous", "Unresolved"}
CoverageStates == {"Complete", "Partial", "Failed", "Unobserved"}
Phases == {"ready", "happy", "retry", "repaired", "unknown", "complete-none", "done"}
NoPublication == [variant |-> "None", paths |-> {}]
NotRun == [variant |-> "NotRun", coverage |-> "none", nodes |-> {},
    references |-> {}, edges |-> {}]

FunctionTriggerHappy == [source |-> "function", relation |-> "invokes",
    reference |-> "trigger", resolution |-> "Resolved", resolved |-> "trigger",
    candidates |-> {}, evidence |-> {"happy-trigger"}]
TriggerTargetHappy == [source |-> "trigger", relation |-> "activates",
    reference |-> "target", resolution |-> "Resolved", resolved |-> "target",
    candidates |-> {}, evidence |-> {"happy-target"}]
FunctionTriggerRetry == [source |-> "function", relation |-> "invokes",
    reference |-> "trigger", resolution |-> "Resolved", resolved |-> "trigger",
    candidates |-> {}, evidence |-> {"retry-trigger"}]
TriggerTargetUnresolved == [source |-> "trigger", relation |-> "activates",
    reference |-> "target", resolution |-> "Unresolved", resolved |-> "none",
    candidates |-> {}, evidence |-> {"retry-target-unresolved"}]
FunctionTriggerRepair == [source |-> "function", relation |-> "invokes",
    reference |-> "trigger", resolution |-> "Resolved", resolved |-> "trigger",
    candidates |-> {}, evidence |-> {"repair-trigger"}]
TriggerTargetRepair == [source |-> "trigger", relation |-> "activates",
    reference |-> "target", resolution |-> "Resolved", resolved |-> "target",
    candidates |-> {}, evidence |-> {"repair-target"}]

HappyReferences == {FunctionTriggerHappy, TriggerTargetHappy}
RetryReferences == {FunctionTriggerRetry, TriggerTargetUnresolved}
RepairReferences == {FunctionTriggerRepair, TriggerTargetRepair}
AllReferences == HappyReferences \cup RetryReferences \cup RepairReferences
HappyNodes == {"function", "trigger", "target", "decoy"}
RetryNodes == {"function", "trigger", "decoy"}
BoundaryNodes == {"function"}

HappyObservedFacts == {
    <<"function", "invokes", "trigger">>,
    <<"trigger", "activates", "target">>
}
RetryObservedFacts == {<<"function", "invokes", "trigger">>}
RepairObservedFacts == HappyObservedFacts
HappyOracleEvidence == {
    <<"function", "invokes", "trigger", "happy-trigger">>,
    <<"trigger", "activates", "target", "happy-target">>
}
RetryOracleEvidence == {
    <<"function", "invokes", "trigger", "retry-trigger">>,
    <<"trigger", "activates", "target", "retry-target-unresolved">>
}
RepairOracleEvidence == {
    <<"function", "invokes", "trigger", "repair-trigger">>,
    <<"trigger", "activates", "target", "repair-target">>
}
HappyOraclePaths == {<<"function", "trigger", "target">>}
RetryOraclePaths == {}
RepairOraclePaths == HappyOraclePaths

ObservedEdgeOf(ref) == <<ref.source, ref.relation, ref.resolved>>
ObservedRefAdmitted(ref, nodes) ==
    /\ ref.resolution = "Resolved"
    /\ ref.source \in nodes
    /\ ref.resolved \in nodes
    /\ ref.evidence # {}
ObservedEdges(nodes, refs) ==
    UNION {IF ObservedRefAdmitted(ref, nodes) THEN {ObservedEdgeOf(ref)} ELSE {} :
        ref \in refs}
TriggerPair(source, trigger) == <<source, "invokes", trigger>>
ActivatePair(trigger, target) == <<trigger, "activates", target>>
PathPair(source, trigger, target) == <<source, trigger, target>>
PathAdmitted(source, trigger, target, edges) ==
    /\ TriggerPair(source, trigger) \in edges
    /\ ActivatePair(trigger, target) \in edges
MapPaths(edges) ==
    UNION {IF PathAdmitted(source, trigger, target, edges)
           THEN {PathPair(source, trigger, target)} ELSE {} :
        source, trigger, target \in ResourceIds}
EvidenceTupleOf(ref, key) == <<ref.source, ref.relation, ref.reference, key>>
EvidenceTuplesOf(ref) == {EvidenceTupleOf(ref, key) : key \in ref.evidence}
ReferenceEvidence(refs) == UNION {EvidenceTuplesOf(ref) : ref \in refs}
GraphValue(coverage, nodes, refs) ==
    [variant |-> "Graph", coverage |-> coverage, nodes |-> nodes,
        references |-> refs, edges |-> ObservedEdges(nodes, refs)]
CoverageError(coverage) ==
    [variant |-> "Error", error |-> "CoverageUnavailable", coverage |-> coverage]
BuildGraph(coverage, nodes, refs) ==
    IF coverage \in {"Complete", "Partial"}
    THEN GraphValue(coverage, nodes, refs)
    ELSE CoverageError(coverage)
ResultPaths(result) ==
    IF result.variant = "Graph" THEN MapPaths(result.edges) ELSE {}
MapResult(result) ==
    IF result.variant = "Graph"
    THEN IF result.coverage = "Complete" /\ MapPaths(result.edges) # {}
         THEN [variant |-> "Published", paths |-> MapPaths(result.edges)]
         ELSE NoPublication
    ELSE NoPublication

HappyGraph == GraphValue("Complete", HappyNodes, HappyReferences)
RetryGraph == GraphValue("Partial", RetryNodes, RetryReferences)
RepairGraph == GraphValue("Complete", HappyNodes, RepairReferences)
UnknownGraph == CoverageError("Unobserved")
CompleteNoneGraph == GraphValue("Complete", BoundaryNodes, {})
HappyMap == MapResult(HappyGraph)
RepairMap == MapResult(RepairGraph)

VARIABLES phase, coverage, nodes, references, graphResult, mapPublication,
    happyResult, retryResult, repairResult, unknownResult, completeNoneResult
vars == <<phase, coverage, nodes, references, graphResult, mapPublication,
    happyResult, retryResult, repairResult, unknownResult, completeNoneResult>>

Init ==
    /\ phase = "ready"
    /\ coverage = "Unobserved"
    /\ nodes = {}
    /\ references = {}
    /\ graphResult = NotRun
    /\ mapPublication = NoPublication
    /\ happyResult = NotRun
    /\ retryResult = NotRun
    /\ repairResult = NotRun
    /\ unknownResult = NotRun
    /\ completeNoneResult = NotRun

PublishHappy ==
    /\ phase = "ready"
    /\ phase' = "happy"
    /\ coverage' = "Complete"
    /\ nodes' = HappyNodes
    /\ references' = HappyReferences
    /\ graphResult' = HappyGraph
    /\ mapPublication' = HappyMap
    /\ happyResult' = HappyGraph
    /\ UNCHANGED <<retryResult, repairResult, unknownResult, completeNoneResult>>

RetryUnresolved ==
    /\ phase = "happy"
    /\ phase' = "retry"
    /\ coverage' = "Partial"
    /\ nodes' = RetryNodes
    /\ references' = RetryReferences
    /\ graphResult' = RetryGraph
    /\ mapPublication' = NoPublication
    /\ retryResult' = RetryGraph
    /\ UNCHANGED <<happyResult, repairResult, unknownResult, completeNoneResult>>

Repair ==
    /\ phase = "retry"
    /\ phase' = "repaired"
    /\ coverage' = "Complete"
    /\ nodes' = HappyNodes
    /\ references' = RepairReferences
    /\ graphResult' = RepairGraph
    /\ mapPublication' = RepairMap
    /\ repairResult' = RepairGraph
    /\ UNCHANGED <<happyResult, retryResult, unknownResult, completeNoneResult>>

UnknownBoundary ==
    /\ phase = "repaired"
    /\ phase' = "unknown"
    /\ coverage' = "Unobserved"
    /\ nodes' = BoundaryNodes
    /\ references' = {}
    /\ graphResult' = UnknownGraph
    /\ mapPublication' = NoPublication
    /\ unknownResult' = UnknownGraph
    /\ UNCHANGED <<happyResult, retryResult, repairResult, completeNoneResult>>

CompleteNoneBoundary ==
    /\ phase = "unknown"
    /\ phase' = "complete-none"
    /\ coverage' = "Complete"
    /\ nodes' = BoundaryNodes
    /\ references' = {}
    /\ graphResult' = CompleteNoneGraph
    /\ mapPublication' = NoPublication
    /\ completeNoneResult' = CompleteNoneGraph
    /\ UNCHANGED <<happyResult, retryResult, repairResult, unknownResult>>

Finish ==
    /\ phase = "complete-none"
    /\ phase' = "done"
    /\ UNCHANGED <<coverage, nodes, references, graphResult, mapPublication,
        happyResult, retryResult, repairResult, unknownResult, completeNoneResult>>

TerminalStutter ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == PublishHappy \/ RetryUnresolved \/ Repair \/ UnknownBoundary \/
    CompleteNoneBoundary \/ Finish \/ TerminalStutter
Spec == Init /\ [][Next]_vars

ResolutionShape(ref) ==
    CASE ref.resolution = "Resolved" ->
        /\ ref.resolved = ref.reference
        /\ ref.candidates = {}
     [] ref.resolution = "Ambiguous" ->
        /\ ref.resolved = "none"
        /\ Cardinality(ref.candidates) \in 2..64
     [] OTHER ->
        /\ ref.resolved = "none"
        /\ ref.candidates = {}
ReferenceWellFormed(ref) ==
    /\ ref.source \in ResourceIds
    /\ ref.reference \in ResourceIds
    /\ ref.relation \in {"invokes", "activates"}
    /\ ref.resolution \in ResolutionStates
    /\ ref.candidates \subseteq ResourceIds
    /\ ref.evidence \subseteq EvidenceIds
    /\ Cardinality(ref.evidence) \in 1..64
    /\ ResolutionShape(ref)
InputWellFormed(inputNodes, inputRefs) ==
    /\ inputNodes \subseteq ResourceIds
    /\ \A ref \in inputRefs :
        /\ ReferenceWellFormed(ref)
        /\ ref.source \in inputNodes
        /\ (ref.resolution = "Resolved" => ref.resolved \in inputNodes)

TypeOK ==
    /\ phase \in Phases
    /\ coverage \in CoverageStates
    /\ nodes \subseteq ResourceIds
    /\ references \subseteq AllReferences
    /\ graphResult \in {NotRun, HappyGraph, RetryGraph, RepairGraph,
        UnknownGraph, CompleteNoneGraph}
    /\ mapPublication \in {NoPublication, HappyMap, RepairMap}
    /\ happyResult \in {NotRun, HappyGraph}
    /\ retryResult \in {NotRun, RetryGraph}
    /\ repairResult \in {NotRun, RepairGraph}
    /\ unknownResult \in {NotRun, UnknownGraph}
    /\ completeNoneResult \in {NotRun, CompleteNoneGraph}

UpstreamInputsWellFormed ==
    /\ InputWellFormed(HappyNodes, HappyReferences)
    /\ InputWellFormed(RetryNodes, RetryReferences)
    /\ InputWellFormed(HappyNodes, RepairReferences)
    /\ InputWellFormed(BoundaryNodes, {})

HappyOutcomeMatchesIndependentOracle ==
    happyResult = NotRun \/
        /\ happyResult = HappyGraph
        /\ happyResult.coverage = "Complete"
        /\ happyResult.references = HappyReferences
        /\ happyResult.edges = HappyObservedFacts
        /\ ReferenceEvidence(happyResult.references) = HappyOracleEvidence
        /\ ResultPaths(happyResult) = HappyOraclePaths
        /\ happyResult.nodes = HappyNodes

RetryOutcomeMatchesIndependentOracle ==
    retryResult = NotRun \/
        /\ retryResult = RetryGraph
        /\ retryResult.coverage = "Partial"
        /\ retryResult.references = RetryReferences
        /\ retryResult.edges = RetryObservedFacts
        /\ ReferenceEvidence(retryResult.references) = RetryOracleEvidence
        /\ ResultPaths(retryResult) = RetryOraclePaths
        /\ retryResult.nodes = RetryNodes

RepairOutcomeMatchesIndependentOracle ==
    repairResult = NotRun \/
        /\ repairResult = RepairGraph
        /\ repairResult.coverage = "Complete"
        /\ repairResult.references = RepairReferences
        /\ repairResult.edges = RepairObservedFacts
        /\ ReferenceEvidence(repairResult.references) = RepairOracleEvidence
        /\ ResultPaths(repairResult) = RepairOraclePaths
        /\ repairResult.nodes = HappyNodes

NoUnverifiedTargetIsSuccessful ==
    /\ TriggerTargetUnresolved \in RetryGraph.references
    /\ TriggerTargetUnresolved.resolved = "none"
    /\ "target" \notin RetryGraph.nodes
    /\ <<"trigger", "activates", "target">> \notin RetryGraph.edges
    /\ ResultPaths(RetryGraph) = {}
    /\ MapResult(RetryGraph) = NoPublication

RetryReplacesWithoutStaleOrPartialPublication ==
    /\ (phase \notin {"retry", "repaired", "unknown", "complete-none", "done"}) \/
        mapPublication = IF phase = "repaired" THEN RepairMap ELSE NoPublication
    /\ (phase # "retry") \/
        /\ graphResult = RetryGraph
        /\ mapPublication = NoPublication
        /\ ResultPaths(graphResult) = {}
        /\ ReferenceEvidence(graphResult.references) = RetryOracleEvidence
    /\ (phase # "repaired") \/
        /\ graphResult = RepairGraph
        /\ repairResult # happyResult
        /\ ReferenceEvidence(repairResult.references) = RepairOracleEvidence
        /\ mapPublication = RepairMap

NoPublicationContainsOnlyTheFreshCompletePath ==
    mapPublication = NoPublication \/
        /\ mapPublication = [variant |-> "Published", paths |-> HappyOraclePaths]
        /\ phase \in {"happy", "repaired"}

UnknownDiffersFromCompleteNone ==
    /\ (unknownResult = NotRun \/ completeNoneResult = NotRun) \/
        /\ unknownResult = UnknownGraph
        /\ completeNoneResult = CompleteNoneGraph
        /\ unknownResult # completeNoneResult
        /\ unknownResult.variant = "Error"
        /\ unknownResult.error = "CoverageUnavailable"
        /\ completeNoneResult.variant = "Graph"
        /\ completeNoneResult.coverage = "Complete"
        /\ completeNoneResult.edges = {}
        /\ ResultPaths(unknownResult) = {}
        /\ ResultPaths(completeNoneResult) = {}
        /\ MapResult(unknownResult) = NoPublication
        /\ MapResult(completeNoneResult) = NoPublication

CurrentInputIsWellFormed == InputWellFormed(nodes, references)
ReachedHappy ==
    phase = "happy" /\ mapPublication = HappyMap /\
        ResultPaths(happyResult) = HappyOraclePaths
ReachedFailure ==
    phase = "retry" /\ happyResult = HappyGraph /\
        retryResult = RetryGraph /\ mapPublication = NoPublication /\
        TriggerTargetUnresolved \in retryResult.references /\
        ResultPaths(retryResult) = {}
ReachedEdge ==
    phase = "complete-none" /\ unknownResult = UnknownGraph /\
        completeNoneResult = CompleteNoneGraph /\
        unknownResult # completeNoneResult /\
        ResultPaths(completeNoneResult) = {}
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
