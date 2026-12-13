---- MODULE EndpointLeaseCache ----
EXTENDS Naturals, FiniteSets
\* A caller runs once, so its identity names the flight it can lead.
\* EndCooldown abstracts the timer; it is independent of an enrolled waiter.
\* Only the expired.cfg mutation allows an expired publication.
CONSTANTS Clients, MaxClock, MaxTTL, AllowExpired, RetryFailedWaiter
VARIABLES clock, phase, sampled, lease, returned, calls, pending, joined, cooling
vars == <<clock, phase, sampled, lease, returned, calls, pending, joined, cooling>>
Empty == [owner |-> "none", born |-> 0, expiry |-> 0, delivered |-> 0]
Init ==
  /\ clock = 0
  /\ phase = [c \in Clients |-> "idle"]
  /\ sampled = [c \in Clients |-> 0]
  /\ lease = Empty
  /\ returned = [c \in Clients |-> Empty]
  /\ calls = 0
  /\ pending = "none"
  /\ joined = [c \in Clients |-> "none"]
  /\ cooling = FALSE
Tick ==
  /\ clock < MaxClock
  /\ clock' = clock + 1
  /\ UNCHANGED <<phase, sampled, lease, returned, calls, pending, joined, cooling>>
Sample(c) ==
  /\ phase[c] = "idle"
  /\ phase' = [phase EXCEPT ![c] = "lookup"]
  /\ sampled' = [sampled EXCEPT ![c] = clock]
  /\ UNCHANGED <<clock, lease, returned, calls, pending, joined, cooling>>
Hit(c) ==
  /\ phase[c] = "lookup"
  /\ lease.expiry > sampled[c]
  /\ phase' = [phase EXCEPT ![c] = "hit"]
  /\ returned' = [returned EXCEPT ![c] = lease]
  /\ UNCHANGED <<clock, sampled, lease, calls, pending, joined, cooling>>
Miss(c) ==
  /\ phase[c] = "lookup"
  /\ lease.expiry <= sampled[c]
  /\ ~cooling
  /\ IF pending = "none"
        THEN /\ phase' = [phase EXCEPT ![c] = "dispatch"]
             /\ pending' = c
             /\ UNCHANGED joined
        ELSE /\ phase' = [phase EXCEPT ![c] = "waiting"]
             /\ joined' = [joined EXCEPT ![c] = pending]
             /\ UNCHANGED pending
  /\ UNCHANGED <<clock, sampled, lease, returned, calls, cooling>>
Dispatch(c) ==
  /\ phase[c] = "dispatch"
  /\ phase' = [phase EXCEPT ![c] = "inflight"]
  /\ calls' = calls + 1
  /\ UNCHANGED <<clock, sampled, lease, returned, pending, joined, cooling>>
Validated(c) ==
  /\ phase[c] = "inflight"
  /\ phase' = [phase EXCEPT ![c] = "validated"]
  /\ UNCHANGED <<clock, sampled, lease, returned, calls, pending, joined, cooling>>
Failed(c) ==
  /\ phase[c] \in {"inflight", "validated"}
  /\ phase' = [phase EXCEPT ![c] = "failed"]
  /\ pending' = "none"
  /\ cooling' = TRUE
  /\ UNCHANGED <<clock, sampled, lease, returned, calls, joined>>
EndCooldown ==
  /\ cooling
  /\ cooling' = FALSE
  /\ UNCHANGED <<clock, phase, sampled, lease, returned, calls, pending, joined>>
Cancel(c) ==
  /\ phase[c] \in {"lookup", "dispatch", "inflight", "validated", "waiting"}
  /\ phase' = [phase EXCEPT ![c] = "cancelled"]
  /\ pending' = IF pending = c THEN "none" ELSE pending
  /\ UNCHANGED <<clock, sampled, lease, returned, calls, joined, cooling>>
Publish(c, ttl) ==
  /\ phase[c] = "validated"
  /\ (AllowExpired \/ clock < sampled[c] + ttl)
  /\ LET value == [owner |-> c, born |-> sampled[c], expiry |-> sampled[c] + ttl, delivered |-> clock] IN
     /\ lease' = value
     /\ returned' = [returned EXCEPT ![c] = value]
     /\ pending' = "none"
  /\ phase' = [phase EXCEPT ![c] = "published"]
  /\ UNCHANGED <<clock, sampled, calls, joined, cooling>>
Wake(c) ==
  /\ phase[c] = "waiting"
  /\ joined[c] \in Clients
  /\ LET leader == joined[c] IN
     /\ phase[leader] \in {"failed", "cancelled", "published"}
     /\ IF phase[leader] = "failed" /\ ~RetryFailedWaiter
           THEN /\ phase' = [phase EXCEPT ![c] = "failed"]
                /\ UNCHANGED <<sampled, returned>>
           ELSE /\ sampled' = [sampled EXCEPT ![c] = clock]
                /\ IF phase[leader] = "published" /\ returned[leader].expiry > clock
                      THEN /\ phase' = [phase EXCEPT ![c] = "hit"]
                           /\ returned' = [returned EXCEPT ![c] = returned[leader]]
                      ELSE /\ phase' = [phase EXCEPT ![c] = "lookup"]
                           /\ UNCHANGED returned
  /\ joined' = [joined EXCEPT ![c] = "none"]
  /\ UNCHANGED <<clock, lease, calls, pending, cooling>>
Next ==
  \/ Tick \/ EndCooldown
  \/ \E c \in Clients:
       \/ Sample(c) \/ Hit(c) \/ Miss(c) \/ Dispatch(c) \/ Validated(c)
       \/ Failed(c) \/ Cancel(c)
       \/ Wake(c)
       \/ \E ttl \in 1..MaxTTL: Publish(c, ttl)
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
OwnerMatches ==
  {c \in Clients: phase[c] \in {"dispatch", "inflight", "validated"}} =
      IF pending = "none" THEN {} ELSE {pending}
Settled == \A c \in Clients: phase[c] \in {"hit","published","cancelled","failed"}
Progress == <>Settled
ReturnAuthorized ==
  \A c \in Clients:
    /\ (phase[c] = "hit" => returned[c].expiry > sampled[c])
    /\ (phase[c] = "published" => /\ returned[c].owner = c
                                      /\ returned[c].born = sampled[c]
                                      /\ returned[c].expiry - sampled[c] \in 1..MaxTTL)
    /\ (phase[c] \notin {"hit", "published"} => returned[c] = Empty)
CachePublished ==
  lease # Empty => /\ lease.owner \in Clients
                    /\ phase[lease.owner] = "published"
                    /\ lease = returned[lease.owner]
Bounds == calls \in 0..Cardinality(Clients)
NoConcurrentDiscovery ==
  Cardinality({c \in Clients: phase[c] = "inflight"}) <= 1
NoExpiredFreshResponse ==
  \A c \in Clients: phase[c] = "published" => returned[c].expiry > returned[c].delivered
NeverOverwritesLaterSample ==
  lease # Empty => \A c \in Clients: phase[c] = "published" => lease.born >= sampled[c]
FailurePending(c) ==
  /\ phase[c] = "waiting"
  /\ joined[c] \in {p \in Clients: phase[p] = "failed"}
NoFailedFlightReelection == [] [\A c \in Clients:
  FailurePending(c) => phase'[c] \in {"waiting", "failed", "cancelled"}]_vars
NoElectionsDuringCooldown == [] [cooling => pending' = "none"]_vars
NoCancelledFollowerRecovery == [] [\A c \in Clients:
  (phase[c] = "waiting" /\ joined[c] \in {p \in Clients: phase[p] = "cancelled"})
    => phase'[c] # "lookup"]_vars
NoNewFlightWhileOldFailureUnread == [] [\A c \in Clients:
  (phase[c] = "lookup" /\ ~cooling /\ (\E w \in Clients: FailurePending(w)))
    => phase'[c] # "dispatch"]_vars
====
