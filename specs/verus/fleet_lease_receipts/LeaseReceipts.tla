---- MODULE LeaseReceipts ----
EXTENDS Naturals, TLC
CONSTANT Fault
VARIABLES action, phase, a, o, e, c, cached, receipt
Base == <<action,phase,a,o,e,c,cached>>
vars == <<action,phase,a,o,e,c,cached,receipt>>
\* 0 = absent, 1 = zero sentinel, 2 = expired, 3 = equal, 4 = short live, 5 = long live.
Until == CASE phase \in {0,1} -> 0 [] phase=2 -> 69999 [] phase=3 -> 70000 [] phase=4 -> 70001 [] OTHER -> 110000
Identity == phase # 0 /\ a /\ o /\ e /\ c
ActualIdentity == phase # 0 /\ a /\ o /\ e /\ (c \/ Fault="ignore-contract")
\* Code 0 reject, 1 release-no-write, 2 release-write, 3 renew-write.
Expected == IF ~Identity THEN <<0,Until>>
            ELSE IF action=0 THEN IF Until=0 THEN <<1,0>> ELSE <<2,0>>
            ELSE IF Until<=70000 THEN <<0,Until>> ELSE <<3,IF Until>=100000 THEN Until ELSE 100000>>
Actual == IF ~ActualIdentity THEN <<0,Until>>
          ELSE IF action=0 THEN
             IF Fault="release-needs-live" /\ Until<=70000 THEN <<0,Until>>
             ELSE IF Until=0 /\ Fault#"zero-rewrites" THEN <<1,0>> ELSE <<2,0>>
          ELSE IF (IF Fault="cached-deadline" THEN cached ELSE Until)<=70000 THEN <<0,Until>>
          ELSE <<3,IF Until>=100000 /\ Fault#"renew-shortens" THEN Until ELSE 100000>>
Init == /\ action \in 0..1 /\ phase \in 0..5 /\ a \in BOOLEAN /\ o \in BOOLEAN
        /\ e \in BOOLEAN /\ c \in BOOLEAN /\ cached \in {69999,110001} /\ receipt = << >>
Next == /\ receipt = << >> /\ receipt'=Actual /\ UNCHANGED Base
        /\ PrintT(<<action,phase,a,o,e,c,cached,receipt'[1],receipt'[2]>>)
Spec == Init /\ [][Next]_vars
Parity == receipt = << >> \/ receipt=Expected
====
