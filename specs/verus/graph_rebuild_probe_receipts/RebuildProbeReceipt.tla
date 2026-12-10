----------------------- MODULE RebuildProbeReceipt -----------------------
EXTENDS Naturals, TLC
CONSTANT Fault
VARIABLES full, kind, phase, calls, probes, attempts, rows, result
vars == <<full,kind,phase,calls,probes,attempts,rows,result>>
Init == /\ full \in 0..2
        /\ kind \in (IF full < 2 THEN 0..3 ELSE 0..2)
        /\ phase="fetch" /\ calls=0 /\ probes=0
        /\ attempts=0 /\ rows=0 /\ result=4
Full == /\ phase="fetch" /\ calls<full
        /\ calls'=calls+1 /\ attempts'=attempts+1 /\ rows'=rows+2
        /\ UNCHANGED <<full,kind,phase,probes,result>>
OrdinaryTail == /\ phase="fetch" /\ calls=full /\ full<2
               /\ calls'=calls+1 /\ attempts'=attempts+(IF kind=2 THEN 0 ELSE 1)
               /\ rows'=rows+(IF kind=1 THEN 1 ELSE 0)
               /\ phase'="terminal" /\ result'=(IF kind<2 THEN 0 ELSE kind)
               /\ UNCHANGED <<full,kind,probes>>
Cap == /\ phase="fetch" /\ calls=full /\ full=2
       /\ IF Fault="skip-probe"
             THEN /\ phase'="terminal" /\ result'=0 /\ UNCHANGED <<calls,probes>>
             ELSE /\ phase'="probe" /\ calls'=calls+1 /\ probes'=1 /\ UNCHANGED result
       /\ UNCHANGED <<full,kind,attempts,rows>>
ProbeTail == /\ phase="probe" /\ phase'="terminal"
             /\ result'=(IF Fault="swallow-error" /\ kind=2 THEN 0 ELSE kind)
             /\ rows'=rows+(IF Fault="project-probe" /\ kind=1 THEN 1 ELSE 0)
             /\ UNCHANGED <<full,kind,calls,probes,attempts>>
Done == /\ phase="terminal" /\ UNCHANGED vars
Next == Full \/ OrdinaryTail \/ Cap \/ ProbeTail \/ Done
Spec == Init /\ [][Next]_vars
ExactDecision == phase="terminal" =>
    /\ calls=full+1 /\ probes=(IF full=2 THEN 1 ELSE 0)
    /\ attempts=full+(IF full<2 /\ kind#2 THEN 1 ELSE 0)
    /\ rows=2*full+(IF full<2 /\ kind=1 THEN 1 ELSE 0)
    /\ result=(IF full<2 /\ kind<2 THEN 0 ELSE kind)
Receipt == IF phase="terminal"
           THEN PrintT(<<"REBUILD_PROBE", full,kind,calls,probes,attempts,rows,result>>)
           ELSE TRUE
=============================================================================
