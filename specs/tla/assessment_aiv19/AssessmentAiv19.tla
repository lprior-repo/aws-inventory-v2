---- MODULE AssessmentAiv19 ----
EXTENDS Naturals, FiniteSets, Sequences
CONSTANTS MaxSteps, NodeLimit, EdgeLimit, FindingLimit, LabelByteLimit,
    OutputByteLimit, InitialNodes, InitialEdges, InitialFindings,
    InitialLabelBytes, InitialOutputBytes, InitialCoverage, InitialXmlValid,
    InitialMarkup, EscapedNodes, EscapedEdges, EscapedFindings,
    EscapedLabelBytes, EscapedOutputBytes, EscapedCoverage,
    EscapedXmlValid, EscapedMarkup, RejectedNodes, RejectedEdges,
    RejectedFindings, RejectedLabelBytes, RejectedOutputBytes,
    RejectedCoverage, RejectedXmlValid, RejectedMarkup, RecoveryNodes,
    RecoveryEdges, RecoveryFindings, RecoveryLabelBytes, RecoveryOutputBytes,
    RecoveryCoverage, RecoveryXmlValid, RecoveryMarkup
VARIABLES phase, output, calls, history
vars == <<phase, output, calls, history>>

EmptyResult == [accepted |-> FALSE, coverage |-> "Rejected", nodes |-> 0, edges |-> 0, findings |-> 0,
    labelBytes |-> 0, bytes |-> 0, resourceIds |-> {}, edgeIds |-> {},
    findingIds |-> {}, elementIds |-> {}, markupPreserved |-> FALSE,
    escapedMarkup |-> FALSE, activeMarkup |-> FALSE]
Init == /\ phase = "ready" /\ output = EmptyResult /\ calls = 0 /\ history = <<>>

CountsFit(nodes, edges, findings) ==
    nodes <= NodeLimit /\ edges <= EdgeLimit /\ findings <= FindingLimit
Fits(nodes, edges, findings, labels, bytes, coverage, xmlValid) ==
    coverage \in {"Complete", "Partial"} /\ xmlValid /\ CountsFit(nodes, edges, findings)
    /\ labels <= LabelByteLimit /\ bytes <= OutputByteLimit
ResourceIds(nodes) == {<<"resource", index>> : index \in 1..nodes}
EdgeIds(edges) == {<<"relationship", index>> : index \in 1..edges}
FindingIds(findings) == {<<"finding", index>> : index \in 1..findings}
Render(nodes, edges, findings, labels, bytes, coverage, xmlValid, markup) ==
    IF Fits(nodes, edges, findings, labels, bytes, coverage, xmlValid)
    THEN LET resources == ResourceIds(nodes)
             relations == EdgeIds(edges)
             findingsSet == FindingIds(findings)
         IN [accepted |-> TRUE, coverage |-> coverage, nodes |-> nodes, edges |-> edges,
             findings |-> findings, labelBytes |-> labels, bytes |-> bytes,
             resourceIds |-> resources, edgeIds |-> relations,
             findingIds |-> findingsSet,
             elementIds |-> resources \union relations \union findingsSet,
             markupPreserved |-> TRUE, escapedMarkup |-> markup,
             activeMarkup |-> FALSE]
    ELSE EmptyResult

RenderInitial ==
    /\ calls = 0 /\ phase = "ready"
    /\ output' = Render(InitialNodes, InitialEdges, InitialFindings,
        InitialLabelBytes, InitialOutputBytes, InitialCoverage, InitialXmlValid,
        InitialMarkup)
    /\ calls' = 1 /\ history' = Append(history, output')
    /\ phase' = IF output'.accepted THEN "published" ELSE "rejected"

RenderAdverseMarkup ==
    /\ calls = 1 /\ phase = "published"
    /\ output' = Render(EscapedNodes, EscapedEdges, EscapedFindings,
        EscapedLabelBytes, EscapedOutputBytes, EscapedCoverage,
        EscapedXmlValid, EscapedMarkup)
    /\ calls' = 2 /\ history' = Append(history, output')
    /\ phase' = IF output'.accepted THEN "published" ELSE "rejected"

RenderAdverseInvalid ==
    /\ calls = 2 /\ phase = "published"
    /\ output' = Render(RejectedNodes, RejectedEdges, RejectedFindings,
        RejectedLabelBytes, RejectedOutputBytes, RejectedCoverage,
        RejectedXmlValid, RejectedMarkup)
    /\ calls' = 3 /\ history' = Append(history, output')
    /\ phase' = IF output'.accepted THEN "published" ELSE "rejected"

RenderRecovery ==
    /\ calls = 3 /\ phase = "rejected"
    /\ output' = Render(RecoveryNodes, RecoveryEdges, RecoveryFindings,
        RecoveryLabelBytes, RecoveryOutputBytes, RecoveryCoverage,
        RecoveryXmlValid, RecoveryMarkup)
    /\ calls' = 4 /\ history' = Append(history, output')
    /\ phase' = IF output'.accepted THEN "published" ELSE "rejected"

Terminal == calls = MaxSteps /\ UNCHANGED vars
Next == RenderInitial \/ RenderAdverseMarkup \/ RenderAdverseInvalid \/ RenderRecovery \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "published", "rejected"}
    /\ calls \in 0..MaxSteps
    /\ Len(history) = calls
    /\ output.accepted \in BOOLEAN
    /\ output.coverage \in {"Complete", "Partial", "Rejected"}
    /\ output.nodes \in 0..NodeLimit
    /\ output.edges \in 0..EdgeLimit
    /\ output.findings \in 0..FindingLimit
    /\ output.labelBytes \in 0..LabelByteLimit
    /\ output.bytes \in 0..OutputByteLimit
    /\ output.markupPreserved \in BOOLEAN
    /\ output.escapedMarkup \in BOOLEAN
    /\ output.activeMarkup \in BOOLEAN

AcceptedIdsAreUnique ==
    output.accepted =>
        Cardinality(output.resourceIds) = output.nodes
        /\ Cardinality(output.edgeIds) = output.edges
        /\ Cardinality(output.findingIds) = output.findings
        /\ Cardinality(output.elementIds) = output.nodes + output.edges + output.findings
EscapingPreservesOnlyText ==
    output.accepted => output.markupPreserved /\ ~output.activeMarkup
        /\ (output.escapedMarkup => ~output.activeMarkup)
RejectedIsEmpty ==
    ~output.accepted =>
        output.nodes = 0 /\ output.edges = 0 /\ output.findings = 0
        /\         output.coverage = "Rejected"
        /\ output.labelBytes = 0 /\ output.bytes = 0
        /\ output.resourceIds = {} /\ output.edgeIds = {}
        /\ output.findingIds = {} /\ output.elementIds = {}
        /\ ~output.markupPreserved /\ ~output.escapedMarkup /\ ~output.activeMarkup
EmptyGraphHasNoElements ==
    output.accepted /\ output.nodes = 0 /\ output.edges = 0 /\ output.findings = 0
    => output.elementIds = {}
WithinBounds ==
    output.accepted =>
        CountsFit(output.nodes, output.edges, output.findings)
        /\ output.labelBytes <= LabelByteLimit
        /\ output.bytes <= OutputByteLimit
OrderedLatestResult == Len(history) = 0 \/ output = history[Len(history)]
AdverseMarkupRenderedWithoutActivation ==
    calls >= 2 => history[2].accepted /\ history[2].markupPreserved
        /\ history[2].escapedMarkup /\ ~history[2].activeMarkup
AdverseCoverageIsPreserved ==
    calls >= 2 => history[2].coverage = EscapedCoverage
RecoveryProducesAcceptedOutput == calls = 4 => output.accepted
NotReachedHappy == ~output.accepted
NotReachedFailure == calls < 3 \/ output.accepted
NotReachedEdge ==
    ~(output.accepted /\ output.nodes = NodeLimit
      /\ output.edges = EdgeLimit /\ output.findings = FindingLimit
      /\ output.labelBytes = LabelByteLimit /\ output.bytes = OutputByteLimit)
====
