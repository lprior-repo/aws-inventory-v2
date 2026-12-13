---- MODULE RequestDemand ----
EXTENDS Naturals, FiniteSets

\* transport/demand.rs and MetadataConnector::call, uncapped path only.
\* Each owner has two concurrent setup futures, e.g. an earlier pool race
\* that Hyper detached during a retry plus the current connection attempt.
\* Start at the first pending poll of each. Pool hits that create no dial
\* require no token. DNS, TCP, TLS and the single deadline are abstracted
\* by setup finishing, remaining pending or failing (see UncappedConnect).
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

\* Receipt of response headers, an error, or dropping the request ends the
\* request future. This does not depend on consuming the response body.
EndRequest(r) ==
    /\ r \in live
    /\ live' = live \ {r}
    /\ signalled' = IF ForgetSignal THEN signalled ELSE
          IF ShareToken THEN Owners ELSE signalled \cup {r}
    /\ UNCHANGED <<state, started, detached>>

\* A poll checks cancellation before polling setup. A concurrently-running
\* setup may already have passed that check when EndRequest runs. The initial
\* poll runs in the request task-local scope. Hyper can later detach a pending
\* connection after pool checkout wins; each subsequent poll then has no
\* request task-local scope and must abort before polling setup again.
BeginPoll(d) ==
    /\ state[d] = "pending"
    /\ state' = [state EXCEPT ![d] =
          IF d[1] \in signalled \/ (CheckTaskLocalEveryPoll /\ d \in detached)
          THEN "interrupted" ELSE "polling"]
    /\ started' = started \cup {d}
    /\ UNCHANGED <<live, signalled, detached>>

\* Hyper's pool checkout won after this connect future was first polled.
\* It is now detached and its next poll runs in a background task.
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
\* A live request may lose only a dial Hyper detached. A foreground retry
\* owned by that request remains independent and may still finish normally.
NoForegroundFalseCancellation == \A d \in Dials :
    state[d] = "interrupted" => (d[1] \notin live \/ d \in detached)
DetachedNeverRepolled == \A d \in detached : state[d] # "polling"
WakeAll == \A d \in Dials :
    (d[1] \notin live /\ state[d] = "pending") => d[1] \in signalled

\* Conditional on scheduling woken tasks and finishing an in-progress poll.
\* No assumption that remote peers respond or that requests eventually end.
Spec == Init /\ [][Next]_vars /\ (\A d \in Dials : WF_vars(Poll(d)))
Reclaimed == \A d \in Dials :
    (d[1] \notin live) ~> (state[d] \in Terminal)
====
