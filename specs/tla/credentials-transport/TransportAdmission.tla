---- MODULE TransportAdmission ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    Waiters,
    Socks,
    BUG_NO_PASS,
    ADMISSION_TIMEOUT_ENABLED

VARIABLES
    rs,
    slot,
    free,
    pend,
    owned

vars == <<rs, slot, free, pend, owned>>

RStates == {"start", "evict", "select", "wait", "connecting", "done", "admissionTimeout", "networkTimeout"}
SStates == {"pbusy", "fin", "wbusy", "connecting", "idle", "closing", "gone"}
NoSocket == "none"

PBusy == {c \in Socks : slot[c] = "pbusy"}
Parked == {w \in Waiters : rs[w] = "wait"}
Runnable == {w \in Waiters : rs[w] \in {"start", "evict", "select", "connecting"}}

TypeOK ==
    /\ rs \in [Waiters -> RStates]
    /\ slot \in [Socks -> SStates]
    /\ free \in 0..Cardinality(Socks)
    /\ pend \in BOOLEAN
    /\ owned \in [Waiters -> Socks \cup {NoSocket}]

Conservation ==
    free + Cardinality({c \in Socks : slot[c] # "gone"}) = Cardinality(Socks)

NoStrandedWaiter ==
    ~( Parked # {}
       /\ Runnable = {}
       /\ ~pend
       /\ free = 0
       /\ \E c \in Socks : slot[c] = "idle" )

Init ==
    /\ rs = [w \in Waiters |-> "start"]
    /\ \/ slot = [c \in Socks |-> "pbusy"]
       \/ slot = [c \in Socks |-> "idle"]
    /\ free = 0
    /\ pend = FALSE
    /\ owned = [w \in Waiters |-> NoSocket]

Take(w) ==
    /\ rs[w] \in {"start", "select", "wait"}
    /\ free > 0
    /\ \E c \in Socks :
        /\ slot[c] = "gone"
        /\ slot' = [slot EXCEPT ![c] = "connecting"]
        /\ owned' = [owned EXCEPT ![w] = c]
    /\ rs' = [rs EXCEPT ![w] = "connecting"]
    /\ free' = free - 1
    /\ UNCHANGED pend

StartSlow(w) ==
    /\ rs[w] = "start"
    /\ free = 0
    /\ rs' = [rs EXCEPT ![w] = "evict"]
    /\ UNCHANGED <<slot, free, pend, owned>>

EvictIdle(w) ==
    /\ rs[w] = "evict"
    /\ \E c \in Socks :
        /\ slot[c] = "idle"
        /\ slot' = [slot EXCEPT ![c] = "closing"]
        /\ IF BUG_NO_PASS
            THEN /\ rs' = [rs EXCEPT ![w] = "select"]
                 /\ UNCHANGED pend
            ELSE \/ /\ \E v \in Parked :
                        rs' = [rs EXCEPT ![w] = "select", ![v] = "evict"]
                    /\ UNCHANGED pend
                 \/ /\ Parked = {}
                    /\ rs' = [rs EXCEPT ![w] = "select"]
                    /\ pend' = TRUE
    /\ UNCHANGED <<free, owned>>

EvictNone(w) ==
    /\ rs[w] = "evict"
    /\ ~(\E c \in Socks : slot[c] = "idle")
    /\ rs' = [rs EXCEPT ![w] = "select"]
    /\ UNCHANGED <<slot, free, pend, owned>>

Select(w) ==
    /\ rs[w] = "select"
    /\ free = 0
    /\ IF pend
        THEN /\ pend' = FALSE
             /\ rs' = [rs EXCEPT ![w] = "evict"]
        ELSE /\ rs' = [rs EXCEPT ![w] = "wait"]
             /\ UNCHANGED pend
    /\ UNCHANGED <<slot, free, owned>>

Notify1 ==
    \/ /\ \E v \in Parked : rs' = [rs EXCEPT ![v] = "evict"]
       /\ UNCHANGED pend
    \/ /\ Parked = {}
       /\ pend' = TRUE
       /\ UNCHANGED <<rs, owned>>

FinishMid(c) ==
    /\ slot[c] = "pbusy"
    /\ Cardinality(PBusy) > 1
    /\ slot' = [slot EXCEPT ![c] = "fin"]
    /\ UNCHANGED <<rs, free, pend, owned>>

FinishLast(c) ==
    /\ slot[c] = "pbusy"
    /\ PBusy = {c}
    /\ slot' = [x \in Socks |-> IF slot[x] \in {"pbusy", "fin"} THEN "idle" ELSE slot[x]]
    /\ Notify1
    /\ UNCHANGED <<free, owned>>

FinishOwn(c) ==
    /\ slot[c] = "wbusy"
    /\ slot' = [slot EXCEPT ![c] = "idle"]
    /\ Notify1
    /\ UNCHANGED <<free, owned>>

Close(c) ==
    /\ slot[c] = "closing"
    /\ slot' = [slot EXCEPT ![c] = "gone"]
    /\ free' = free + 1
    /\ UNCHANGED <<rs, pend, owned>>

ConnectComplete(w) ==
    /\ rs[w] = "connecting"
    /\ owned[w] \in Socks
    /\ slot' = [slot EXCEPT ![owned[w]] = "wbusy"]
    /\ rs' = [rs EXCEPT ![w] = "done"]
    /\ owned' = [owned EXCEPT ![w] = NoSocket]
    /\ UNCHANGED <<free, pend>>

ConnectTimeout(w) ==
    /\ rs[w] = "connecting"
    /\ owned[w] \in Socks
    /\ slot' = [slot EXCEPT ![owned[w]] = "gone"]
    /\ rs' = [rs EXCEPT ![w] = "networkTimeout"]
    /\ free' = free + 1
    /\ owned' = [owned EXCEPT ![w] = NoSocket]
    /\ UNCHANGED pend

AdmissionTimeout(w) ==
    /\ ADMISSION_TIMEOUT_ENABLED
    /\ rs[w] = "wait"
    /\ rs' = [rs EXCEPT ![w] = "admissionTimeout"]
    /\ UNCHANGED <<slot, free, pend, owned>>

WStep(w) ==
    Take(w) \/ StartSlow(w) \/ EvictIdle(w) \/ EvictNone(w) \/ Select(w)
    \/ ConnectComplete(w) \/ ConnectTimeout(w) \/ AdmissionTimeout(w)

SStep(c) ==
    FinishMid(c) \/ FinishLast(c) \/ FinishOwn(c) \/ Close(c)

Next ==
    \/ \E w \in Waiters : WStep(w)
    \/ \E c \in Socks : SStep(c)
    \/ (\A w \in Waiters : rs[w] \in {"done", "admissionTimeout", "networkTimeout"})
       /\ UNCHANGED vars

Fairness ==
    /\ \A w \in Waiters : WF_vars(WStep(w))
    /\ \A c \in Socks : WF_vars(SStep(c))

Spec == Init /\ [][Next]_vars /\ Fairness

AllWaitersResolve ==
    \A w \in Waiters : <>(rs[w] \in {"done", "admissionTimeout", "networkTimeout"})

AllWaitersAdmitted ==
    \A w \in Waiters : <>(rs[w] \in {"connecting", "done", "networkTimeout"})

====
