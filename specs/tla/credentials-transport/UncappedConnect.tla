---- MODULE UncappedConnect ----
EXTENDS Naturals, FiniteSets

\* Standalone path only. Attempts start together without admission. Each
\* connection gets a single deadline::connect scope (socket.rs). A named
\* endpoint may await a shared lookup, whereas a literal address skips DNS.
\* Resolve abstracts completion of one caller's await, including a waiter
\* that takes over a cancelled lookup. The resolver itself is not modeled.
\* Deadline represents an inner future still Pending at timeout. Polling
\* can instead finish the operation first, even on the last tick.
\* A typed error can still lose a pool race before SdkConnector::call sees it.
\* Observe abstracts the two counter updates after a surfaced deadline.
\* Only quiescent counts are compared. Kernel timeouts, request timeouts,
\* retries, counter saturation and interleaved snapshots are out of scope.
CONSTANTS Attempts, Budget, SharePhase, CountDropped
ASSUME /\ Attempts # {} /\ IsFiniteSet(Attempts)
       /\ Budget \in Nat /\ Budget > 0
       /\ SharePhase \in BOOLEAN /\ CountDropped \in BOOLEAN

Phases == {"dns", "tcp", "tls"}
States == Phases \cup {"error", "seen", "dropped", "success"}
VARIABLES pc, ticks, phase, captured, expiredIn, observed
vars == <<pc, ticks, phase, captured, expiredIn, observed>>

TypeOK ==
    /\ pc \in [Attempts -> States]
    /\ ticks \in 0..Budget
    /\ phase \in [Attempts -> Phases]
    /\ captured \in [Attempts -> Phases \cup {"none"}]
    /\ expiredIn \in [Attempts -> Phases \cup {"none"}]
    /\ observed \in [Phases -> 0..Cardinality(Attempts)]

Init ==
    /\ pc \in [Attempts -> {"dns", "tcp"}]
    /\ phase = pc
    /\ ticks = 0
    /\ captured = [a \in Attempts |-> "none"]
    /\ expiredIn = captured
    /\ observed = [p \in Phases |-> 0]

Tick ==
    /\ ticks < Budget
    /\ ticks' = ticks + 1
    /\ UNCHANGED <<pc, phase, captured, expiredIn, observed>>

\* SharedResolver returns before connecting. LimitedTcpConnector then hands
\* the connected stream to TLS. Neither transition renews the deadline.
Advance(a) ==
    /\ pc[a] \in {"dns", "tcp"}
    /\ LET p == IF pc[a] = "dns" THEN "tcp" ELSE "tls"
       IN /\ pc' = [pc EXCEPT ![a] = p]
          /\ phase' = IF SharePhase THEN [i \in Attempts |-> p]
                      ELSE [phase EXCEPT ![a] = p]
    /\ UNCHANGED <<ticks, captured, expiredIn, observed>>

Finish(a) ==
    /\ pc[a] \in {"tcp", "tls"}
    /\ pc' = [pc EXCEPT ![a] = "success"]
    /\ UNCHANGED <<ticks, phase, captured, expiredIn, observed>>

Deadline(a) ==
    /\ ticks = Budget /\ pc[a] \in Phases
    /\ pc' = [pc EXCEPT ![a] = "error"]
    /\ expiredIn' = [expiredIn EXCEPT ![a] = pc[a]]
    /\ captured' = [captured EXCEPT ![a] = phase[a]]
    /\ UNCHANGED <<ticks, phase, observed>>

Inc(a) == [observed EXCEPT ![captured[a]] = @ + 1]

Observe(a) ==
    /\ pc[a] = "error"
    /\ pc' = [pc EXCEPT ![a] = "seen"]
    /\ observed' = Inc(a)
    /\ UNCHANGED <<ticks, phase, captured, expiredIn>>

Drop(a) ==
    /\ pc[a] \in Phases \cup {"error"}
    /\ pc' = [pc EXCEPT ![a] = "dropped"]
    /\ observed' = IF CountDropped /\ pc[a] = "error" THEN Inc(a) ELSE observed
    /\ UNCHANGED <<ticks, phase, captured, expiredIn>>

Done == \A a \in Attempts : pc[a] \in {"seen", "success", "dropped"}
Next == \/ Tick
        \/ \E a \in Attempts : Advance(a) \/ Finish(a) \/ Deadline(a) \/ Observe(a) \/ Drop(a)
        \/ Done /\ UNCHANGED vars

ExactPhase == captured = expiredIn
OnlySurfaced == \A p \in Phases :
    observed[p] = Cardinality({a \in Attempts : pc[a] = "seen" /\ expiredIn[a] = p})
\* The finite nonterminal steps cannot cycle. Weak fairness excludes eternal
\* stuttering before a tick, completion, cancellation or error delivery.
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
Resolved == <>Done
====
