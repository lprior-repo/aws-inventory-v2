---- MODULE ChildBudgetReceipt ----
EXTENDS Integers, TLC
CONSTANT Strict
VARIABLES a, b, first, second, pc

Cap == 33554432
Inputs == 0..5
\* Index 5 represents usize::MAX. Because used never exceeds Cap,
\* overflow or above-Cap rejection have identical outward receipts.
Charge(i) == CASE i = 0 -> 0 [] i = 1 -> 1 [] i = 2 -> Cap-1
                  [] i = 3 -> Cap [] OTHER -> Cap+1
Pass(u, i) == u + Charge(i) <= Cap
Decide(u, i) ==
  IF IF Strict THEN u + Charge(i) < Cap ELSE Pass(u, i)
  THEN <<u + Charge(i), 1>> ELSE <<u, 0>>
Init == /\ a \in Inputs /\ b \in Inputs
        /\ first = <<0, 0>> /\ second = <<0, 0>> /\ pc = 0
Start == /\ pc = 0 /\ first' = Decide(0,a) /\ pc' = 1
         /\ UNCHANGED <<a,b,second>>
Finish ==
  LET out == Decide(first[1], b) IN
  /\ pc = 1 /\ second' = out /\ pc' = 2
  /\ PrintT(<<"child-budget", a,b,first[1],first[2],out[1],out[2]>>)
  /\ UNCHANGED <<a,b,first>>
Done == /\ pc = 2 /\ UNCHANGED <<a,b,first,second,pc>>
Next == Start \/ Finish \/ Done
Exact ==
  /\ pc >= 1 => (first[2] = IF Pass(0,a) THEN 1 ELSE 0)
  /\ pc = 2 => /\ second[2] = IF Pass(first[1],b) THEN 1 ELSE 0
               /\ second[1] = IF Pass(first[1],b)
                              THEN first[1]+Charge(b) ELSE first[1]
====
