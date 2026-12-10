---- MODULE ProjectionDelete ----
EXTENDS TLC
CONSTANT Fault
VARIABLES route, step, opened, finished, applied, confirmed, ackAttempt
v == <<route, step, opened, finished, applied, confirmed, ackAttempt>>
Init ==
  /\ route \in {"tombstone", "missing"}
  /\ step = IF route = "tombstone" /\ Fault # "tombstone-snapshot" THEN "delete" ELSE "begin"
  /\ opened = FALSE /\ finished = FALSE /\ applied = FALSE /\ confirmed = FALSE /\ ackAttempt = FALSE
Fail == /\ step' = "failed"
        /\ UNCHANGED <<route, opened, finished, applied, confirmed, ackAttempt>>
Begin == /\ step' = "read" /\ opened' = TRUE
         /\ UNCHANGED <<route, finished, applied, confirmed, ackAttempt>>
ReadMissing ==
  /\ step' = IF Fault = "delete-before-finish" THEN "delete" ELSE "finish"
  /\ UNCHANGED <<route, opened, finished, applied, confirmed, ackAttempt>>
Finish == /\ step' = "delete" /\ finished' = TRUE
          /\ UNCHANGED <<route, opened, applied, confirmed, ackAttempt>>
Delete ==
  /\ step' \in {"ack", "failed"}
  /\ confirmed' = (step' = "ack")
  /\ IF confirmed' THEN applied' = TRUE ELSE applied' \in BOOLEAN
  /\ UNCHANGED <<route, opened, finished, ackAttempt>>
Ack ==
  /\ step' \in {"ack-returned", "failed"}
  /\ ackAttempt' = TRUE
  /\ UNCHANGED <<route, opened, finished, applied, confirmed>>
Next ==
  CASE step = "begin" -> Begin \/ Fail
    [] step = "read" -> ReadMissing \/ Fail
    [] step = "finish" -> Finish \/ Fail
    [] step = "delete" -> Delete \/ (Fault = "ack-before-delete-receipt" /\ Ack)
    [] step = "ack" -> Ack
    [] OTHER -> UNCHANGED v
Spec == Init /\ [][Next]_v
AckNeedsDeleteReceipt == ackAttempt => confirmed
MissingDeleteNeedsFinish == route = "missing" /\ (step = "delete" \/ applied) => finished
TombstoneBypassesSnapshot == route = "tombstone" => ~opened
NoUncertainDeleteReach == ~(step = "failed" /\ applied /\ ~confirmed /\ ~ackAttempt)
NoMissingAckReach == ~(route = "missing" /\ step = "ack-returned")
NoTombstoneAckReach == ~(route = "tombstone" /\ step = "ack-returned")
====
