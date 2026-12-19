---- MODULE MermaidExport ----
EXTENDS FiniteSets, Sequences, Naturals
CONSTANTS NodeCap, EdgeCap, OutputCap
VARIABLES inputNodes, inputEdges, renderedNodes, renderedEdges, outputBytes,
          phase, unknownFlags, rejected, priorOutput, currentOutput
vars == <<inputNodes, inputEdges, renderedNodes, renderedEdges, outputBytes,
          phase, unknownFlags, rejected, priorOutput, currentOutput>>

Phases == {"ready", "rendered", "rejected"}
Init ==
  /\ inputNodes = 0
  /\ inputEdges = 0
  /\ renderedNodes = 0
  /\ renderedEdges = 0
  /\ outputBytes = 0
  /\ phase = "ready"
  /\ unknownFlags = FALSE
  /\ rejected = FALSE
  /\ priorOutput = 0
  /\ currentOutput = 0

SelectInput(n, e, unknown) ==
  /\ phase = "ready"
  /\ n \in 0..(NodeCap + 1)
  /\ e \in 0..(EdgeCap + 1)
  /\ inputNodes' = n
  /\ inputEdges' = e
  /\ unknownFlags' = unknown
  /\ phase' = "ready"
  /\ UNCHANGED <<renderedNodes, renderedEdges, outputBytes, rejected,
                  priorOutput, currentOutput>>

RenderSuccess ==
  /\ phase = "ready"
  /\ inputNodes <= NodeCap
  /\ inputEdges <= EdgeCap
  /\ inputNodes + inputEdges + 1 <= OutputCap
  /\ renderedNodes' = inputNodes
  /\ renderedEdges' = inputEdges
  /\ outputBytes' = inputNodes + inputEdges + 1
  /\ currentOutput' = inputNodes + inputEdges + 1
  /\ priorOutput' = currentOutput
  /\ rejected' = FALSE
  /\ phase' = "rendered"
  /\ UNCHANGED <<inputNodes, inputEdges, unknownFlags>>

RejectOverBudget ==
  /\ phase = "ready"
  /\ inputNodes <= NodeCap
  /\ inputEdges <= EdgeCap
  /\ (inputNodes > NodeCap \/ inputEdges > EdgeCap \/ inputNodes + inputEdges + 1 > OutputCap)
  /\ rejected' = TRUE
  /\ phase' = "rejected"
  /\ priorOutput' = currentOutput
  /\ currentOutput' = currentOutput
  /\ UNCHANGED <<inputNodes, inputEdges, renderedNodes, renderedEdges,
                  outputBytes, unknownFlags>>

Recover ==
  /\ phase = "rejected"
  /\ inputNodes <= NodeCap
  /\ inputEdges <= EdgeCap
  /\ inputNodes + inputEdges + 1 <= OutputCap
  /\ renderedNodes' = inputNodes
  /\ renderedEdges' = inputEdges
  /\ outputBytes' = inputNodes + inputEdges + 1
  /\ currentOutput' = inputNodes + inputEdges + 1
  /\ phase' = "rendered"
  /\ rejected' = FALSE
  /\ UNCHANGED <<inputNodes, inputEdges, unknownFlags, priorOutput>>

Next == SelectInput(0, 0, FALSE) \/ SelectInput(2, 1, TRUE) \/
        SelectInput(NodeCap + 1, 0, FALSE) \/ SelectInput(1, EdgeCap + 1, FALSE) \/
        SelectInput(NodeCap, EdgeCap, TRUE) \/ RenderSuccess \/ RejectOverBudget \/ Recover
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ inputNodes \in 0..(NodeCap + 1)
  /\ inputEdges \in 0..(EdgeCap + 1)
  /\ renderedNodes \in 0..NodeCap
  /\ renderedEdges \in 0..EdgeCap
  /\ outputBytes \in 0..OutputCap
  /\ phase \in Phases
  /\ unknownFlags \in BOOLEAN
  /\ rejected \in BOOLEAN
  /\ priorOutput \in 0..OutputCap
  /\ currentOutput \in 0..OutputCap

TopologyPreserved == phase = "rendered" => renderedNodes = inputNodes /\ renderedEdges = inputEdges
UnknownDoesNotChangeTopology == unknownFlags => phase = "rendered" => renderedNodes = inputNodes /\ renderedEdges = inputEdges
NoPartialPublication == phase = "rejected" => currentOutput = priorOutput
OutputBounded == outputBytes <= OutputCap
RecoveredOutputExact == phase = "rendered" => currentOutput = renderedNodes + renderedEdges + 1

ReachedHappy == phase = "rendered" /\ inputNodes = 2 /\ inputEdges = 1
ReachedFailure == phase = "rejected" /\ rejected
ReachedEdge == phase = "rendered" /\ inputNodes = NodeCap /\ inputEdges = 0
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
