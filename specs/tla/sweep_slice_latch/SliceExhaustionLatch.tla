---- MODULE SliceExhaustionLatch ----
EXTENDS Naturals
CONSTANT Sticky
VARIABLES phase, exhausted, everExhausted, time, latePermission
vars == <<phase, exhausted, everExhausted, time, latePermission>>
Workers == {1, 2}

Init ==
    /\ phase = [w \in Workers |-> "Idle"]
    /\ exhausted = FALSE
    /\ everExhausted = FALSE
    /\ time = 0
    /\ latePermission = FALSE

Start(w) ==
    /\ phase[w] = "Idle"
    /\ phase' = [phase EXCEPT ![w] = IF exhausted THEN "Stop" ELSE "Read"]
    /\ UNCHANGED <<exhausted, everExhausted, time, latePermission>>

Tick ==
    /\ time = 0
    /\ time' = 1
    /\ UNCHANGED <<phase, exhausted, everExhausted, latePermission>>

Sample(w) ==
    /\ phase[w] = "Read"
    /\ phase' = [phase EXCEPT ![w] = IF time = 0 THEN "Before" ELSE "After"]
    /\ UNCHANGED <<exhausted, everExhausted, time, latePermission>>

Publish(w) ==
    /\ phase[w] \in {"Before", "After"}
    /\ (LET expired == phase[w] = "After" IN
       /\ exhausted' = (expired \/ (Sticky /\ exhausted))
       /\ everExhausted' = (everExhausted \/ expired)
       /\ phase' = [phase EXCEPT ![w] = IF expired THEN "Stop" ELSE "Allow"]
       /\ latePermission' = (latePermission \/ (~expired /\ everExhausted)))
    /\ UNCHANGED time

Next == Tick \/ \E w \in Workers : Start(w) \/ Sample(w) \/ Publish(w)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in [Workers -> {"Idle", "Stop", "Read", "Before", "After", "Allow"}]
    /\ exhausted \in BOOLEAN /\ everExhausted \in BOOLEAN /\ latePermission \in BOOLEAN
    /\ time \in 0..1

NoReset == everExhausted => exhausted
NoLatePermission == ~latePermission
====
