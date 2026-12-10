---- MODULE Protocol ----
\* UI thread <-> data worker request/response protocol in crates/cmdb-ui.
\*
\* Rust: worker.rs (refresh/load_more/expand reserve a command slot, then bump
\* Revisions), worker/protocol.rs (Revisions::accepts, accepts_command,
\* current_events), worker/runner.rs (intake loop, process, emit), app/actions.rs
\* + data (drain -> apply, begin_more gate).
\*
\* One TLA action per real step:
\*   UIRefresh / UIExpand / UIMore  : DataWorker::refresh / expand / load_more
\*                                    (reserve slot + bump, or read page rev)
\*   WTake                          : runner intake (accepts_command check, drop)
\*   WProcess                       : runner process (async read, captures revision)
\*   WEmit                          : WorkerContext::emit into sync_channel
\*   UIApply                        : DataWorker::drain (current_events filter)
\*                                    + app apply
\* Outputs carry the revision captured when the worker started the work, so
\* a superseded result can reach the UI; the UI-side accept filter is the only
\* thing that keeps it out.

EXTENDS Naturals, Sequences, TLC

CONSTANTS
    MaxReq,         \* total UI requests (refresh + expand + load-more)
    CapCmd,         \* command channel capacity
    CapEvt,         \* event channel capacity
    BUG_NO_ACCEPT_DRAIN \* TRUE: UI applies outputs without the revision filter

ASSUME MaxReq \in Nat /\ CapCmd \in Nat \ {0} /\ CapEvt \in Nat \ {0}
ASSUME BUG_NO_ACCEPT_DRAIN \in BOOLEAN

Idle == [k |-> "None", rev |-> 0]

VARIABLES
    serial, page, graph,   \* Revisions (worker.rs / protocol.rs)
    cmd,                   \* command channel: sequence of [k, rev]
    busy,                  \* command taken by runner but not yet processed (or Idle)
    pend,                  \* outputs produced by processing, not yet emitted
    evt,                   \* event channel: sequence of [k, rev]
    uiLoad,                \* table loading flag (Snapshot pending)
    uiGLoad,               \* graph loading flag (Graph pending)
    uiMore,                \* load-more in flight (begin_more gate)
    uiHasMore,             \* last snapshot/page reported more rows
    uiSnap, uiGraph,       \* last applied revisions (0 = none)
    staleSnap, staleGraph, \* history: an output at a non-current revision was applied
    reqs                   \* requests issued so far

vars == <<serial, page, graph, cmd, busy, pend, evt, uiLoad, uiGLoad,
          uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph, reqs>>

\* Command kinds: "Ref", "Exp", "More". Output kinds: "Snap", "Graph", "More".
Accepts(o) == IF o.k = "Graph" THEN o.rev = graph ELSE o.rev = page

AcceptsCommand(c) ==
    IF c.k = "Exp" THEN c.rev = graph ELSE c.rev = page

\* UI accept filter (DataWorker::drain current_events); the bug witness disables it.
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

\* DataWorker::refresh: permit reserved first (Len check), then revision bump.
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

\* DataWorker::expand: bumps the graph revision only.
UIExpand ==
    /\ reqs < MaxReq
    /\ Len(cmd) < CapCmd
    /\ serial' = serial + 1
    /\ graph' = serial + 1
    /\ cmd' = Append(cmd, [k |-> "Exp", rev |-> serial + 1])
    /\ uiGLoad' = TRUE
    /\ reqs' = reqs + 1
    /\ UNCHANGED <<page, busy, pend, evt, uiLoad, uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph>>

\* DataWorker::load_more: reads the page revision at call time, no bump; gated by begin_more.
UIMore ==
    /\ reqs < MaxReq
    /\ Len(cmd) < CapCmd
    /\ ~uiMore
    /\ uiHasMore
    /\ cmd' = Append(cmd, [k |-> "More", rev |-> page])
    /\ uiMore' = TRUE
    /\ reqs' = reqs + 1
    /\ UNCHANGED <<serial, page, graph, busy, pend, evt, uiLoad, uiGLoad, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph>>

\* Runner intake: a command whose revision is no longer current is dropped.
WTake ==
    /\ busy = Idle
    /\ pend = <<>>
    /\ cmd /= <<>>
    /\ cmd' = Tail(cmd)
    /\ busy' = IF AcceptsCommand(Head(cmd)) THEN Head(cmd) ELSE Idle
    /\ UNCHANGED <<serial, page, graph, pend, evt, uiLoad, uiGLoad, uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph, reqs>>

\* Runner process: the revision is captured here; the outputs may go stale later.
WProcess ==
    /\ busy /= Idle
    /\ pend = <<>>
    /\ pend' = Outputs(busy)
    /\ busy' = Idle
    /\ UNCHANGED <<serial, page, graph, cmd, evt, uiLoad, uiGLoad, uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph, reqs>>

\* WorkerContext::emit: sync_channel send (blocks while the event channel is full).
WEmit ==
    /\ pend /= <<>>
    /\ Len(evt) < CapEvt
    /\ evt' = Append(evt, Head(pend))
    /\ pend' = Tail(pend)
    /\ UNCHANGED <<serial, page, graph, cmd, busy, uiLoad, uiGLoad, uiMore, uiHasMore, uiSnap, uiGraph, staleSnap, staleGraph, reqs>>

\* DataWorker::drain (current_events accept filter) + app apply of one output.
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

\* Terminal stutter once the request budget is spent and the pipeline is idle.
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

\* No output at a superseded revision is ever applied by the UI.
NoStaleApply == ~staleSnap /\ ~staleGraph

\* A pending table load is always eventually answered by a current snapshot.
LoadSettles == [](uiLoad => <>(~uiLoad))
GraphSettles == [](uiGLoad => <>(~uiGLoad))

====
