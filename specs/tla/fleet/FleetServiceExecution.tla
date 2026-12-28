---- MODULE FleetServiceExecution ----
CONSTANT Fault
ASSUME Fault \in {"none", "flush", "monitor"}

Results == {"complete", "partial", "failed"}
Outcomes == Results \cup {"cancelled"}
Settled == {"published", "recovery"}

VARIABLES phase, result, flush, monitor, abort, cancel, requested, proposal, stored

signals == <<abort, cancel, requested>>
writer == <<result, flush, proposal, stored>>
vars == <<phase, writer, monitor, signals>>

Init ==
    /\ phase = "work" /\ result = "none" /\ flush = "pending"
    /\ monitor = "active" /\ abort = FALSE /\ cancel = FALSE /\ requested = FALSE
    /\ proposal = "none" /\ stored = "none"

WorkReturn ==
    /\ phase = "work" /\ result' \in Results /\ phase' = "flush"
    /\ UNCHANGED <<flush, monitor, signals, proposal, stored>>

FlushWriter ==
    /\ phase = "flush" /\ flush' \in {"ok", "failed"} /\ phase' = "signal"
    /\ UNCHANGED <<result, monitor, signals, proposal, stored>>

SignalDone ==
    /\ phase = "signal" /\ phase' = "join"
    /\ UNCHANGED <<writer, monitor, signals>>

RequestCancel ==
    /\ phase \notin Settled /\ ~requested /\ requested' = TRUE
    /\ UNCHANGED <<phase, writer, monitor, abort, cancel>>

RequestAbort ==
    /\ phase \notin Settled /\ ~abort /\ abort' = TRUE
    /\ UNCHANGED <<phase, writer, monitor, cancel, requested>>

StartPoll ==
    /\ monitor = "active" /\ phase # "join" /\ ~abort
    /\ monitor' = "reading"
    /\ UNCHANGED <<phase, writer, signals>>

PollReply ==
    /\ monitor = "reading"
    /\ \/ /\ monitor' = "failed" /\ abort' = TRUE /\ cancel' = TRUE
       \/ /\ monitor' = IF requested THEN "returned" ELSE "active"
          /\ cancel' = requested /\ UNCHANGED abort
    /\ UNCHANGED <<phase, writer, requested>>

StopMonitor ==
    /\ monitor = "active" /\ (phase = "join" \/ abort)
    /\ monitor' = "returned" /\ cancel' = (phase # "join")
    /\ UNCHANGED <<phase, writer, abort, requested>>

JoinMonitor ==
    /\ phase = "join" /\ monitor \in {"returned", "failed"}
    /\ monitor' = IF monitor = "returned" THEN "joined" ELSE "joinFailed"
    /\ phase' = "decide"
    /\ UNCHANGED <<writer, signals>>

Propose ==
    /\ phase = "decide" /\ (flush = "ok" \/ Fault = "flush")
    /\ monitor = "joined" \/ Fault = "monitor"
    /\ proposal' = IF cancel /\ result # "failed" THEN "cancelled" ELSE result
    /\ phase' = "finish"
    /\ UNCHANGED <<result, flush, monitor, signals, stored>>

Abandon ==
    /\ phase = "decide" /\ (flush = "failed" \/ monitor = "joinFailed")
    /\ phase' = "recovery" /\ abort' = TRUE
    /\ UNCHANGED <<writer, monitor, cancel, requested>>

Finish ==
    /\ phase = "finish"
    /\ \/ /\ phase' = "published" /\ stored' = IF requested THEN "cancelled" ELSE proposal
       \/ /\ phase' = "recovery" /\ UNCHANGED stored
    /\ UNCHANGED <<result, flush, monitor, signals, proposal>>

Execute == WorkReturn \/ FlushWriter \/ SignalDone \/ JoinMonitor \/ Propose \/ Abandon \/ Finish
Next ==
    \/ Execute \/ RequestCancel \/ RequestAbort \/ StartPoll \/ PollReply \/ StopMonitor
    \/ (phase \in Settled /\ UNCHANGED vars)

FairSpec ==
    /\ Init /\ [][Next]_vars
    /\ WF_vars(Execute) /\ WF_vars(PollReply) /\ WF_vars(StopMonitor)

TypeOK ==
    /\ phase \in {"work", "flush", "signal", "join", "decide", "finish"} \cup Settled
    /\ result \in Results \cup {"none"} /\ flush \in {"pending", "ok", "failed"}
    /\ monitor \in {"active", "reading", "returned", "failed", "joined", "joinFailed"}
    /\ abort \in BOOLEAN /\ cancel \in BOOLEAN /\ requested \in BOOLEAN
    /\ proposal \in Outcomes \cup {"none"} /\ stored \in Outcomes \cup {"none"}

HonestOutcome ==
    IF phase # "published" THEN stored = "none"
    ELSE IF requested THEN stored = "cancelled"
    ELSE IF result = "failed" THEN stored = "failed"
    ELSE IF cancel THEN stored = "cancelled"
    ELSE stored = result /\ stored \in {"complete", "partial"}

Safety ==
    /\ TypeOK /\ HonestOutcome
    /\ (phase \in Settled => monitor \in {"joined", "joinFailed"})
    /\ (phase \in {"finish", "published"} => monitor = "joined" /\ flush = "ok")

EventuallySettles == <>(phase \in Settled)
====
