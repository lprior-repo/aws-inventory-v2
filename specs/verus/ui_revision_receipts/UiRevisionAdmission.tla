---------------------- MODULE UiRevisionAdmission ----------------------
EXTENDS Naturals, TLC
CONSTANTS MaxRev, Saturate, BothOnExpand
VARIABLES serial, page, graph
vars == <<serial, page, graph>>
Kinds == {"refresh", "expand", "invalidate"}
Init == serial = 0 /\ page = 0 /\ graph = 0
Receipt(k, s, p, g) ==
    IF s = MaxRev
      THEN IF Saturate THEN <<1,s,IF k="refresh" THEN s ELSE p,g>> ELSE <<0,s,p,g>>
      ELSE <<1,s+1,IF k="refresh" \/ BothOnExpand THEN s+1 ELSE p,s+1>>
Expected(k, s, p, g) ==
    IF s = MaxRev THEN <<0,s,p,g>>
    ELSE IF k = "refresh" THEN <<1,s+1,s+1,s+1>> ELSE <<1,s+1,p,s+1>>
Step(k) == LET r == Receipt(k,serial,page,graph) IN
    /\ serial' = r[2]
    /\ page' = r[3]
    /\ graph' = r[4]
    /\ PrintT(<<k,serial,page,graph,r[1],r[2],r[3],r[4]>>)
Next == \E k \in Kinds: Step(k)
Parity == \A k \in Kinds: Receipt(k,serial,page,graph) = Expected(k,serial,page,graph)
ReachExhaustedWithDifferentPage == ~(serial = MaxRev /\ page < graph)
======================================================================
