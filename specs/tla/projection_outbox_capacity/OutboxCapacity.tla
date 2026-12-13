---- MODULE OutboxCapacity ----
EXTENDS Naturals, FiniteSets
CONSTANTS Keys, Cap, Limit, Mode
VARIABLES pending, staged, promote, deltas, persisted, rebuild, revision,
          receipt, commits, steps, accounted, mismatch
vars == <<pending, staged, promote, deltas, persisted, rebuild, revision,
          receipt, commits, steps, accounted, mismatch>>
Init ==
  /\ pending = {} /\ staged = [k \in Keys |-> FALSE] /\ promote = FALSE
  /\ deltas = {} /\ persisted = staged /\ rebuild = FALSE /\ revision = 0
  /\ receipt = 0 /\ commits = 0 /\ steps = 0 /\ accounted = 0
  /\ mismatch = FALSE
Stage(k, deleted) ==
  /\ steps < Limit /\ commits < 3 /\ ~promote
  /\ staged' = [staged EXCEPT ![k] = deleted]
  /\ IF k \notin pending /\ Cardinality(pending) >= Cap
     THEN /\ promote' = TRUE /\ pending' = {}
     ELSE /\ promote' = FALSE /\ pending' = pending \cup {k}
  /\ steps' = steps + 1
  /\ UNCHANGED <<deltas, persisted, rebuild, revision, receipt, commits,
                 accounted, mismatch>>
Commit ==
  /\ commits < 3 /\ (pending # {} \/ promote)
  /\ IF promote \/ rebuild \/
        (IF Mode = "DoubleCount" THEN Cardinality(deltas) + Cardinality(pending) > Cap
         ELSE IF Mode = "ExactCap" THEN Cardinality(deltas) + Cardinality(pending \ deltas) >= Cap
         ELSE Cardinality(deltas) + Cardinality(pending \ deltas) > Cap)
     THEN /\ rebuild' = TRUE /\ deltas' = {} /\ revision' = revision + 1
          /\ persisted' = persisted /\ accounted' = 1
     ELSE /\ rebuild' = FALSE /\ deltas' = deltas \cup pending
          /\ persisted' = [k \in Keys |-> IF k \in pending THEN staged[k] ELSE persisted[k]]
          /\ accounted' = Cardinality(deltas \cup pending)
          /\ revision' = revision
  /\ mismatch' = (mismatch \/
       (rebuild' # (promote \/ rebuild \/ Cardinality(deltas \cup pending) > Cap)))
  /\ pending' = {} /\ promote' = FALSE /\ commits' = commits + 1
  /\ UNCHANGED <<staged, receipt, steps>>
Rollback ==
  /\ (pending # {} \/ promote)
  /\ pending' = {} /\ promote' = FALSE
  /\ UNCHANGED <<staged, deltas, persisted, rebuild, revision, receipt,
                 commits, steps, accounted, mismatch>>
Drain ==
  /\ rebuild /\ receipt = 0 /\ receipt' = revision
  /\ UNCHANGED <<pending, staged, promote, deltas, persisted, rebuild,
                 revision, commits, steps, accounted, mismatch>>
Ack ==
  /\ receipt > 0
  /\ rebuild' = IF rebuild /\ (receipt = revision \/ Mode = "StaleAck") THEN FALSE ELSE rebuild
  /\ mismatch' = (mismatch \/ (rebuild /\ receipt # revision /\ ~rebuild'))
  /\ accounted' = IF rebuild /\ (receipt = revision \/ Mode = "StaleAck")
                    THEN 0 ELSE accounted
  /\ receipt' = 0
  /\ UNCHANGED <<pending, staged, promote, deltas, persisted, revision,
                 commits, steps>>
Next == (\E k \in Keys, b \in BOOLEAN: Stage(k, b)) \/ Commit \/ Rollback \/ Drain \/ Ack
Spec == Init /\ [][Next]_vars
Bound == Cardinality(pending) <= Cap /\ Cardinality(deltas) <= Cap /\ (rebuild => deltas = {})
ExactCount == accounted = (IF rebuild THEN 1 ELSE Cardinality(deltas))
ExactDecisionAndAck == ~mismatch
NoRotatedReceipt == ~(rebuild /\ receipt > 0 /\ receipt < revision)
NoLocalPromotion == ~promote
NoExactCap == Cardinality(deltas) # Cap
====
