---- MODULE AssessmentAiv21 ----
EXTENDS Naturals, Sequences, FiniteSets, TLC
CONSTANT Scenario, MaxNodes, MaxEdges, MaxLabels, MaxOutput
Limits == [maxNodes |-> MaxNodes, maxEdges |-> MaxEdges, maxLabels |-> MaxLabels, maxOutput |-> MaxOutput]
LimitsOK == DOMAIN Limits = {"maxNodes", "maxEdges", "maxLabels", "maxOutput"}
    /\ Limits.maxNodes \in Nat /\ Limits.maxEdges \in Nat
    /\ Limits.maxLabels \in Nat /\ Limits.maxOutput \in Nat

VARIABLE phase, attempt, measuredBytes, outputBytes, cells, failed,
    previous, nodeIds, edgeEndpoints
vars == <<phase, attempt, measuredBytes, outputBytes, cells, failed,
    previous, nodeIds, edgeEndpoints>>

TextDomain == {"acct-a", "region-a", "kind-a", "source", "target", "related-to", "bad-xml", "invalid-uFFFE"}
SafeText == TextDomain \ {"bad-xml", "invalid-uFFFE"}
SourceKey == [account |-> "acct-a", region |-> "region-a", kind |-> "kind-a", value |-> "source"]
TargetKey == [account |-> "acct-a", region |-> "region-a", kind |-> "kind-a", value |-> "target"]
MalformedKey == [account |-> "acct-a", region |-> "region-a", kind |-> "kind-a", value |-> "invalid-uFFFE"]
ForwardEdge == [source |-> SourceKey, target |-> TargetKey, relation |-> "related-to"]
GraphInput == [nodes |-> <<SourceKey, TargetKey>>, edges |-> <<ForwardEdge>>, labels |-> 100, outputBytes |-> 724]
NoEdgeInput == [nodes |-> <<SourceKey>>, edges |-> <<>>, labels |-> 20, outputBytes |-> 350]
MalformedInput == [nodes |-> <<MalformedKey>>, edges |-> <<>>, labels |-> 20, outputBytes |-> 350]
NodeDomain == {SourceKey, TargetKey, MalformedKey}
Component(value) == [length |-> Len(value), separator |-> 58, value |-> value]
Identity(key) == [prefix |-> "n", account |-> Component(key.account), region |-> Component(key.region),
    kind |-> Component(key.kind), value |-> Component(key.value)]
IdentityComponentsUnique == Cardinality({Identity(key) : key \in NodeDomain}) = Cardinality(NodeDomain)
Input1 == IF Scenario = 3 THEN NoEdgeInput ELSE GraphInput
Input2 == IF Scenario = 2 THEN MalformedInput ELSE IF Scenario = 3 THEN GraphInput ELSE NoEdgeInput
EdgeDomain == {ForwardEdge}
ScenarioOK == Scenario \in {1, 2, 3}
KeyOK(key) == DOMAIN key = {"account", "region", "kind", "value"}
KeyValuesOK(key) == KeyOK(key)
    /\ key.account \in TextDomain /\ key.region \in TextDomain
    /\ key.kind \in TextDomain /\ key.value \in TextDomain
NodeIdentities(input) == [i \in 1..Len(input.nodes) |-> Identity(input.nodes[i])]
DirectedEdges(input) == [i \in 1..Len(input.edges) |->
    [source |-> Identity(input.edges[i].source), target |-> Identity(input.edges[i].target),
        relation |-> input.edges[i].relation]]
XmlSafeKey(key) == KeyValuesOK(key)
    /\ key.account \in SafeText /\ key.region \in SafeText
    /\ key.kind \in SafeText /\ key.value \in SafeText
XmlSafe(input) ==
    /\ \A i \in 1..Len(input.nodes) : XmlSafeKey(input.nodes[i])
    /\ \A i \in 1..Len(input.edges) :
        XmlSafeKey(input.edges[i].source) /\ XmlSafeKey(input.edges[i].target)
            /\ input.edges[i].relation \in SafeText
TopologyPresent(input) ==
    /\ \A i \in 1..Len(input.edges) : input.edges[i].source \in {input.nodes[j] : j \in 1..Len(input.nodes)}
    /\ \A i \in 1..Len(input.edges) : input.edges[i].target \in {input.nodes[j] : j \in 1..Len(input.nodes)}
InputOK(input) ==
    /\ DOMAIN input = {"nodes", "edges", "labels", "outputBytes"}
    /\ ScenarioOK
    /\ input.nodes \in Seq(NodeDomain)
    /\ input.edges \in Seq(EdgeDomain)
    /\ Len(input.nodes) <= Limits.maxNodes + 1
    /\ Len(input.edges) <= Limits.maxEdges + 1
    /\ Cardinality({input.nodes[i] : i \in 1..Len(input.nodes)}) = Len(input.nodes)
    /\ \A i \in 1..Len(input.nodes) : KeyValuesOK(input.nodes[i])
    /\ \A i \in 1..Len(input.edges) : input.edges[i] \in EdgeDomain
        /\ KeyValuesOK(input.edges[i].source) /\ KeyValuesOK(input.edges[i].target)
        /\ input.edges[i].relation \in TextDomain
    /\ input.labels \in 0..(Limits.maxLabels + 1)
    /\ input.outputBytes \in 0..(Limits.maxOutput + 1)

CurrentInput == IF attempt = 1 THEN Input1 ELSE Input2
RejectedByNodes == Len(CurrentInput.nodes) > Limits.maxNodes
RejectedByEdges == Len(CurrentInput.edges) > Limits.maxEdges
RejectedByLabels == CurrentInput.labels > Limits.maxLabels
RejectedByXml == ~XmlSafe(CurrentInput)
RejectedByTopology == ~TopologyPresent(CurrentInput)
PreflightRejected == RejectedByNodes \/ RejectedByEdges \/ RejectedByLabels
    \/ RejectedByXml \/ RejectedByTopology
Init ==
    /\ phase = "start" /\ attempt = 1
    /\ ScenarioOK /\ LimitsOK
    /\ InputOK(Input1) /\ InputOK(Input2)
    /\ IdentityComponentsUnique
    /\ measuredBytes = 0 /\ outputBytes = 0 /\ cells = 0
    /\ failed = FALSE /\ previous = <<>> /\ nodeIds = <<>> /\ edgeEndpoints = <<>>
Begin ==
    /\ phase = "start"
    /\ phase' = IF PreflightRejected THEN "done" ELSE "counting"
    /\ failed' = PreflightRejected
    /\ UNCHANGED <<attempt, measuredBytes, outputBytes, cells, previous, nodeIds, edgeEndpoints>>
Count ==
    /\ phase = "counting" /\ measuredBytes' = CurrentInput.outputBytes
    /\ IF CurrentInput.outputBytes > Limits.maxOutput
          THEN /\ phase' = "done" /\ outputBytes' = 0 /\ cells' = 0
               /\ failed' = TRUE /\ nodeIds' = <<>> /\ edgeEndpoints' = <<>>
          ELSE /\ phase' = "emitted" /\ outputBytes' = CurrentInput.outputBytes
               /\ cells' = Len(CurrentInput.nodes) + Len(CurrentInput.edges) + 2
               /\ failed' = FALSE /\ nodeIds' = NodeIdentities(CurrentInput)
               /\ edgeEndpoints' = DirectedEdges(CurrentInput)
    /\ UNCHANGED <<attempt, previous>>
Finish ==
    /\ phase = "emitted" /\ phase' = "done"
    /\ previous' = <<outputBytes, cells, nodeIds, edgeEndpoints>>
    /\ UNCHANGED <<attempt, measuredBytes, outputBytes, cells, failed, nodeIds, edgeEndpoints>>
Retry ==
    /\ phase = "done" /\ attempt = 1 /\ attempt' = 2
    /\ phase' = "start" /\ measuredBytes' = 0 /\ outputBytes' = 0 /\ cells' = 0
    /\ failed' = FALSE /\ nodeIds' = <<>> /\ edgeEndpoints' = <<>>
    /\ UNCHANGED previous
Next == Begin \/ Count \/ Finish \/ Retry \/
    (phase = "done" /\ attempt = 2 /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

IdentityDomain == {Identity(key) : key \in NodeDomain}
EndpointDomain == {edge \in [source : IdentityDomain, target : IdentityDomain,
    relation : TextDomain] : TRUE}
InputDomain == {input \in [nodes : Seq(NodeDomain), edges : Seq(EdgeDomain),
    labels : 0..(Limits.maxLabels + 1), outputBytes : 0..(Limits.maxOutput + 1)] : InputOK(input)}
TypeOK ==
    /\ phase \in {"start", "counting", "emitted", "done"} /\ attempt \in {1, 2}
    /\ measuredBytes \in Nat /\ outputBytes \in Nat /\ cells \in Nat
    /\ failed \in BOOLEAN
    /\ Len(previous) = 0 \/ Len(previous) = 4
    /\ (Len(previous) = 4 =>
        previous[1] \in Nat /\ previous[2] \in Nat
        /\ previous[3] \in Seq(IdentityDomain) /\ previous[4] \in Seq(EndpointDomain))
    /\ nodeIds \in Seq(IdentityDomain) /\ Len(nodeIds) <= Limits.maxNodes
    /\ edgeEndpoints \in Seq(EndpointDomain) /\ Len(edgeEndpoints) <= Limits.maxEdges
    /\ InputOK(Input1) /\ InputOK(Input2) /\ LimitsOK
PreflightNoOutput == PreflightRejected /\ phase = "done" =>
    outputBytes = 0 /\ cells = 0 /\ nodeIds = <<>> /\ edgeEndpoints = <<>>
OutputMatchesMeasured == phase = "emitted" => outputBytes = measuredBytes
NumericInputWithinLimits ==
    phase = "emitted" =>
        /\ Len(CurrentInput.nodes) <= Limits.maxNodes
        /\ Len(CurrentInput.edges) <= Limits.maxEdges
        /\ CurrentInput.labels <= Limits.maxLabels
        /\ outputBytes <= Limits.maxOutput
OutputWithinLimit == outputBytes <= Limits.maxOutput
CellCountExact == phase = "emitted" =>
    cells = Len(CurrentInput.nodes) + Len(CurrentInput.edges) + 2
FailureLeavesNoArtifact == failed =>
    outputBytes = 0 /\ cells = 0 /\ nodeIds = <<>> /\ edgeEndpoints = <<>>
RecoveryRetainsPriorOutput == Len(previous) = 4 =>
    previous[1] > 0 /\ previous[2] > 2 /\ Len(previous[3]) > 0
StableFullKeyIdentity == phase = "emitted" => nodeIds = NodeIdentities(CurrentInput)
    /\ Cardinality({nodeIds[i] : i \in 1..Len(nodeIds)}) = Len(nodeIds)
DirectedSourceAndTarget == phase = "emitted" => edgeEndpoints = DirectedEdges(CurrentInput)
    /\ \A i \in 1..Len(edgeEndpoints) : edgeEndpoints[i].source # edgeEndpoints[i].target
RejectedXmlHasNoArtifact == ~XmlSafe(CurrentInput) /\ phase = "done" =>
    outputBytes = 0 /\ cells = 0 /\ nodeIds = <<>> /\ edgeEndpoints = <<>>

ReachedHappy == phase = "emitted" /\ ~failed /\ outputBytes = CurrentInput.outputBytes
    /\ StableFullKeyIdentity /\ DirectedSourceAndTarget
ReachedFailure == attempt = 2 /\ phase = "done" /\ failed /\ ~XmlSafe(CurrentInput)
    /\ outputBytes = 0 /\ cells = 0
ReachedEdge == attempt = 2 /\ phase = "emitted" /\ Len(previous) = 4
    /\ Len(edgeEndpoints) > 0 /\ edgeEndpoints = DirectedEdges(CurrentInput)
    /\ edgeEndpoints[1].source = Identity(SourceKey)
    /\ edgeEndpoints[1].target = Identity(TargetKey) /\ ~failed
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====