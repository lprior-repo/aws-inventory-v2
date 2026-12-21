---- MODULE AssessmentAiv18 ----
EXTENDS Naturals, Sequences, FiniteSets, TLC
CONSTANT Scenario
VARIABLES phase, attempt, sourceInput, targetInput, validSelection, frontier, visited, visits, unresolvedSeen, depthExceeded, status, edges, pathNodes, provenance, evidence, history, pathQueries, cloudRequests, truncation, outputBytes, renderRejected, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence
vars == <<phase, attempt, sourceInput, targetInput, validSelection, frontier, visited, visits, unresolvedSeen, depthExceeded, status, edges, pathNodes, provenance, evidence, history, pathQueries, cloudRequests, truncation, outputBytes, renderRejected, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence>>
Nodes == {"a", "b", "c", "d", "e"}
EdgeAB == [from |-> "a", to |-> "b", relation |-> "attached-to", prov |-> "reviewed-rule", ev |-> "fact-a", resolved |-> TRUE]
EdgeAC == [from |-> "a", to |-> "c", relation |-> "routes-to", prov |-> "model", ev |-> "fact-b", resolved |-> TRUE]
EdgeBC == [from |-> "b", to |-> "c", relation |-> "runs-on", prov |-> "reviewed-rule", ev |-> "fact-c", resolved |-> TRUE]
EdgeCD == [from |-> "c", to |-> "d", relation |-> "routes-to", prov |-> "model", ev |-> "fact-d", resolved |-> TRUE]
EdgeDE == [from |-> "d", to |-> "e", relation |-> "contains", prov |-> "reviewed-rule", ev |-> "fact-e", resolved |-> TRUE]
UnresolvedAB == [from |-> "a", to |-> "b", relation |-> "connects", prov |-> "model", ev |-> "fact-a", resolved |-> FALSE]
StaleEvidenceAB == [EdgeAB EXCEPT !.ev = "fact-b"]
StaleProvenanceBC == [EdgeBC EXCEPT !.prov = "model"]
GraphEdges == CASE Scenario = "disconnected" -> <<EdgeAB>>
    [] Scenario \in {"no-path-recovery", "consecutive"} -> <<EdgeAB, EdgeBC>>
    [] Scenario = "unverified" -> <<EdgeAB>>
    [] Scenario = "partial" -> <<UnresolvedAB>>
    [] Scenario \in {"depth", "bounded"} -> <<EdgeAB, EdgeBC, EdgeCD, EdgeDE>>
    [] Scenario = "visits" -> <<EdgeAB, EdgeAC, EdgeBC>>
    [] OTHER -> <<EdgeAB, EdgeBC>>
GraphEdgeSet == {EdgeAB, EdgeAC, EdgeBC, EdgeCD, EdgeDE, UnresolvedAB}
CandidateEdgeSet == GraphEdgeSet \cup {StaleEvidenceAB, StaleProvenanceBC}
ActualGraphEdge(edge) == \E index \in 1..Len(GraphEdges): GraphEdges[index] = edge
SourceForAttempt == IF Scenario = "absent" THEN "none" ELSE IF Scenario = "foreign" THEN "outside" ELSE "a"
TargetForAttempt == IF Scenario = "invalid" \/ Scenario = "target-foreign" THEN "outside" ELSE IF Scenario = "target-absent" THEN "none" ELSE IF Scenario \in {"edge", "output", "unverified"} THEN "b" ELSE IF Scenario = "depth" THEN "e" ELSE IF Scenario = "bounded" THEN "d" ELSE IF Scenario = "visits" THEN "e" ELSE IF Scenario \in {"no-path-recovery", "consecutive"} /\ attempt = 2 THEN "e" ELSE "c"
Attempts == IF Scenario \in {"recovery", "no-path-recovery", "consecutive"} THEN 2 ELSE 1
MaxDepth == IF Scenario = "depth" THEN 2 ELSE 3
MaxVisits == IF Scenario = "visits" THEN 1 ELSE 32
OutputLimit == IF Scenario = "output" THEN 3 ELSE IF Scenario = "edge" THEN 4 ELSE IF Scenario \in {"recovery", "no-path-recovery"} /\ attempt = 1 THEN 3 ELSE 8
OutputBaseBytes == 2
OutputEdgeBytes == 2
CompleteCoverage == ~\E index \in 1..Len(GraphEdges): ~GraphEdges[index].resolved
Statuses == {"empty", "invalid", "invalid-route", "paths", "no-path", "unknown", "truncated", "output-error"}
Range(seq) == { seq[i] : i \in 1..Len(seq) }
IsSearchState(s) ==
    /\ s.node \in Nodes
    /\ Len(s.nodes) <= MaxDepth + 1
    /\ Len(s.pathEdges) <= MaxDepth
    /\ \A j \in 1..Len(s.nodes): s.nodes[j] \in Nodes
    /\ \A j \in 1..Len(s.pathEdges): s.pathEdges[j] \in GraphEdgeSet
    /\ s.edgeIndex \in 1..(Len(GraphEdges) + 1)
PathProvenance(path) == [i \in 1..Len(path) |-> path[i].prov]
PathEvidence(path) == [i \in 1..Len(path) |-> path[i].ev]
CandidateEdgesForScenario(nextEdges) ==
    IF Scenario = "mismatch" THEN
        <<[nextEdges[1] EXCEPT !.ev = StaleEvidenceAB.ev],
          [nextEdges[2] EXCEPT !.prov = StaleProvenanceBC.prov]>>
    ELSE IF Scenario = "unverified" THEN
        <<UnresolvedAB>>
    ELSE nextEdges
CandidateEdgeMembership ==
    \A i \in 1..Len(candidateEdges): ActualGraphEdge(candidateEdges[i])
CandidateMetadataMatches ==
    candidateProvenance = PathProvenance(candidateEdges)
    /\ candidateEvidence = PathEvidence(candidateEdges)
    /\ CandidateEdgeMembership
CandidateEdgeShapeMismatch ==
    \E i \in 1..Len(candidateEdges):
        IF i + 1 <= Len(candidateNodes)
        THEN candidateEdges[i].from # candidateNodes[i]
            \/ candidateEdges[i].to # candidateNodes[i + 1]
            \/ ~candidateEdges[i].resolved
        ELSE TRUE
CandidateRouteMismatch ==
    IF Len(candidateNodes) = 0 THEN
        Len(candidateEdges) # 0 \/ ~CandidateMetadataMatches
    ELSE
        Len(candidateNodes) # Len(candidateEdges) + 1
        \/ candidateNodes[1] # sourceInput
        \/ candidateNodes[Len(candidateNodes)] # targetInput
        \/ CandidateEdgeShapeMismatch
        \/ ~CandidateMetadataMatches
AttemptOutputBytes == OutputBaseBytes + OutputEdgeBytes * Len(candidateEdges)
AdvanceHead(queue) == <<[Head(queue) EXCEPT !.edgeIndex = @ + 1]>> \o Tail(queue)
    Init ==
    /\ Scenario \in {"happy", "consecutive", "disconnected", "no-path-recovery", "partial", "invalid", "absent", "foreign", "target-absent", "target-foreign", "depth", "bounded", "visits", "output", "edge", "recovery", "mismatch", "unverified"}
    /\ phase = "idle"
    /\ attempt = 0
    /\ sourceInput = "none"
    /\ targetInput = "none"
    /\ validSelection = FALSE
    /\ frontier = <<>>
    /\ visited = {}
    /\ visits = 0
    /\ unresolvedSeen = FALSE
    /\ depthExceeded = FALSE
    /\ status = "empty"
    /\ edges = <<>>
    /\ pathNodes = <<>>
    /\ provenance = <<>>
    /\ evidence = <<>>
    /\ history = <<>>
    /\ pathQueries = 0
    /\ cloudRequests = 0
    /\ truncation = "none"
    /\ outputBytes = 0
    /\ renderRejected = FALSE
    /\ candidateEdges = <<>>
    /\ candidateNodes = <<>>
    /\ candidateProvenance = <<>>
    /\ candidateEvidence = <<>>
BeginSelection ==
    /\ phase \in {"idle", "published"}
    /\ attempt < Attempts
    /\ (Scenario \notin {"consecutive", "no-path-recovery"} \/ attempt = 0)
    /\ phase' = "selected"
    /\ attempt' = attempt + 1
    /\ sourceInput' = SourceForAttempt
    /\ targetInput' = TargetForAttempt
    /\ validSelection' = (SourceForAttempt \in Nodes /\ targetInput' \in Nodes)
    /\ frontier' = <<>>
    /\ visited' = {}
    /\ visits' = 0
    /\ unresolvedSeen' = FALSE
    /\ depthExceeded' = FALSE
    /\ status' = "empty"
    /\ edges' = <<>>
    /\ pathNodes' = <<>>
    /\ provenance' = <<>>
    /\ evidence' = <<>>
    /\ truncation' = "none"
    /\ outputBytes' = 0
    /\ renderRejected' = FALSE
    /\ candidateEdges' = <<>>
    /\ candidateNodes' = <<>>
    /\ candidateProvenance' = <<>>
    /\ candidateEvidence' = <<>>
    /\ UNCHANGED <<history, pathQueries, cloudRequests>>
RejectSelection ==
    /\ phase = "selected"
    /\ ~validSelection
    /\ phase' = "published"
    /\ status' = "invalid"
    /\ history' = Append(history, "invalid")
    /\ UNCHANGED <<attempt, sourceInput, targetInput, validSelection, frontier, visited, visits, unresolvedSeen, depthExceeded, edges, pathNodes, provenance, evidence, pathQueries, cloudRequests, truncation, outputBytes, renderRejected, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence>>
StartSearch ==
    /\ phase = "selected"
    /\ validSelection
    /\ sourceInput \in Nodes
    /\ targetInput \in Nodes
    /\ phase' = "searching"
    /\ frontier' = <<[node |-> sourceInput, nodes |-> <<sourceInput>>, pathEdges |-> <<>>, edgeIndex |-> 1]>>
    /\ visited' = {sourceInput}
    /\ visits' = 0
    /\ pathQueries' = pathQueries + 1
    /\ UNCHANGED <<attempt, sourceInput, targetInput, validSelection, unresolvedSeen, depthExceeded, status, edges, pathNodes, provenance, evidence, history, cloudRequests, truncation, outputBytes, renderRejected, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence>>
SearchVisitLimit ==
    /\ phase = "searching"
    /\ frontier # <<>>
    /\ Head(frontier).edgeIndex <= Len(GraphEdges)
    /\ visits >= MaxVisits
    /\ LET current == Head(frontier)
           edge == GraphEdges[current.edgeIndex]
       IN edge.from = current.node
    /\ phase' = "published"
    /\ status' = "truncated"
    /\ truncation' = "visits"
    /\ history' = Append(history, "truncated")
    /\ frontier' = <<>>
    /\ UNCHANGED <<attempt, sourceInput, targetInput, validSelection, visited, visits, unresolvedSeen, depthExceeded, edges, pathNodes, provenance, evidence, pathQueries, cloudRequests, outputBytes, renderRejected, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence>>
SearchRetireNode ==
    /\ phase = "searching"
    /\ frontier # <<>>
    /\ Head(frontier).edgeIndex > Len(GraphEdges)
    /\ frontier' = Tail(frontier)
    /\ UNCHANGED <<phase, attempt, sourceInput, targetInput, validSelection, visited, visits, unresolvedSeen, depthExceeded, status, edges, pathNodes, provenance, evidence, history, pathQueries, cloudRequests, truncation, outputBytes, renderRejected, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence>>
RestartSelection ==
    /\ Scenario \in {"no-path-recovery", "consecutive"}
    /\ phase = "published"
    /\ (status = "paths" \/ (Scenario = "no-path-recovery" /\ status = "output-error"))
    /\ attempt = 1
    /\ attempt' = attempt + 1
    /\ phase' = "selected"
    /\ sourceInput' = SourceForAttempt
    /\ targetInput' = "e"
    /\ validSelection' = (SourceForAttempt \in Nodes /\ targetInput' \in Nodes)
    /\ status' = "empty"
    /\ frontier' = <<>>
    /\ visited' = {}
    /\ visits' = 0
    /\ unresolvedSeen' = FALSE
    /\ depthExceeded' = FALSE
    /\ edges' = <<>>
    /\ pathNodes' = <<>>
    /\ provenance' = <<>>
    /\ evidence' = <<>>
    /\ truncation' = "none"
    /\ outputBytes' = 0
    /\ renderRejected' = FALSE
    /\ candidateEdges' = <<>>
    /\ candidateNodes' = <<>>
    /\ candidateProvenance' = <<>>
    /\ candidateEvidence' = <<>>
    /\ UNCHANGED <<history, pathQueries, cloudRequests>>
SearchUnresolvedEdge ==
    /\ phase = "searching"
    /\ frontier # <<>>
    /\ Head(frontier).edgeIndex <= Len(GraphEdges)
    /\ visits < MaxVisits
    /\ LET current == Head(frontier)
           edge == GraphEdges[current.edgeIndex]
       IN edge.from = current.node /\ ~edge.resolved
    /\ frontier' = AdvanceHead(frontier)
    /\ visits' = visits + 1
    /\ unresolvedSeen' = TRUE
    /\ UNCHANGED <<phase, attempt, sourceInput, targetInput, validSelection, visited, depthExceeded, status, edges, pathNodes, provenance, evidence, history, pathQueries, cloudRequests, truncation, outputBytes, renderRejected, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence>>
SearchSkipEdge ==
    /\ phase = "searching"
    /\ frontier # <<>>
    /\ Head(frontier).edgeIndex <= Len(GraphEdges)
    /\ LET current == Head(frontier)
           edge == GraphEdges[current.edgeIndex]
       IN (edge.from # current.node \/ (edge.resolved /\ edge.to \in visited))
             /\ (edge.from # current.node \/ visits < MaxVisits)
    /\ frontier' = AdvanceHead(frontier)
    /\ visits' = IF LET current == Head(frontier)
                         edge == GraphEdges[current.edgeIndex]
                     IN edge.from = current.node
                 THEN visits + 1
                 ELSE visits
    /\ UNCHANGED <<phase, attempt, sourceInput, targetInput, validSelection, visited, unresolvedSeen, depthExceeded, status, edges, pathNodes, provenance, evidence, history, pathQueries, cloudRequests, truncation, outputBytes, renderRejected, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence>>
SearchDepthEdge ==
    /\ phase = "searching"
    /\ frontier # <<>>
    /\ Head(frontier).edgeIndex <= Len(GraphEdges)
    /\ visits < MaxVisits
    /\ LET current == Head(frontier)
           edge == GraphEdges[current.edgeIndex]
       IN edge.from = current.node /\ edge.resolved /\ edge.to \notin visited
          /\ Len(current.pathEdges) >= MaxDepth
    /\ frontier' = AdvanceHead(frontier)
    /\ visits' = visits + 1
    /\ depthExceeded' = TRUE
    /\ UNCHANGED <<phase, attempt, sourceInput, targetInput, validSelection, visited, unresolvedSeen, status, edges, pathNodes, provenance, evidence, history, pathQueries, cloudRequests, truncation, outputBytes, renderRejected, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence>>
SearchResolvedEdge ==
    /\ phase = "searching"
    /\ frontier # <<>>
    /\ Head(frontier).edgeIndex <= Len(GraphEdges)
    /\ visits < MaxVisits
    /\ LET current == Head(frontier)
           edge == GraphEdges[current.edgeIndex]
       IN edge.from = current.node /\ edge.resolved /\ edge.to \notin visited
          /\ Len(current.pathEdges) < MaxDepth
    /\ visits' = visits + 1
    /\ LET head == Head(frontier)
           edge == GraphEdges[head.edgeIndex]
           nextEdges == Append(head.pathEdges, edge)
           nextNodes == Append(head.nodes, edge.to)
           renderedEdges == CandidateEdgesForScenario(nextEdges)
           nextState == [node |-> edge.to, nodes |-> nextNodes, pathEdges |-> nextEdges, edgeIndex |-> 1]
       IN IF edge.to = targetInput
          THEN /\ phase' = "rendering"
               /\ frontier' = <<>>
               /\ visited' = visited
               /\ candidateEdges' = renderedEdges
               /\ candidateNodes' = nextNodes
               /\ candidateProvenance' = PathProvenance(renderedEdges)
               /\ candidateEvidence' = PathEvidence(renderedEdges)
          ELSE /\ frontier' = AdvanceHead(frontier) \o <<nextState>>
               /\ visited' = visited \cup {edge.to}
               /\ UNCHANGED <<phase, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence>>
    /\ UNCHANGED <<attempt, sourceInput, targetInput, validSelection, unresolvedSeen, depthExceeded, status, edges, pathNodes, provenance, evidence, history, pathQueries, cloudRequests, truncation, outputBytes, renderRejected>>
SearchExhausted ==
    /\ phase = "searching"
    /\ frontier = <<>>
    /\ phase' = "published"
    /\ status' = IF depthExceeded THEN "truncated" ELSE IF unresolvedSeen \/ ~CompleteCoverage THEN "unknown" ELSE "no-path"
    /\ truncation' = IF depthExceeded THEN "depth" ELSE "none"
    /\ history' = Append(history, IF depthExceeded THEN "truncated" ELSE IF unresolvedSeen \/ ~CompleteCoverage THEN "unknown" ELSE "no-path")
    /\ UNCHANGED <<attempt, sourceInput, targetInput, validSelection, frontier, visited, visits, unresolvedSeen, depthExceeded, edges, pathNodes, provenance, evidence, pathQueries, cloudRequests, outputBytes, renderRejected, candidateEdges, candidateNodes, candidateProvenance, candidateEvidence>>
RejectRouteMismatch ==
    /\ phase = "rendering"
    /\ Scenario \in {"mismatch", "unverified"}
    /\ CandidateRouteMismatch
    /\ phase' = "published"
    /\ status' = "invalid-route"
    /\ history' = Append(history, "invalid-route")
    /\ outputBytes' = AttemptOutputBytes
    /\ renderRejected' = TRUE
    /\ edges' = <<>>
    /\ pathNodes' = <<>>
    /\ provenance' = <<>>
    /\ evidence' = <<>>
    /\ candidateEdges' = <<>>
    /\ candidateNodes' = <<>>
    /\ candidateProvenance' = <<>>
    /\ candidateEvidence' = <<>>
    /\ UNCHANGED <<attempt, sourceInput, targetInput, validSelection, frontier, visited, visits, unresolvedSeen, depthExceeded, pathQueries, cloudRequests, truncation>>
RejectOversizeOutput ==
    /\ phase = "rendering"
    /\ AttemptOutputBytes > OutputLimit
    /\ phase' = "published"
    /\ status' = "output-error"
    /\ history' = Append(history, "output-error")
    /\ outputBytes' = AttemptOutputBytes
    /\ renderRejected' = TRUE
    /\ edges' = <<>>
    /\ pathNodes' = <<>>
    /\ provenance' = <<>>
    /\ evidence' = <<>>
    /\ candidateEdges' = <<>>
    /\ candidateNodes' = <<>>
    /\ candidateProvenance' = <<>>
    /\ candidateEvidence' = <<>>
    /\ UNCHANGED <<attempt, sourceInput, targetInput, validSelection, frontier, visited, visits, unresolvedSeen, depthExceeded, pathQueries, cloudRequests, truncation>>
PublishPath ==
    /\ phase = "rendering"
    /\ AttemptOutputBytes <= OutputLimit
    /\ ~CandidateRouteMismatch
    /\ phase' = "published"
    /\ status' = "paths"
    /\ history' = Append(history, "paths")
    /\ outputBytes' = AttemptOutputBytes
    /\ renderRejected' = FALSE
    /\ edges' = candidateEdges
    /\ pathNodes' = candidateNodes
    /\ provenance' = candidateProvenance
    /\ evidence' = candidateEvidence
    /\ candidateEdges' = <<>>
    /\ candidateNodes' = <<>>
    /\ candidateProvenance' = <<>>
    /\ candidateEvidence' = <<>>
    /\ UNCHANGED <<attempt, sourceInput, targetInput, validSelection, frontier, visited, visits, unresolvedSeen, depthExceeded, pathQueries, cloudRequests, truncation>>
Terminal ==
    /\ phase = "published"
    /\ attempt = Attempts
    /\ UNCHANGED vars
Next == BeginSelection \/ RejectSelection \/ StartSearch \/ SearchVisitLimit \/ SearchRetireNode \/ RestartSelection \/ SearchUnresolvedEdge \/ SearchSkipEdge \/ SearchDepthEdge \/ SearchResolvedEdge \/ SearchExhausted \/ RejectRouteMismatch \/ RejectOversizeOutput \/ PublishPath \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"idle", "selected", "searching", "rendering", "published"}
    /\ attempt \in 0..Attempts
    /\ sourceInput \in Nodes \cup {"none", "outside"}
    /\ targetInput \in Nodes \cup {"none", "outside"}
    /\ validSelection \in BOOLEAN
    /\ Len(frontier) <= Cardinality(Nodes)
    /\ \A i \in 1..Len(frontier): IsSearchState(frontier[i])
    /\ visited \subseteq Nodes
    /\ visits \in 0..MaxVisits
    /\ unresolvedSeen \in BOOLEAN
    /\ depthExceeded \in BOOLEAN
    /\ status \in Statuses
    /\ edges \in Seq(GraphEdgeSet)
    /\ Len(edges) <= MaxDepth
    /\ pathNodes \in Seq(Nodes)
    /\ Len(pathNodes) <= MaxDepth + 1
    /\ provenance \in Seq({"reviewed-rule", "model"})
    /\ evidence \in Seq({"fact-a", "fact-b", "fact-c", "fact-d", "fact-e"})
    /\ history \in Seq(Statuses)
    /\ Len(history) <= Attempts
    /\ pathQueries \in 0..Attempts
    /\ cloudRequests = 0
    /\ truncation \in {"none", "depth", "visits"}
    /\ outputBytes \in 0..(OutputBaseBytes + OutputEdgeBytes * MaxDepth)
    /\ renderRejected \in BOOLEAN
    /\ candidateEdges \in Seq(CandidateEdgeSet)
    /\ Len(candidateEdges) <= MaxDepth
    /\ candidateNodes \in Seq(Nodes)
    /\ Len(candidateNodes) <= MaxDepth + 1
    /\ candidateProvenance \in Seq({"reviewed-rule", "model"})
    /\ candidateEvidence \in Seq({"fact-a", "fact-b", "fact-c", "fact-d", "fact-e"})
Aligned == (status = "paths" => Len(edges) = Len(provenance) /\ Len(edges) = Len(evidence) /\ Len(edges) + 1 = Len(pathNodes) /\ provenance = PathProvenance(edges) /\ evidence = PathEvidence(edges))
    /\ (status = "invalid-route" => renderRejected /\ edges = <<>> /\ pathNodes = <<>> /\ provenance = <<>> /\ evidence = <<>> /\ candidateEdges = <<>> /\ candidateNodes = <<>> /\ candidateProvenance = <<>> /\ candidateEvidence = <<>>)
PathHasCorrectEndpoints == status = "paths" => Len(edges) > 0 /\ pathNodes[1] = sourceInput /\ pathNodes[Len(pathNodes)] = targetInput /\ \A i \in 1..Len(edges): edges[i].from = pathNodes[i] /\ edges[i].to = pathNodes[i + 1]
PathContainsOnlyVerifiedGraphEdges == status = "paths" => \A i \in 1..Len(edges): ActualGraphEdge(edges[i]) /\ edges[i].resolved
SelectionValidBeforeQuery == pathQueries > 0 => validSelection /\ sourceInput \in Nodes /\ targetInput \in Nodes
NoQueryForInvalidSelection == status = "invalid" => pathQueries = 0
CloudIsolation == cloudRequests = 0
NoFalseNoPath == status = "no-path" => CompleteCoverage /\ ~unresolvedSeen /\ ~depthExceeded /\ frontier = <<>>
SelectionClassificationMatchesInputs == validSelection = (sourceInput \in Nodes /\ targetInput \in Nodes)
SearchAccountingBounded == visits <= MaxVisits /\ Len(frontier) <= Cardinality(Nodes) /\ visited \subseteq Nodes /\ Len(history) <= Attempts /\ pathQueries <= Attempts
FrontierPathsAreVerified == \A state \in Range(frontier): state.node \in visited /\ state.nodes[Len(state.nodes)] = state.node /\ Len(state.nodes) = Len(state.pathEdges) + 1 /\ \A i \in 1..Len(state.pathEdges): state.pathEdges[i].from = state.nodes[i] /\ state.pathEdges[i].to = state.nodes[i + 1] /\ state.pathEdges[i].resolved
OutputAdmissionIsInclusive == status = "paths" => outputBytes <= OutputLimit
UnknownIsNotAbsence == status = "unknown" => ~CompleteCoverage \/ unresolvedSeen
BoundedIsNotAbsence == status = "truncated" => truncation \in {"depth", "visits"} /\ edges = <<>> /\ provenance = <<>> /\ evidence = <<>>
OutputRejectionIsAtomic == status = "output-error" => renderRejected /\ edges = <<>> /\ pathNodes = <<>> /\ provenance = <<>> /\ evidence = <<>> /\ candidateEdges = <<>> /\ candidateNodes = <<>> /\ candidateProvenance = <<>> /\ candidateEvidence = <<>>
NoStalePublicationWhileSelecting == phase = "selected" => status = "empty" /\ edges = <<>> /\ pathNodes = <<>> /\ provenance = <<>> /\ evidence = <<>> /\ candidateEdges = <<>> /\ candidateNodes = <<>> /\ candidateProvenance = <<>> /\ candidateEvidence = <<>>
NoInvalidSelectionQuery == phase \in {"searching", "rendering"} => validSelection /\ sourceInput \in Nodes /\ targetInput \in Nodes
NoPartialPathPublication == phase = "published" /\ status \in {"invalid", "invalid-route", "no-path", "unknown", "truncated", "output-error"} => edges = <<>> /\ pathNodes = <<>> /\ provenance = <<>> /\ evidence = <<>>
RecoveryClearsRejectedOutput == Scenario \in {"recovery", "no-path-recovery"} /\ attempt = 2 /\ phase = "selected" => status = "empty" /\ edges = <<>> /\ pathNodes = <<>> /\ provenance = <<>> /\ evidence = <<>> /\ outputBytes = 0 /\ ~renderRejected
NoStaleNoPathPublication == Scenario = "no-path-recovery" /\ attempt = 2 /\ phase = "published" /\ status = "no-path" => edges = <<>> /\ pathNodes = <<>> /\ provenance = <<>> /\ evidence = <<>>
RecoverySequence == Scenario = "recovery" /\ attempt = 2 /\ phase = "published" /\ status = "paths" => history = <<"output-error", "paths">> /\ outputBytes <= OutputLimit
ConsecutiveSelectionSequence == Scenario = "consecutive" /\ attempt = 2 /\ phase = "published" /\ status = "no-path" => history = <<"paths", "no-path">> /\ edges = <<>>
NoPathRecoverySequence == Scenario = "no-path-recovery" /\ attempt = 2 /\ phase = "published" /\ status = "no-path" => history = <<"output-error", "no-path">> /\ edges = <<>>
ReachHappy == Scenario = "happy" /\ phase = "published" /\ status = "paths" /\ history = <<"paths">> /\ edges = <<EdgeAB, EdgeBC>>
ReachRouteMismatch == Scenario = "mismatch" /\ phase = "published" /\ status = "invalid-route" /\ history = <<"invalid-route">> /\ edges = <<>> /\ renderRejected
ReachUnverified == Scenario = "unverified" /\ phase = "published" /\ status = "invalid-route" /\ history = <<"invalid-route">> /\ edges = <<>> /\ renderRejected
ReachDisconnected == Scenario = "disconnected" /\ phase = "published" /\ status = "no-path" /\ history = <<"no-path">>
ReachConsecutive == Scenario = "consecutive" /\ phase = "published" /\ attempt = 1 /\ status = "paths" /\ history = <<"paths">> /\ edges = <<EdgeAB, EdgeBC>>
ReachConsecutiveFinal == Scenario = "consecutive" /\ phase = "published" /\ attempt = 2 /\ status = "no-path" /\ history = <<"paths", "no-path">> /\ edges = <<>>
ReachPartial == Scenario = "partial" /\ phase = "published" /\ status = "unknown" /\ history = <<"unknown">>
ReachInvalid == Scenario = "invalid" /\ phase = "published" /\ status = "invalid" /\ targetInput = "outside" /\ pathQueries = 0
ReachAbsent == Scenario = "absent" /\ phase = "published" /\ status = "invalid" /\ sourceInput = "none" /\ pathQueries = 0
ReachForeign == Scenario = "foreign" /\ phase = "published" /\ status = "invalid" /\ sourceInput = "outside" /\ pathQueries = 0
ReachTargetAbsent == Scenario = "target-absent" /\ phase = "published" /\ status = "invalid" /\ targetInput = "none" /\ pathQueries = 0
ReachTargetForeign == Scenario = "target-foreign" /\ phase = "published" /\ status = "invalid" /\ targetInput = "outside" /\ pathQueries = 0
ReachBounded == Scenario = "bounded" /\ phase = "published" /\ status = "paths" /\ history = <<"paths">> /\ outputBytes = OutputBaseBytes + OutputEdgeBytes * 3 /\ edges = <<EdgeAB, EdgeBC, EdgeCD>>
ReachDepth == Scenario = "depth" /\ phase = "published" /\ status = "truncated" /\ truncation = "depth" /\ history = <<"truncated">>
ReachVisits == Scenario = "visits" /\ phase = "published" /\ status = "truncated" /\ truncation = "visits" /\ history = <<"truncated">>
ReachOutput == Scenario = "output" /\ phase = "published" /\ status = "output-error" /\ renderRejected /\ edges = <<>> /\ history = <<"output-error">>
ReachEdge == Scenario = "edge" /\ phase = "published" /\ status = "paths" /\ outputBytes = OutputLimit /\ history = <<"paths">> /\ edges = <<EdgeAB>>
ReachRecovery == Scenario = "recovery" /\ phase = "published" /\ attempt = 2 /\ status = "paths" /\ history = <<"output-error", "paths">> /\ edges = <<EdgeAB, EdgeBC>>
ReachNoPathRecovery == Scenario = "no-path-recovery" /\ phase = "published" /\ attempt = 1 /\ status = "output-error" /\ history = <<"output-error">> /\ renderRejected /\ edges = <<>>
ReachNoPathRecoveryFinal == Scenario = "no-path-recovery" /\ phase = "published" /\ attempt = 2 /\ status = "no-path" /\ history = <<"output-error", "no-path">> /\ edges = <<>>
NotReachedHappy == ~ReachHappy
NotReachedRouteMismatch == ~ReachRouteMismatch
NotReachedUnverified == ~ReachUnverified
NotReachedDisconnected == ~ReachDisconnected
NotReachedConsecutiveFinal == ~ReachConsecutiveFinal
NotReachedPartial == ~ReachPartial
NotReachedInvalid == ~ReachInvalid
NotReachedAbsent == ~ReachAbsent
NotReachedForeign == ~ReachForeign
NotReachedTargetAbsent == ~ReachTargetAbsent
NotReachedTargetForeign == ~ReachTargetForeign
NotReachedBounded == ~ReachBounded
NotReachedDepth == ~ReachDepth
NotReachedVisits == ~ReachVisits
NotReachedOutput == ~ReachOutput
NotReachedEdge == ~ReachEdge
NotReachedRecovery == ~ReachRecovery
NotReachedNoPathRecovery == ~ReachNoPathRecovery
NotReachedNoPathRecoveryFinal == ~ReachNoPathRecoveryFinal
====
