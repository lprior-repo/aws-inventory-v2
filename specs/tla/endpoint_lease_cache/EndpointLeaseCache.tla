---- MODULE EndpointLeaseCache ----
EXTENDS Naturals, FiniteSets
\* One key with competing clients. Capacity and failure cooldown are abstracted
\* as delays. Failed covers validation errors, including an elapsed TTL.
\* Only the expired.cfg mutation allows an expired publication.
CONSTANTS Clients, MaxClock, MaxTTL, AllowExpired
VARIABLES clock, phase, sampled, lease, returned, calls, pending
vars == <<clock, phase, sampled, lease, returned, calls, pending>>
Empty == [owner |-> "none", born |-> 0, expiry |-> 0, delivered |-> 0]
Init ==
  /\ clock = 0
  /\ phase = [c \in Clients |-> "idle"]
  /\ sampled = [c \in Clients |-> 0]
  /\ lease = Empty
  /\ returned = [c \in Clients |-> Empty]
  /\ calls = 0
  /\ pending = "none"
Tick ==
  /\ clock < MaxClock
  /\ clock' = clock + 1
  /\ UNCHANGED <<phase, sampled, lease, returned, calls, pending>>
Sample(c) ==
  /\ phase[c] = "idle"
  /\ phase' = [phase EXCEPT ![c] = "lookup"]
  /\ sampled' = [sampled EXCEPT ![c] = clock]
  /\ UNCHANGED <<clock, lease, returned, calls, pending>>
Hit(c) ==
  /\ phase[c] = "lookup"
  /\ lease.expiry > sampled[c]
  /\ phase' = [phase EXCEPT ![c] = "hit"]
  /\ returned' = [returned EXCEPT ![c] = lease]
  /\ UNCHANGED <<clock, sampled, lease, calls, pending>>
Miss(c) ==
  /\ phase[c] = "lookup"
  /\ lease.expiry <= sampled[c]
  /\ IF pending = "none"
        THEN /\ phase' = [phase EXCEPT ![c] = "dispatch"]
             /\ pending' = c
        ELSE /\ phase' = [phase EXCEPT ![c] = "waiting"]
             /\ UNCHANGED pending
  /\ UNCHANGED <<clock, sampled, lease, returned, calls>>
Dispatch(c) ==
  /\ phase[c] = "dispatch"
  /\ phase' = [phase EXCEPT ![c] = "inflight"]
  /\ calls' = calls + 1
  /\ UNCHANGED <<clock, sampled, lease, returned, pending>>
Validated(c) ==
  /\ phase[c] = "inflight"
  /\ phase' = [phase EXCEPT ![c] = "validated"]
  /\ UNCHANGED <<clock, sampled, lease, returned, calls, pending>>
Failed(c) ==
  /\ phase[c] \in {"inflight", "validated"}
  /\ phase' = [phase EXCEPT ![c] = "failed"]
  /\ pending' = IF pending = c THEN "none" ELSE pending
  /\ UNCHANGED <<clock, sampled, lease, returned, calls>>
Cancel(c) ==
  /\ phase[c] \in {"lookup", "dispatch", "inflight", "validated", "waiting"}
  /\ phase' = [phase EXCEPT ![c] = "cancelled"]
  /\ pending' = IF pending = c THEN "none" ELSE pending
  /\ UNCHANGED <<clock, sampled, lease, returned, calls>>
Publish(c, ttl) ==
  /\ phase[c] = "validated"
  /\ (AllowExpired \/ clock < sampled[c] + ttl)
  /\ LET value == [owner |-> c, born |-> sampled[c], expiry |-> sampled[c] + ttl, delivered |-> clock] IN
     /\ lease' = value
     /\ returned' = [returned EXCEPT ![c] = value]
     /\ pending' = "none"
  /\ phase' = [phase EXCEPT ![c] = "published"]
  /\ UNCHANGED <<clock, sampled, calls>>
Wake(c) ==
  /\ phase[c] = "waiting"
  /\ pending = "none"
  /\ phase' = [phase EXCEPT ![c] = "lookup"]
  /\ sampled' = [sampled EXCEPT ![c] = clock]
  /\ UNCHANGED <<clock, lease, returned, calls, pending>>
Next ==
  \/ Tick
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
====
