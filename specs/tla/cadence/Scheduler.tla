---- MODULE Scheduler ----
EXTENDS Integers, FiniteSets, TLC

CONSTANTS
    P,
    Interval,
    MaxNow,
    BUG_NO_STOP_CHECK,
    BUG_UNINTERRUPTIBLE_SLEEP

Profiles == 1..P
Outcomes == {"Completed", "Failed", "NotOwner", "Interrupted"}

VARIABLES
    now,
    stopReq,
    phase,
    due,
    nextDue,
    todo,
    deferred,
    progressed,
    current,
    last,
    passes,
    pc,
    wakeAt,
    outcome,
    begun,
    recorded,
    observed,
    runAfterStop

schedVars == <<phase, due, nextDue, todo, deferred, progressed, current, last, passes>>
loopVars == <<pc, wakeAt, outcome, begun, recorded, observed, runAfterStop>>
vars == <<now, stopReq, schedVars, loopVars>>

Before(p, q) == last[p] < last[q] \/ (last[p] = last[q] /\ p < q)
Stalest(S) == CHOOSE p \in S : \A q \in S \ {p} : Before(p, q)

Init ==
    /\ now = 0
    /\ stopReq = FALSE
    /\ phase = "Idle"
    /\ due = 0
    /\ nextDue = 0
    /\ todo = {}
    /\ deferred = {}
    /\ progressed = FALSE
    /\ current = 0
    /\ last = [p \in Profiles |-> -1]
    /\ passes = 0
    /\ pc = "top"
    /\ wakeAt = 0
    /\ outcome = "none"
    /\ begun = 0
    /\ recorded = 0
    /\ observed = FALSE
    /\ runAfterStop = FALSE

Signal ==
    /\ ~stopReq
    /\ stopReq' = TRUE
    /\ UNCHANGED <<now, schedVars, loopVars>>

Tick ==
    /\ now < MaxNow
    /\ now' = now + 1
    /\ UNCHANGED <<stopReq, schedVars, loopVars>>

Top ==
    /\ pc = "top"
    /\ observed' = (observed \/ stopReq)
    /\ phase' = IF stopReq /\ ~BUG_NO_STOP_CHECK THEN "Stopped" ELSE phase
    /\ pc' = "decide"
    /\ UNCHANGED <<now, stopReq, due, nextDue, todo, deferred, progressed, current, last, passes, wakeAt, outcome, begun, recorded, runAfterStop>>

DecideStop ==
    /\ pc = "decide" /\ phase = "Stopped"
    /\ pc' = "done"
    /\ UNCHANGED <<now, stopReq, schedVars, wakeAt, outcome, begun, recorded, observed, runAfterStop>>

IdleSleep ==
    /\ pc = "decide" /\ phase = "Idle" /\ now < due
    /\ wakeAt' = due
    /\ pc' = "sleep"
    /\ UNCHANGED <<now, stopReq, schedVars, outcome, begun, recorded, observed, runAfterStop>>

StartPass ==
    /\ pc = "decide" /\ phase = "Idle" /\ now >= due
    /\ phase' = "Pass"
    /\ passes' = passes + 1
    /\ nextDue' = now + Interval
    /\ todo' = Profiles
    /\ deferred' = {}
    /\ progressed' = FALSE
    /\ current' = 0
    /\ UNCHANGED <<now, stopReq, due, last, pc, wakeAt, outcome, begun, recorded, observed, runAfterStop>>

PickProfile ==
    /\ pc = "decide" /\ phase = "Pass" /\ todo # {}
    /\ current' = Stalest(todo)
    /\ pc' = "run"
    /\ UNCHANGED <<now, stopReq, phase, due, nextDue, todo, deferred, progressed, last, passes, wakeAt, outcome, begun, recorded, observed, runAfterStop>>

Requeue ==
    /\ pc = "decide" /\ phase = "Pass" /\ todo = {}
    /\ progressed /\ deferred # {}
    /\ todo' = deferred
    /\ deferred' = {}
    /\ progressed' = FALSE
    /\ UNCHANGED <<now, stopReq, phase, due, nextDue, current, last, passes, pc, wakeAt, outcome, begun, recorded, observed, runAfterStop>>

EndPass ==
    /\ pc = "decide" /\ phase = "Pass" /\ todo = {}
    /\ ~(progressed /\ deferred # {})
    /\ phase' = "Idle"
    /\ due' = nextDue
    /\ UNCHANGED <<now, stopReq, nextDue, todo, deferred, progressed, current, last, passes, pc, wakeAt, outcome, begun, recorded, observed, runAfterStop>>

SleepElapsed ==
    /\ pc = "sleep" /\ now >= wakeAt
    /\ pc' = "top"
    /\ UNCHANGED <<now, stopReq, schedVars, wakeAt, outcome, begun, recorded, observed, runAfterStop>>

SleepStop ==
    /\ pc = "sleep" /\ ~BUG_UNINTERRUPTIBLE_SLEEP /\ stopReq
    /\ phase' = "Stopped"
    /\ pc' = "top"
    /\ UNCHANGED <<now, stopReq, due, nextDue, todo, deferred, progressed, current, last, passes, wakeAt, outcome, begun, recorded, observed, runAfterStop>>

BeginRun ==
    /\ pc = "run" /\ current # 0
    /\ pc' = "inrun"
    /\ begun' = begun + 1
    /\ runAfterStop' = (runAfterStop \/ observed)
    /\ UNCHANGED <<now, stopReq, schedVars, wakeAt, outcome, recorded, observed>>

EndRun ==
    /\ pc = "inrun"
    /\ \E o \in {x \in Outcomes : x # "Interrupted" \/ stopReq} : outcome' = o
    /\ pc' = "record"
    /\ UNCHANGED <<now, stopReq, schedVars, wakeAt, begun, recorded, observed, runAfterStop>>

RecordCompleted ==
    /\ pc = "record" /\ outcome = "Completed"
    /\ todo' = todo \ {current}
    /\ progressed' = TRUE
    /\ last' = [last EXCEPT ![current] = now]
    /\ recorded' = recorded + 1
    /\ current' = 0
    /\ pc' = "top"
    /\ UNCHANGED <<now, stopReq, phase, due, nextDue, deferred, passes, wakeAt, outcome, begun, observed, runAfterStop>>

RecordFailed ==
    /\ pc = "record" /\ outcome = "Failed"
    /\ todo' = todo \ {current}
    /\ progressed' = TRUE
    /\ recorded' = recorded + 1
    /\ current' = 0
    /\ pc' = "top"
    /\ UNCHANGED <<now, stopReq, phase, due, nextDue, deferred, last, passes, wakeAt, outcome, begun, observed, runAfterStop>>

RecordNotOwner ==
    /\ pc = "record" /\ outcome = "NotOwner"
    /\ todo' = todo \ {current}
    /\ deferred' = deferred \cup {current}
    /\ recorded' = recorded + 1
    /\ current' = 0
    /\ pc' = "top"
    /\ UNCHANGED <<now, stopReq, phase, due, nextDue, progressed, last, passes, wakeAt, outcome, begun, observed, runAfterStop>>

RecordInterrupted ==
    /\ pc = "record" /\ outcome = "Interrupted"
    /\ phase' = "Stopped"
    /\ recorded' = recorded + 1
    /\ current' = 0
    /\ pc' = "top"
    /\ UNCHANGED <<now, stopReq, due, nextDue, todo, deferred, progressed, last, passes, wakeAt, outcome, begun, observed, runAfterStop>>

Terminated ==
    /\ pc = "done"
    /\ UNCHANGED vars

Next ==
    \/ Signal \/ Tick
    \/ Top \/ DecideStop \/ IdleSleep \/ StartPass \/ PickProfile \/ Requeue \/ EndPass
    \/ SleepElapsed \/ SleepStop
    \/ BeginRun \/ EndRun
    \/ RecordCompleted \/ RecordFailed \/ RecordNotOwner \/ RecordInterrupted
    \/ Terminated

Serve ==
    /\ WF_vars(Top)
    /\ WF_vars(DecideStop \/ IdleSleep \/ StartPass \/ PickProfile \/ Requeue \/ EndPass)
    /\ WF_vars(SleepElapsed)
    /\ WF_vars(SleepStop)
    /\ WF_vars(BeginRun)
    /\ WF_vars(EndRun)
    /\ WF_vars(RecordCompleted \/ RecordFailed \/ RecordNotOwner \/ RecordInterrupted)

Spec == Init /\ [][Next]_vars /\ Serve

TypeOK ==
    /\ now \in 0..MaxNow
    /\ stopReq \in BOOLEAN
    /\ phase \in {"Idle", "Pass", "Stopped"}
    /\ due \in 0..(MaxNow + Interval)
    /\ nextDue \in 0..(MaxNow + Interval)
    /\ todo \subseteq Profiles
    /\ deferred \subseteq Profiles
    /\ progressed \in BOOLEAN
    /\ current \in Profiles \cup {0}
    /\ last \in [Profiles -> -1..MaxNow]
    /\ passes \in 0..(MaxNow + 2)
    /\ pc \in {"top", "decide", "sleep", "run", "inrun", "record", "done"}
    /\ wakeAt \in 0..(MaxNow + Interval)
    /\ outcome \in Outcomes \cup {"none"}
    /\ begun \in 0..(P * P * (MaxNow + 2))
    /\ recorded \in 0..(P * P * (MaxNow + 2))
    /\ observed \in BOOLEAN
    /\ runAfterStop \in BOOLEAN

NoOverlap == begun - recorded \in {0, 1}

OutcomeOnce == (pc \in {"inrun", "record"}) <=> (begun = recorded + 1)

NoRunAfterStop == ~runAfterStop

RunWellFormed == pc \in {"inrun", "record"} => current \in Profiles

StopOnlyAfterSignal == phase = "Stopped" => stopReq

ShutdownCompletes == stopReq ~> pc = "done"
====
