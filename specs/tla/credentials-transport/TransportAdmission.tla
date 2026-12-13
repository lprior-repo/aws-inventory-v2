---- MODULE TransportAdmission ----
\* This model covers an explicit SDK connection limit (Some(limit)).
\* With None the sweep connector proceeds directly to network connect.
\* No semaphore, admission timer or wait queue is created for that mode.
\*   acquire_permit: try_acquire once, then loop {
\*       evict_one; if evicted { notify_one };          -- synchronous, one step
\*       select! { acquire_owned | wait_for_idle } }
\*   MetadataConnector::call: acquire_permit has an independent admission
\*   deadline; only after it owns a permit does the network connect/TLS future
\*   start its connect_timeout deadline.
\*   IdleRegistry::evict_one: claims one idle, non-closing socket.
\*   finish_request: notify_one and idle flags only on the LAST active
\*     request of an origin; then every connection of that origin is idle.
\*   PermittedIo drop: a closed socket returns its semaphore permit.
\*
\* Socket lifecycle (slot):
\*   pbusy   pooled origin P, request active, holds a permit
\*   fin     pooled origin P, request done, but origin still has active requests
\*           (idle flag not set; not evictable)
\*   wbusy   socket owned by a waiter's own request on origin W
\*   idle    evictable (idle flag true)
\*   closing claimed by evict_one; permit returned on close
\*   gone    closed; permit back in the semaphore
\*
\* Notify semantics (tokio Notify::notify_one): wakes one parked wait_for_idle()
\* if any, otherwise stores one permit consumed by the next notified().await.
\*
\* Out of scope: the speculative-connect "no active request" error path
\* (evict_one L576, which itself notifies), pool-generation retirement,
\* register_connection notifications, per-host registration.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    Waiters,        \* concurrent acquire_permit calls (origin W)
    Socks,          \* semaphore permits (max_connections)
    BUG_NO_PASS,    \* TRUE: successful eviction does not notify_one (pre-fix code)
    ADMISSION_TIMEOUT_ENABLED

VARIABLES
    rs,     \* per waiter: position in acquire_permit
    slot,   \* per socket: lifecycle
    free,   \* tokio Semaphore available permits
    pend,   \* tokio Notify stored permit
    owned   \* socket permit reserved by an active connect attempt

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

\* Permit conservation: every permit is free or held by a not-yet-closed socket.
Conservation ==
    free + Cardinality({c \in Socks : slot[c] # "gone"}) = Cardinality(Socks)

\* A socket becomes idle only together with a notify (finish_request, evict-side
\* pass-on), so a parked waiter with a reclaimable idle socket, no runnable
\* waiter, no stored notify and no free permit is stranded: the idle socket
\* can only be reclaimed by a waiter that is woken, and none is.
NoStrandedWaiter ==
    ~( Parked # {}
       /\ Runnable = {}
       /\ ~pend
       /\ free = 0
       /\ \E c \in Socks : slot[c] = "idle" )

Init ==
    /\ rs = [w \in Waiters |-> "start"]
    /\ \/ slot = [c \in Socks |-> "pbusy"]      \* all pooled requests active
       \/ slot = [c \in Socks |-> "idle"]       \* origin drained before admission
    /\ free = 0
    /\ pend = FALSE
    /\ owned = [w \in Waiters |-> NoSocket]

\* acquire_permit fast path or select! acquire_owned arm: take a free permit.
\* Only the fast path (start) and the select! acquire_owned arm (select, wait)
\* poll the semaphore; a waiter that woke from wait_for_idle runs evict_one first.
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

\* Fast path failed: enter the eviction loop.
StartSlow(w) ==
    /\ rs[w] = "start"
    /\ free = 0
    /\ rs' = [rs EXCEPT ![w] = "evict"]
    /\ UNCHANGED <<slot, free, pend, owned>>

\* evict_one succeeds and, in the same synchronous step, acquire_permit calls
\* notify_one. The notify wakes one parked waiter (it re-runs its loop) or
\* stores one permit. BUG_NO_PASS models the pre-fix code, which drops it.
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

\* evict_one finds no idle socket.
EvictNone(w) ==
    /\ rs[w] = "evict"
    /\ ~(\E c \in Socks : slot[c] = "idle")
    /\ rs' = [rs EXCEPT ![w] = "select"]
    /\ UNCHANGED <<slot, free, pend, owned>>

\* select! finds no permit: consume a stored notify (wait_for_idle completes and
\* the loop re-runs), or park until a notify, a permit release, or a finish.
Select(w) ==
    /\ rs[w] = "select"
    /\ free = 0
    /\ IF pend
        THEN /\ pend' = FALSE
             /\ rs' = [rs EXCEPT ![w] = "evict"]
        ELSE /\ rs' = [rs EXCEPT ![w] = "wait"]
             /\ UNCHANGED pend
    /\ UNCHANGED <<slot, free, owned>>

\* finish_request notify_one: wake one parked waiter, otherwise store a permit.
Notify1 ==
    \/ /\ \E v \in Parked : rs' = [rs EXCEPT ![v] = "evict"]
       /\ UNCHANGED pend
    \/ /\ Parked = {}
       /\ pend' = TRUE
       /\ UNCHANGED <<rs, owned>>

\* A pooled request finishes while others on the origin remain active: the
\* socket is not marked idle and no notify happens.
FinishMid(c) ==
    /\ slot[c] = "pbusy"
    /\ Cardinality(PBusy) > 1
    /\ slot' = [slot EXCEPT ![c] = "fin"]
    /\ UNCHANGED <<rs, free, pend, owned>>

\* The origin's last pooled request finishes: every pooled socket of the origin
\* becomes idle at once, and finish_request notifies exactly once.
FinishLast(c) ==
    /\ slot[c] = "pbusy"
    /\ PBusy = {c}
    /\ slot' = [x \in Socks |-> IF slot[x] \in {"pbusy", "fin"} THEN "idle" ELSE slot[x]]
    /\ Notify1
    /\ UNCHANGED <<free, owned>>

\* A waiter-owned request finishes: its socket becomes idle and notifies.
FinishOwn(c) ==
    /\ slot[c] = "wbusy"
    /\ slot' = [slot EXCEPT ![c] = "idle"]
    /\ Notify1
    /\ UNCHANGED <<free, owned>>

\* A closing socket closes; dropping its PermittedIo returns the permit.
Close(c) ==
    /\ slot[c] = "closing"
    /\ slot' = [slot EXCEPT ![c] = "gone"]
    /\ free' = free + 1
    /\ UNCHANGED <<rs, pend, owned>>

\* Connect terminal actions are enabled only after Take has acquired a permit.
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

\* Admission timeout terminates only a waiter and never starts a network
\* attempt; all permit ownership stays with the existing sockets.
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
    \* Terminal success and deadline outcomes are stuttering states.
    \/ (\A w \in Waiters : rs[w] \in {"done", "admissionTimeout", "networkTimeout"})
       /\ UNCHANGED vars

\* Weak fairness per process: a waiter that can step eventually steps, a
\* request that can finish eventually finishes, a closing socket eventually closes.
Fairness ==
    /\ \A w \in Waiters : WF_vars(WStep(w))
    /\ \A c \in Socks : WF_vars(SStep(c))

Spec == Init /\ [][Next]_vars /\ Fairness

\* Every waiter eventually obtains its permit.
AllWaitersResolve ==
    \A w \in Waiters : <>(rs[w] \in {"done", "admissionTimeout", "networkTimeout"})

\* Compatibility liveness: when admission deadlines are disabled, every
\* request must eventually acquire a socket permit, even if network connect
\* later times out.
AllWaitersAdmitted ==
    \A w \in Waiters : <>(rs[w] \in {"connecting", "done", "networkTimeout"})

====
