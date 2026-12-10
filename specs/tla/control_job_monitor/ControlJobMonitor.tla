---- MODULE ControlJobMonitor ----
EXTENDS Naturals, TLC
CONSTANT Mutation
VARIABLES scenario, phase, polls, aborted, cancelled, failed
vars == <<scenario, phase, polls, aborted, cancelled, failed>>

Cases == 0..7
InitiallyDone(s) == s \in {0, 1}
InitiallyAborted(s) == s \in {0, 2}
LateDone(s) == s \in 4..7
QueryCancels(s) == s \in {3, 5}
QueryError(s) == CASE s = 6 -> 1 [] s = 7 -> 2 [] OTHER -> 0

Init ==
    /\ scenario \in Cases
    /\ phase = "Select"
    /\ polls = 0
    /\ aborted = InitiallyAborted(scenario)
    /\ cancelled = FALSE
    /\ failed = 0

Finish(a,c,e) ==
    /\ phase' = "Done"
    /\ aborted' = a
    /\ cancelled' = c
    /\ failed' = e
    /\ UNCHANGED <<scenario,polls>>

Select ==
    /\ phase = "Select"
    /\ IF InitiallyDone(scenario) /\ ~(Mutation = "AbortFirst" /\ aborted)
          THEN Finish(aborted,FALSE,0)
          ELSE IF aborted THEN Finish(TRUE,TRUE,0)
          ELSE /\ phase' = "Poll"
               /\ polls' = 1
               /\ UNCHANGED <<scenario,aborted,cancelled,failed>>

Query ==
    /\ phase = "Poll"
    /\ IF Mutation = "InterruptQuery" /\ LateDone(scenario)
          THEN Finish(FALSE,FALSE,0)
          ELSE IF QueryError(scenario) # 0 THEN Finish(TRUE,TRUE,QueryError(scenario))
          ELSE IF QueryCancels(scenario) THEN Finish(FALSE,TRUE,0)
          ELSE /\ phase' = "Reselect"
               /\ UNCHANGED <<scenario,polls,aborted,cancelled,failed>>

Reselect == phase = "Reselect" /\ LateDone(scenario) /\ Finish(FALSE,FALSE,0)
Bit(x) == IF x THEN 1 ELSE 0
Receipt == <<scenario,polls,Bit(aborted),Bit(cancelled),failed>>
Emit == phase = "Done" /\ PrintT(Receipt) /\ UNCHANGED vars
Next == Select \/ Query \/ Reselect \/ Emit
Spec == Init /\ [][Next]_vars

DoneWins == phase = "Done" /\ scenario = 0 => ~cancelled /\ polls = 0
PollSettles == phase = "Done" /\ scenario \in 5..7 => cancelled /\ (failed = QueryError(scenario))
====
