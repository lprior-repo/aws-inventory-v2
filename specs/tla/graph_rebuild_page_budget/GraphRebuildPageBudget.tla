--------------------- MODULE GraphRebuildPageBudget ---------------------
EXTENDS Naturals

CONSTANTS TotalPages, Budget
ASSUME Budget \in Nat \ {0} /\ TotalPages \in Nat

VARIABLES phase, nodes, edges, marker
vars == <<phase, nodes, edges, marker>>
Init == /\ phase = "Idle" /\ nodes = 0 /\ edges = 0 /\ marker = TRUE

Start == /\ phase \in {"Idle", "Incomplete"}
         /\ marker = TRUE /\ phase' = "Nodes" /\ nodes' = 0 /\ edges' = 0
         /\ UNCHANGED marker
NodePage == /\ phase = "Nodes" /\ nodes < Budget /\ nodes < TotalPages
            /\ nodes' = nodes + 1 /\ UNCHANGED <<phase, edges, marker>>
NodeTail ==
    /\ phase = "Nodes" /\ (nodes = Budget \/ nodes = TotalPages)
    /\ phase' = IF nodes = TotalPages THEN "Edges" ELSE "FinishIncomplete"
    /\ UNCHANGED <<nodes, edges, marker>>
EdgePage == /\ phase = "Edges" /\ edges < Budget /\ edges < TotalPages
            /\ edges' = edges + 1 /\ UNCHANGED <<phase, nodes, marker>>
EdgeTail ==
    /\ phase = "Edges" /\ (edges = Budget \/ edges = TotalPages)
    /\ phase' = IF edges = TotalPages THEN "FinishComplete" ELSE "FinishIncomplete"
    /\ UNCHANGED <<nodes, edges, marker>>
FinishIncomplete ==
    /\ phase = "FinishIncomplete" /\ phase' = "Incomplete"
    /\ UNCHANGED <<nodes, edges, marker>>
FinishComplete ==
    /\ phase = "FinishComplete" /\ phase' = "Ack" /\ UNCHANGED <<nodes, edges, marker>>
Ack ==
    /\ phase = "Ack" /\ marker = TRUE /\ marker' = FALSE /\ phase' = "Complete"
    /\ UNCHANGED <<nodes, edges>>
Next == Start \/ NodePage \/ NodeTail \/ EdgePage \/ EdgeTail
        \/ FinishIncomplete \/ FinishComplete \/ Ack
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
AckOnlyAfterFullCopy == ~marker => (nodes = TotalPages /\ edges = TotalPages)
NoEdgeBeforeNodePass == edges > 0 => nodes = TotalPages
EventuallyAcknowledged == <>~marker
IncompleteReachability == phase # "Incomplete"
=========================================================================
