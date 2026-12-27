--------------------------- MODULE MonitorJoin ---------------------------
EXTENDS Naturals, Sequences, TLC
CONSTANT EarlyReturn
VARIABLES input, joined, result, done
vars == <<input, joined, result, done>>
Events == 0..3
Inputs == {<<>>} \cup {<<a>>: a \in Events}
          \cup {<<a,b>>: a,b \in Events}
          \cup {<<a,b,c>>: a,b,c \in Events}
Init == /\ input \in Inputs /\ joined = 0 /\ result = 0 /\ done = FALSE
Step ==
    /\ ~done
    /\ joined < Len(input)
    /\ LET event == input[joined + 1] IN
        /\ joined' = joined + 1
        /\ result' = IF event = 0 \/ result # 0 THEN result ELSE event
        /\ done' = (EarlyReturn /\ event # 0)
    /\ UNCHANGED input
Finish ==
    /\ ~done /\ joined = Len(input)
    /\ PrintT(<<Len(input), IF Len(input) >= 1 THEN input[1] ELSE 0,
                 IF Len(input) >= 2 THEN input[2] ELSE 0,
                 IF Len(input) >= 3 THEN input[3] ELSE 0, result, joined>>)
    /\ done' = TRUE
    /\ UNCHANGED <<input, joined, result>>
Next == Step \/ Finish
Spec == Init /\ [][Next]_vars
Positions == {i \in 1..joined: input[i] # 0}
FirstError == IF Positions = {} THEN 0
              ELSE CHOOSE i \in Events: \E p \in Positions:
                           /\ input[p] = i /\ \A j \in Positions: p <= j
FirstObserved == result = FirstError
DrainAll == done => joined = Len(input)
=============================================================================
