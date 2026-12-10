--------------------------- MODULE ClosedSweepSeed ---------------------------
EXTENDS TLC

CONSTANTS Keys, GuardClosed, RejectAtomically
ASSUME Keys # {}
VARIABLES queue, closed, sealed, last
vars == <<queue, closed, sealed, last>>

States == {"absent", "queued", "excluded", "complete", "partial"}
Outcomes == {"initial", "seeded", "replay", "rejected", "mixed-rejected", "settled"}
Init ==
  /\ queue = [k \in Keys |-> "absent"]
  /\ closed = FALSE
  /\ sealed = queue
  /\ last = "initial"

Known == {k \in Keys : queue[k] # "absent"}
SettledGood(q) ==
  /\ \E k \in Keys : q[k] # "absent"
  /\ \A k \in Keys : q[k] \in {"absent", "excluded", "complete"}

Added(k, excluded) == IF k \in excluded THEN "excluded" ELSE "queued"
Insert(q, keys, excluded) ==
  [k \in Keys |-> IF k \in keys THEN Added(k, excluded) ELSE q[k]]

Seed(batch, excluded) ==
  LET missing == batch \ Known IN
  IF closed /\ missing # {} /\ GuardClosed
  THEN /\ last' = IF batch \cap Known = {} THEN "rejected" ELSE "mixed-rejected"
       /\ queue' = IF RejectAtomically THEN queue ELSE Insert(queue, missing, excluded)
       /\ UNCHANGED <<closed, sealed>>
  ELSE LET q == Insert(queue, missing, excluded)
           closes == excluded # {} /\ (\A key \in Keys : q[key] \in {"absent", "excluded"})
       IN /\ queue' = q
          /\ last' = IF missing = {} THEN "replay" ELSE "seeded"
          /\ closed' = (closed \/ closes)
          /\ sealed' = IF ~closed /\ closes THEN q ELSE sealed

Settle(k, success) ==
  /\ queue[k] = "queued"
  /\ LET q == [queue EXCEPT ![k] = IF success THEN "complete" ELSE "partial"]
         closes == SettledGood(q)
     IN /\ queue' = q
        /\ closed' = (closed \/ closes)
        /\ sealed' = IF ~closed /\ closes THEN q ELSE sealed
  /\ last' = "settled"

Next ==
  \/ \E batch \in (SUBSET Keys) \ {{}} :
      \E excluded \in SUBSET batch : Seed(batch, excluded)
  \/ \E k \in Keys, success \in BOOLEAN : Settle(k, success)

Spec == Init /\ [][Next]_vars
TypeOK == /\ queue \in [Keys -> States] /\ closed \in BOOLEAN
          /\ sealed \in [Keys -> States] /\ last \in Outcomes
CompletedQueueFrozen == closed => queue = sealed
CompleteHasNoPending == closed => SettledGood(queue)
NoReplayReceipt == last # "replay"
NoMixedRejectionReceipt == last # "mixed-rejected"
NoExclusionOnlyClosure ==
  ~(closed /\ \E k \in Keys : queue[k] = "excluded"
           /\ \A other \in Keys : queue[other] \in {"absent", "excluded"})
NoOrdinaryClosure == ~(closed /\ \E k \in Keys : queue[k] = "complete")
=============================================================================
