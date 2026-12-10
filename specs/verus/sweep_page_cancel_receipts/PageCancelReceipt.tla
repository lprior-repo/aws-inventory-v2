---- MODULE PageCancelReceipt ----
EXTENDS Naturals, TLC
CONSTANT Fault
VARIABLES reply, output, requeued, done
vars == <<reply, output, requeued, done>>
Init == /\ reply \in 0..3 /\ output = 0 /\ requeued = FALSE /\ done = FALSE
Settle ==
  /\ done = FALSE
  /\ output' = IF reply >= 2 /\ Fault # "DropHard" THEN reply ELSE 1
  /\ requeued' = ((reply = 0) \/ (Fault = "RequeueStale" /\ reply = 1))
  /\ done' = TRUE
  /\ PrintT(<<reply,output',IF requeued' THEN 1 ELSE 0>>)
  /\ UNCHANGED reply
Spec == Init /\ [][Settle]_vars
Receipt == done => /\ (reply < 2 => output = 1)
                   /\ (reply >= 2 => output = reply)
                   /\ (requeued <=> (reply = 0))
====
