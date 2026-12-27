---- MODULE RequestDemand ----
EXTENDS Naturals, FiniteSets

CONSTANTS Owners, ShareToken, ForgetSignal, CheckTaskLocalEveryPoll
ASSUME /\ IsFiniteSet(Owners) /\ Cardinality(Owners) >= 2
       /\ ShareToken \in BOOLEAN /\ ForgetSignal \in BOOLEAN
       /\ CheckTaskLocalEveryPoll \in BOOLEAN

Dials == Owners \X {1, 2}
Terminal == {"ready", "failed", "interrupted"}
VARIABLES live, signalled, state, started, detached
vars == <<live, signalled, state, started, detached>>

Init ==
    /\ live = Owners
    /\ signalled = {}
    /\ state = [d \in Dials |-> "pending"]
    /\ started = {}
    /\ detached = {}

EndRequest(r) ==
    /\ r \in live
    /\ live' = live \ {r}
    /\ signalled' = IF ForgetSignal THEN signalled ELSE
          IF ShareToken THEN Owners ELSE signalled \cup {r}
    /\ UNCHANGED <<state, started, detached>>

BeginPoll(d) ==
    /\ state[d] = "pending"
    /\ state' = [state EXCEPT ![d] =
          IF d[1] \in signalled \/ (CheckTaskLocalEveryPoll /\ d \in detached)
          THEN "interrupted" ELSE "polling"]
    /\ started' = started \cup {d}
    /\ UNCHANGED <<live, signalled, detached>>

PoolWins(d) ==
    /\ d \in started
    /\ state[d] = "pending"
    /\ d \notin detached
    /\ detached' = detached \cup {d}
    /\ UNCHANGED <<live, signalled, state, started>>

FinishPoll(d) ==
    /\ state[d] = "polling"
    /\ \E result \in {"pending", "failed", "ready"} :
          state' = [state EXCEPT ![d] = result]
    /\ UNCHANGED <<live, signalled, started, detached>>

Poll(d) == BeginPoll(d) \/ FinishPoll(d)
Done == live = {} /\ \A d \in Dials : state[d] \in Terminal
Next == \/ \E r \in Owners : EndRequest(r)
        \/ \E d \in Dials : Poll(d)
        \/ \E d \in Dials : PoolWins(d)
        \/ Done /\ UNCHANGED vars

TypeOK ==
    /\ live \subseteq Owners /\ signalled \subseteq Owners
    /\ state \in [Dials -> (Terminal \cup {"pending", "polling"})]
    /\ started \subseteq Dials /\ detached \subseteq started
NoForegroundFalseCancellation == \A d \in Dials :
    state[d] = "interrupted" => (d[1] \notin live \/ d \in detached)
DetachedNeverRepolled == \A d \in detached : state[d] # "polling"
WakeAll == \A d \in Dials :
    (d[1] \notin live /\ state[d] = "pending") => d[1] \in signalled

Spec == Init /\ [][Next]_vars /\ (\A d \in Dials : WF_vars(Poll(d)))
Reclaimed == \A d \in Dials :
    (d[1] \notin live) ~> (state[d] \in Terminal)
====
