---- MODULE Protocol ----

EXTENDS Naturals, Sequences, TLC

CONSTANTS
    MaxReq,
    CapCmd,
    CapEvt,
    BUG_NO_ACCEPT_DRAIN

ASSUME MaxReq \in Nat /\ CapCmd \in Nat \ {0} /\ CapEvt \in Nat \ {0}
ASSUME BUG_NO_ACCEPT_DRAIN \in BOOLEAN

Idle == [k |-> "None", rev |-> 0]

VARIABLES
    serial, page, graph,
    cmd,
    busy,
    pend,
    evt,
    uiLoad,
    uiGLoad,
    uiMore,
    uiHasMore,
    uiSnap, uiGraph,
    staleSnap, staleGraph,
    reqs

vars == <<serial, page, graph, cmd, busy, pend, evt, uiLoad, uiGLoad,
          uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph, reqs>>

Accepts(o) == IF o.k = "Graph" THEN o.rev = graph ELSE o.rev = page

AcceptsCommand(c) ==
    IF c.k = "Exp" THEN c.rev = graph ELSE c.rev = page

Ok(o) == BUG_NO_ACCEPT_DRAIN \/ Accepts(o)
Stale(o) == o.rev /= (IF o.k = "Graph" THEN graph ELSE page)

Outputs(c) ==
    CASE c.k = "Ref"  -> << [k |-> "Snap",  rev |-> c.rev],
                           [k |-> "Graph", rev |-> c.rev] >>
      [] c.k = "Exp"  -> << [k |-> "Graph", rev |-> c.rev] >>
      [] c.k = "More" -> << [k |-> "More",  rev |-> c.rev] >>

Init ==
    /\ serial = 0 /\ page = 0 /\ graph = 0
    /\ cmd = <<>> /\ busy = Idle /\ pend = <<>> /\ evt = <<>>
    /\ uiLoad = FALSE /\ uiGLoad = FALSE /\ uiMore = FALSE /\ uiHasMore = FALSE
    /\ uiSnap = 0 /\ uiGraph = 0
    /\ staleSnap = FALSE /\ staleGraph = FALSE
    /\ reqs = 0

UIRefresh ==
    /\ reqs < MaxReq
    /\ Len(cmd) < CapCmd
    /\ serial' = serial + 1
    /\ page' = serial + 1
    /\ graph' = serial + 1
    /\ cmd' = Append(cmd, [k |-> "Ref", rev |-> serial + 1])
    /\ uiLoad' = TRUE
    /\ uiGLoad' = TRUE
    /\ reqs' = reqs + 1
    /\ UNCHANGED <<busy, pend, evt, uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph>>

UIExpand ==
    /\ reqs < MaxReq
    /\ Len(cmd) < CapCmd
    /\ serial' = serial + 1
    /\ graph' = serial + 1
    /\ cmd' = Append(cmd, [k |-> "Exp", rev |-> serial + 1])
    /\ uiGLoad' = TRUE
    /\ reqs' = reqs + 1
    /\ UNCHANGED <<page, busy, pend, evt, uiLoad, uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph>>

UIMore ==
    /\ reqs < MaxReq
    /\ Len(cmd) < CapCmd
    /\ ~uiMore
    /\ uiHasMore
    /\ cmd' = Append(cmd, [k |-> "More", rev |-> page])
    /\ uiMore' = TRUE
    /\ reqs' = reqs + 1
    /\ UNCHANGED <<serial, page, graph, busy, pend, evt, uiLoad, uiGLoad, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph>>

WTake ==
    /\ busy = Idle
    /\ pend = <<>>
    /\ cmd /= <<>>
    /\ cmd' = Tail(cmd)
    /\ busy' = IF AcceptsCommand(Head(cmd)) THEN Head(cmd) ELSE Idle
    /\ UNCHANGED <<serial, page, graph, pend, evt, uiLoad, uiGLoad, uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph, reqs>>

WProcess ==
    /\ busy /= Idle
    /\ pend = <<>>
    /\ pend' = Outputs(busy)
    /\ busy' = Idle
    /\ UNCHANGED <<serial, page, graph, cmd, evt, uiLoad, uiGLoad, uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph, reqs>>

WEmit ==
    /\ pend /= <<>>
    /\ Len(evt) < CapEvt
    /\ evt' = Append(evt, Head(pend))
    /\ pend' = Tail(pend)
    /\ UNCHANGED <<serial, page, graph, cmd, busy, uiLoad, uiGLoad, uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph, reqs>>

UIApply ==
    /\ evt /= <<>>
    /\ evt' = Tail(evt)
    /\ staleSnap' = (staleSnap \/ (Ok(Head(evt)) /\ Head(evt).k /= "Graph" /\ Stale(Head(evt))))
    /\ staleGraph' = (staleGraph \/ (Ok(Head(evt)) /\ Head(evt).k = "Graph" /\ Stale(Head(evt))))
    /\ uiLoad' = IF Ok(Head(evt)) /\ Head(evt).k = "Snap" THEN FALSE ELSE uiLoad
    /\ uiGLoad' = IF Ok(Head(evt)) /\ Head(evt).k = "Graph" THEN FALSE ELSE uiGLoad
    /\ uiMore' = IF Ok(Head(evt)) /\ Head(evt).k \in {"Snap", "More"} THEN FALSE ELSE uiMore
    /\ uiHasMore' = IF Ok(Head(evt)) /\ Head(evt).k = "Snap" THEN TRUE
                    ELSE IF Ok(Head(evt)) /\ Head(evt).k = "More" THEN FALSE
                    ELSE uiHasMore
    /\ uiSnap' = IF Ok(Head(evt)) /\ Head(evt).k = "Snap" THEN Head(evt).rev ELSE uiSnap
    /\ uiGraph' = IF Ok(Head(evt)) /\ Head(evt).k = "Graph" THEN Head(evt).rev ELSE uiGraph
    /\ UNCHANGED <<serial, page, graph, cmd, busy, pend, reqs>>

Halt ==
    /\ reqs = MaxReq /\ cmd = <<>> /\ busy = Idle /\ pend = <<>> /\ evt = <<>>
    /\ UNCHANGED vars

Next ==
    \/ UIRefresh \/ UIExpand \/ UIMore
    \/ WTake \/ WProcess \/ WEmit \/ UIApply
    \/ Halt

Spec == Init /\ [][Next]_vars
    /\ WF_vars(WTake) /\ WF_vars(WProcess) /\ WF_vars(WEmit) /\ WF_vars(UIApply)

TypeOK ==
    /\ serial \in 0..MaxReq
    /\ page \in 0..serial /\ graph \in 0..serial
    /\ Len(cmd) <= CapCmd /\ Len(evt) <= CapEvt
    /\ busy \in [k : {"None", "Ref", "Exp", "More"}, rev : 0..MaxReq]
    /\ uiLoad \in BOOLEAN /\ uiGLoad \in BOOLEAN /\ uiMore \in BOOLEAN /\ uiHasMore \in BOOLEAN
    /\ uiSnap \in 0..MaxReq /\ uiGraph \in 0..MaxReq
    /\ staleSnap \in BOOLEAN /\ staleGraph \in BOOLEAN
    /\ reqs \in 0..MaxReq

NoStaleApply == ~staleSnap /\ ~staleGraph

LoadSettles == [](uiLoad => <>(~uiLoad))
GraphSettles == [](uiGLoad => <>(~uiGLoad))

====
