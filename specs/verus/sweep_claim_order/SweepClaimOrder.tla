---- MODULE SweepClaimOrder ----
EXTENDS Naturals, Sequences, TLC
CONSTANT Fault
VARIABLES phase,input,owned,freeAfterReply,free,started,offered
vars == <<phase,input,owned,freeAfterReply,free,started,offered>>
Payloads == {<<1>>,<<2>>,<<1,1>>,<<1,2>>,<<2,1>>,<<2,2>>}
Code(s) == CASE Len(s)=0 -> 0 [] Len(s)=1 -> s[1] [] OTHER -> 10*s[1]+s[2]
Init ==
 /\ phase="errorAlreadyRecorded"
 /\ input \in Payloads
 /\ owned = <<>> /\ freeAfterReply=0 /\ free=0
 /\ started=0 /\ offered= <<>>
Admit ==
 /\ phase="errorAlreadyRecorded"
 /\ phase'="reply"
 /\ owned'=input
 /\ freeAfterReply'=2-Len(input)
 /\ free'=freeAfterReply'
 /\ UNCHANGED <<input,started,offered>>
Discard ==
 /\ phase="reply"
 /\ phase'="discarded" /\ free'=2
 /\ started'=IF Fault="start" THEN Len(input) ELSE started
 /\ UNCHANGED <<input,owned,freeAfterReply,offered>>
Take ==
 /\ phase="discarded"
 /\ phase'="taken"
 /\ offered'=CASE Fault="order" /\ owned = <<2,1>> -> <<1,2>>
                [] Fault="collapse" /\ owned \in {<<1,1>>,<<2,2>>} -> <<owned[1]>>
                [] OTHER -> owned
 /\ owned'= <<>>
 /\ UNCHANGED <<input,freeAfterReply,free,started>>
 /\ PrintT(<<Code(input),Code(offered'),freeAfterReply,free,started,1>>)
Next == Admit \/ Discard \/ Take \/ (phase="taken" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
Receipt == phase="taken" => offered=input /\ owned = <<>> /\ free=2
                           /\ freeAfterReply=2-Len(input) /\ started=0
====
