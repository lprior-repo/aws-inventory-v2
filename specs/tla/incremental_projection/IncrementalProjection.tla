---- MODULE IncrementalProjection ----
EXTENDS Naturals

CONSTANT EarlyAck
VARIABLES phase, starts, graphNode, graphTags, graphEdges, finished, acked, retriedPartial

vars == <<phase, starts, graphNode, graphTags, graphEdges, finished, acked, retriedPartial>>
NewTags == {"tag1", "tag2"}
NewEdges == {"edge1", "edge2"}
AllPhases == {"Idle", "Node", "ClearTags", "Tag1", "Tag2", "ClearEdges",
              "Edge1", "Edge2", "Finish", "Ack", "Done", "Failed"}
Init ==
    /\ phase = "Idle"
    /\ starts = 0
    /\ graphNode = "old"
    /\ graphTags = {"previousTag"}
    /\ graphEdges = {"previousEdge"}
    /\ finished = FALSE
    /\ acked = FALSE
    /\ retriedPartial = FALSE

Start ==
    /\ phase \in {"Idle", "Failed"}
    /\ starts < 2
    /\ ~acked
    /\ phase' = "Node"
    /\ starts' = starts + 1
    /\ finished' = FALSE
    /\ retriedPartial' = (phase = "Failed" /\ graphNode = "new"
                          /\ graphTags = {"tag1"} /\ graphEdges = {"previousEdge"})
    /\ UNCHANGED <<graphNode, graphTags, graphEdges, acked>>

Node ==
    /\ phase = "Node"
    /\ graphNode' = "new"
    /\ phase' = "ClearTags"
    /\ UNCHANGED <<starts, graphTags, graphEdges, finished, acked, retriedPartial>>

ClearTags ==
    /\ phase = "ClearTags"
    /\ graphTags' = {}
    /\ phase' = "Tag1"
    /\ UNCHANGED <<starts, graphNode, graphEdges, finished, acked, retriedPartial>>

AddTag(from, item, to) ==
    /\ phase = from
    /\ graphTags' = graphTags \cup {item}
    /\ phase' = to
    /\ UNCHANGED <<starts, graphNode, graphEdges, finished, acked, retriedPartial>>

ClearEdges ==
    /\ phase = "ClearEdges"
    /\ graphEdges' = {}
    /\ phase' = "Edge1"
    /\ UNCHANGED <<starts, graphNode, graphTags, finished, acked, retriedPartial>>

AddEdge(from, item, to) ==
    /\ phase = from
    /\ graphEdges' = graphEdges \cup {item}
    /\ phase' = to
    /\ UNCHANGED <<starts, graphNode, graphTags, finished, acked, retriedPartial>>

Finish ==
    /\ phase = "Finish"
    /\ finished' = TRUE
    /\ phase' = "Ack"
    /\ UNCHANGED <<starts, graphNode, graphTags, graphEdges, acked, retriedPartial>>

Ack ==
    /\ phase = "Ack" \/ (EarlyAck /\ phase = "Finish")
    /\ acked' = TRUE
    /\ phase' = "Done"
    /\ UNCHANGED <<starts, graphNode, graphTags, graphEdges, finished, retriedPartial>>

Fail ==
    /\ phase \notin {"Idle", "Failed", "Done"}
    /\ phase' = "Failed"
    /\ UNCHANGED <<starts, graphNode, graphTags, graphEdges, finished, acked, retriedPartial>>

Stop ==
    /\ phase = "Done" \/ (phase = "Failed" /\ starts = 2)
    /\ UNCHANGED vars

Next == Start \/ Node \/ ClearTags
        \/ AddTag("Tag1", "tag1", "Tag2") \/ AddTag("Tag2", "tag2", "ClearEdges")
        \/ ClearEdges \/ AddEdge("Edge1", "edge1", "Edge2")
        \/ AddEdge("Edge2", "edge2", "Finish") \/ Finish \/ Ack \/ Fail \/ Stop

TypeOK ==
    /\ phase \in AllPhases
    /\ starts \in 0..2
    /\ graphNode \in {"old", "new"}
    /\ graphTags \subseteq NewTags \cup {"previousTag"}
    /\ graphEdges \subseteq NewEdges \cup {"previousEdge"}
    /\ finished \in BOOLEAN
    /\ acked \in BOOLEAN
    /\ retriedPartial \in BOOLEAN

AckNeedsComplete ==
    acked => (finished /\ graphNode = "new" /\ graphTags = NewTags /\ graphEdges = NewEdges)
NoPartialFailure ==
    ~(phase = "Failed" /\ graphNode = "new" /\ graphTags = {"tag1"}
       /\ graphEdges = {"previousEdge"} /\ ~acked)
NoRetrySuccess == ~(retriedPartial /\ starts = 2 /\ phase = "Done" /\ acked)
NoFailedAfterGraphComplete ==
    ~(phase = "Failed" /\ ~finished /\ ~acked /\ graphNode = "new"
       /\ graphTags = NewTags /\ graphEdges = NewEdges)
====
