---- MODULE Lifecycle ----
\* DataWorker thread lifecycle as seen by the UI thread: worker panic, user
\* restart, shutdown (DataWorker::drop) and the UI drain of the event channel.
\*
\* Rust (aws-inventory-v2 @ rev 5):
\*   worker.rs            DataWorker::drain / is_closed / drop
\*   worker/runner.rs     run_commands: Ok or error Snapshot per command
\*   worker/graph_tasks.rs database_error / graph_failure (error Snapshot + Graph)
\*   app/actions.rs:52    completion poll drains every frame
\*   app/requests.rs:32   request_filter restarts when retry_worker || is_closed
\*
\* Channel model: evt is the bounded event buffer; the sender lives in the worker
\* thread. The UI observes Disconnected when evt is empty and the worker is no
\* longer running (sender dropped by panic or by a clean return). A panic emits no
\* terminal event itself.
\*
\* BUG_NO_DISCONNECT = FALSE models the current code: drain() synthesizes one
\* disconnect error when the channel is empty and disconnected (Rust guards it
\* with terminal_error_delivered so a worker's own terminal error wins).
\* BUG_NO_DISCONNECT = TRUE models the bug: drain() never reports a
\* disconnected channel, so a dead worker leaves the table loading.

EXTENDS Naturals, Sequences

CONSTANTS
    MaxReq,              \* bound on UI-issued requests (loads + restarts)
    CapCmd,              \* command queue capacity
    CapEvt,              \* event buffer capacity
    BUG_NO_DISCONNECT    \* TRUE: drain never synthesizes a disconnect error

ASSUME MaxReq \in Nat /\ CapCmd \in Nat \ {0} /\ CapEvt \in Nat \ {0}
ASSUME BUG_NO_DISCONNECT \in BOOLEAN

VARIABLES
    wst,      \* "Run" | "Stopped" (runner returned) | "Panicked"
    cq,       \* commands queued and not yet taken by the runner
    evt,      \* event buffer: sequence of "Ok" | "Err"
    uiLoad,   \* table shows loading
    uiErr,    \* table shows a terminal error
    synth,    \* UI already synthesized a disconnect error for this worker
    stopReq,  \* DataWorker::drop requested shutdown
    gone,     \* DataWorker dropped: the UI no longer drains
    reqs      \* UI-issued requests so far

vars == <<wst, cq, evt, uiLoad, uiErr, synth, stopReq, gone, reqs>>

Disconnected == evt = <<>> /\ wst /= "Run"

Init ==
    /\ wst = "Run"
    /\ cq = 0 /\ evt = <<>>
    /\ uiLoad = FALSE /\ uiErr = FALSE /\ synth = FALSE
    /\ stopReq = FALSE /\ gone = FALSE
    /\ reqs = 0

\* request_filter / refresh on a live worker: command queued, table loading.
UIRequest ==
    /\ ~gone /\ wst = "Run" /\ reqs < MaxReq /\ cq < CapCmd
    /\ cq' = cq + 1
    /\ uiLoad' = TRUE
    /\ reqs' = reqs + 1
    /\ UNCHANGED <<wst, evt, uiErr, synth, stopReq, gone>>

\* request_filter on a dead worker (is_closed / retry): a new worker is started
\* with its first refresh queued; old event buffer is dropped with the old worker.
UIRestart ==
    /\ ~gone /\ wst /= "Run" /\ reqs < MaxReq
    /\ (uiLoad \/ uiErr \/ synth)
    /\ wst' = "Run"
    /\ cq' = 1
    /\ evt' = <<>>
    /\ uiLoad' = TRUE /\ uiErr' = FALSE /\ synth' = FALSE
    /\ reqs' = reqs + 1
    /\ UNCHANGED <<stopReq, gone>>

\* Runner takes one command and emits its terminal Snapshot (success).
WServeOk ==
    /\ wst = "Run" /\ cq > 0 /\ Len(evt) < CapEvt
    /\ cq' = cq - 1
    /\ evt' = Append(evt, "Ok")
    /\ UNCHANGED <<wst, uiLoad, uiErr, synth, stopReq, gone, reqs>>

\* Runner takes one command and emits its terminal error Snapshot.
WServeErr ==
    /\ wst = "Run" /\ cq > 0 /\ Len(evt) < CapEvt
    /\ cq' = cq - 1
    /\ evt' = Append(evt, "Err")
    /\ UNCHANGED <<wst, uiLoad, uiErr, synth, stopReq, gone, reqs>>

\* Panic anywhere in the worker thread: no event is sent, queued commands are
\* dropped with the receiver, the sender disappears.
WPanic ==
    /\ wst = "Run"
    /\ wst' = "Panicked"
    /\ cq' = 0
    /\ UNCHANGED <<evt, uiLoad, uiErr, synth, stopReq, gone, reqs>>

\* Runner observes shutdown at its next await point and returns.
WStop ==
    /\ wst = "Run" /\ stopReq
    /\ wst' = "Stopped"
    /\ cq' = 0
    /\ UNCHANGED <<evt, uiLoad, uiErr, synth, stopReq, gone, reqs>>

\* DataWorker::drop: signal shutdown; the UI never drains again.
UIDrop ==
    /\ ~gone
    /\ stopReq' = TRUE
    /\ gone' = TRUE
    /\ UNCHANGED <<wst, cq, evt, uiLoad, uiErr, synth, reqs>>

\* DataWorker::drain applies one buffered event. Every Snapshot clears loading.
UIApply ==
    /\ ~gone /\ evt /= <<>>
    /\ evt' = Tail(evt)
    /\ uiLoad' = FALSE
    /\ uiErr' = (Head(evt) = "Err")
    /\ UNCHANGED <<wst, cq, synth, stopReq, gone, reqs>>

\* Fix: drain observes Disconnected and synthesizes one error Snapshot.
UIDisconnect ==
    /\ ~gone /\ ~BUG_NO_DISCONNECT
    /\ Disconnected /\ ~synth
    /\ synth' = TRUE
    /\ uiLoad' = FALSE
    /\ uiErr' = TRUE
    /\ UNCHANGED <<wst, cq, evt, stopReq, gone, reqs>>

\* Terminal stutter: the UI detached and the runner has returned.
Halt == gone /\ wst /= "Run" /\ UNCHANGED vars

Next ==
    \/ UIRequest \/ UIRestart \/ UIApply \/ UIDisconnect \/ UIDrop
    \/ WServeOk \/ WServeErr \/ WPanic \/ WStop \/ Halt

\* Fairness: the worker keeps serving and stopping; the UI keeps draining while
\* it is attached. UIRestart is deliberately NOT fair: the UI only restarts on user
\* action, so a dead worker with a loading table must not rely on it.
Spec == Init /\ [][Next]_vars
    /\ WF_vars(WServeOk \/ WServeErr)
    /\ WF_vars(UIApply)
    /\ WF_vars(UIDisconnect)
    /\ WF_vars(WStop)

TypeOK ==
    /\ wst \in {"Run", "Stopped", "Panicked"}
    /\ cq \in 0..CapCmd
    /\ evt \in Seq({"Ok", "Err"})
    /\ Len(evt) <= CapEvt
    /\ uiLoad \in BOOLEAN /\ uiErr \in BOOLEAN /\ synth \in BOOLEAN
    /\ stopReq \in BOOLEAN /\ gone \in BOOLEAN
    /\ reqs \in 0..MaxReq

\* A running worker keeps its sender, so the UI never sees Disconnected.
NoFalseDisconnect == wst = "Run" => ~Disconnected

\* A synthesized disconnect error exists only for a worker that is really gone.
SynthOnlyWhenGone == synth => wst /= "Run"

\* A dead worker never leaves the table loading while the UI is still attached.
\* (Detaching via UIDrop is an environment action, so it releases the obligation.)
NoStuckLoading == [](wst /= "Run" /\ ~gone => <>(~uiLoad \/ gone))

\* Every request on a live, attached worker reaches a terminal table state.
LoadSettles == [](uiLoad /\ wst = "Run" /\ ~gone => <>(~uiLoad \/ gone))

\* Once shutdown is requested, the runner terminates.
ShutdownTerminates == [](stopReq => <>(wst /= "Run"))

====
