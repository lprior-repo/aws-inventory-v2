---- MODULE Lifecycle ----

EXTENDS Naturals, Sequences

CONSTANTS
    MaxReq,
    CapCmd,
    CapEvt,
    BUG_NO_DISCONNECT

ASSUME MaxReq \in Nat /\ CapCmd \in Nat \ {0} /\ CapEvt \in Nat \ {0}
ASSUME BUG_NO_DISCONNECT \in BOOLEAN

VARIABLES
    wst,
    cq,
    evt,
    uiLoad,
    uiErr,
    synth,
    stopReq,
    gone,
    reqs

vars == <<wst, cq, evt, uiLoad, uiErr, synth, stopReq, gone, reqs>>

Disconnected == evt = <<>> /\ wst /= "Run"

Init ==
    /\ wst = "Run"
    /\ cq = 0 /\ evt = <<>>
    /\ uiLoad = FALSE /\ uiErr = FALSE /\ synth = FALSE
    /\ stopReq = FALSE /\ gone = FALSE
    /\ reqs = 0

UIRequest ==
    /\ ~gone /\ wst = "Run" /\ reqs < MaxReq /\ cq < CapCmd
    /\ cq' = cq + 1
    /\ uiLoad' = TRUE
    /\ reqs' = reqs + 1
    /\ UNCHANGED <<wst, evt, uiErr, synth, stopReq, gone>>

UIRestart ==
    /\ ~gone /\ wst /= "Run" /\ reqs < MaxReq
    /\ (uiLoad \/ uiErr \/ synth)
    /\ wst' = "Run"
    /\ cq' = 1
    /\ evt' = <<>>
    /\ uiLoad' = TRUE /\ uiErr' = FALSE /\ synth' = FALSE
    /\ reqs' = reqs + 1
    /\ UNCHANGED <<stopReq, gone>>

WServeOk ==
    /\ wst = "Run" /\ cq > 0 /\ Len(evt) < CapEvt
    /\ cq' = cq - 1
    /\ evt' = Append(evt, "Ok")
    /\ UNCHANGED <<wst, uiLoad, uiErr, synth, stopReq, gone, reqs>>

WServeErr ==
    /\ wst = "Run" /\ cq > 0 /\ Len(evt) < CapEvt
    /\ cq' = cq - 1
    /\ evt' = Append(evt, "Err")
    /\ UNCHANGED <<wst, uiLoad, uiErr, synth, stopReq, gone, reqs>>

WPanic ==
    /\ wst = "Run"
    /\ wst' = "Panicked"
    /\ cq' = 0
    /\ UNCHANGED <<evt, uiLoad, uiErr, synth, stopReq, gone, reqs>>

WStop ==
    /\ wst = "Run" /\ stopReq
    /\ wst' = "Stopped"
    /\ cq' = 0
    /\ UNCHANGED <<evt, uiLoad, uiErr, synth, stopReq, gone, reqs>>

UIDrop ==
    /\ ~gone
    /\ stopReq' = TRUE
    /\ gone' = TRUE
    /\ UNCHANGED <<wst, cq, evt, uiLoad, uiErr, synth, reqs>>

UIApply ==
    /\ ~gone /\ evt /= <<>>
    /\ evt' = Tail(evt)
    /\ uiLoad' = FALSE
    /\ uiErr' = (Head(evt) = "Err")
    /\ UNCHANGED <<wst, cq, synth, stopReq, gone, reqs>>

UIDisconnect ==
    /\ ~gone /\ ~BUG_NO_DISCONNECT
    /\ Disconnected /\ ~synth
    /\ synth' = TRUE
    /\ uiLoad' = FALSE
    /\ uiErr' = TRUE
    /\ UNCHANGED <<wst, cq, evt, stopReq, gone, reqs>>

Halt == gone /\ wst /= "Run" /\ UNCHANGED vars

Next ==
    \/ UIRequest \/ UIRestart \/ UIApply \/ UIDisconnect \/ UIDrop
    \/ WServeOk \/ WServeErr \/ WPanic \/ WStop \/ Halt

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

NoFalseDisconnect == wst = "Run" => ~Disconnected

SynthOnlyWhenGone == synth => wst /= "Run"

NoStuckLoading == [](wst /= "Run" /\ ~gone => <>(~uiLoad \/ gone))

LoadSettles == [](uiLoad /\ wst = "Run" /\ ~gone => <>(~uiLoad \/ gone))

ShutdownTerminates == [](stopReq => <>(wst /= "Run"))

====
