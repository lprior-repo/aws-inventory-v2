---- MODULE SliceCancellation ----
EXTENDS Naturals
CONSTANT CheckCancellation, RecheckCancel
VARIABLES p, cancelled, expired, latched, sampleCount, stoppedByCancel, lateAllow
vars == <<p, cancelled, expired, latched, sampleCount, stoppedByCancel, lateAllow>>
W == {1,2}
Init ==
 /\ p = [w \in W |-> "Idle"]
 /\ cancelled = FALSE /\ expired = FALSE /\ latched = FALSE
 /\ sampleCount = [w \in W |-> 0] /\ stoppedByCancel = {} /\ lateAllow = FALSE
Read(w) ==
 /\ p[w] = "Idle"
 /\ p' = [p EXCEPT ![w] = IF latched THEN "Stop" ELSE "Check"]
 /\ UNCHANGED <<cancelled,expired,latched,sampleCount,stoppedByCancel,lateAllow>>
Check(w) ==
 /\ p[w] = "Check"
 /\ p' = [p EXCEPT ![w] = IF CheckCancellation /\ cancelled THEN "Stop" ELSE "Sample"]
 /\ stoppedByCancel' = IF cancelled THEN stoppedByCancel \cup {w} ELSE stoppedByCancel
 /\ UNCHANGED <<cancelled,expired,latched,sampleCount,lateAllow>>
Sample(w) ==
 /\ p[w] = "Sample"
 /\ p' = [p EXCEPT ![w] = IF expired THEN "Publish"
                          ELSE IF RecheckCancel /\ cancelled THEN "Stop"
                          ELSE "Allow"]
 /\ sampleCount' = [sampleCount EXCEPT ![w] = @ + 1]
 /\ lateAllow' = (lateAllow \/ (cancelled /\ p'[w] = "Allow"))
 /\ UNCHANGED <<cancelled,expired,latched,stoppedByCancel>>
Publish(w) ==
 /\ p[w] = "Publish"
 /\ p' = [p EXCEPT ![w] = "Stop"]
 /\ latched' = TRUE
 /\ UNCHANGED <<cancelled,expired,sampleCount,stoppedByCancel,lateAllow>>
Cancel ==
 /\ ~cancelled /\ cancelled' = TRUE
 /\ UNCHANGED <<p,expired,latched,sampleCount,stoppedByCancel,lateAllow>>
Tick ==
 /\ ~expired /\ expired' = TRUE
 /\ UNCHANGED <<p,cancelled,latched,sampleCount,stoppedByCancel,lateAllow>>
Next == Cancel \/ Tick \/ \E w \in W : Read(w) \/ Check(w) \/ Sample(w) \/ Publish(w)
Spec == Init /\ [][Next]_vars
CancellationSkipsSample == \A w \in stoppedByCancel : sampleCount[w] = 0
LocalProjection ==
  /\ \A w \in stoppedByCancel : sampleCount[w] = 0 /\ p[w] = "Stop"
  /\ \A w \in W : p[w] \in {"Idle", "Check", "Sample"} => sampleCount[w] = 0
NoLateAllow == ~lateAllow
====
