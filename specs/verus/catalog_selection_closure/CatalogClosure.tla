---- MODULE CatalogClosure ----
EXTENDS Naturals, FiniteSets, TLC
CONSTANT Fault
Nodes == 0..7
VARIABLES mask, selected, settled
vars == <<mask, selected, settled>>
Power == <<1,2,4,8,16,32,64,128>>
Bit(i,n) == (i \div Power[n+1]) % 2 = 1
Roots(i) == { n \in {0,1,2,6} : IF n = 6 THEN Bit(i,3) ELSE Bit(i,n) }
Edges == {<<0,1>>,<<1,2>>,<<2,3>>,<<3,4>>,<<3,5>>,<<6,7>>}
ChosenEdges ==
    CASE Fault = "reverse" -> {<<e[2],e[1]>> : e \in Edges}
      [] Fault = "branch"  -> Edges \ {<<1,2>>}
      [] Fault = "tag"     -> Edges \ {<<2,3>>}
      [] OTHER            -> Edges
Init == /\ mask \in 0..15
        /\ selected = Roots(mask) \cup (IF Fault = "bootstrap" THEN {6} ELSE {})
        /\ settled = FALSE
Frontier == { n \in Nodes \ selected :
    \E c \in selected : <<c,n>> \in ChosenEdges }
Output == IF mask = 0 THEN Nodes ELSE selected \cup {6}
Add == /\ ~settled
       /\ mask # 0
       /\ \E p \in Frontier : selected' = selected \cup {p}
       /\ UNCHANGED <<mask,settled>>
TailMask(s) ==
 (IF 1 \in s THEN 2 ELSE 0) +(IF 2 \in s THEN 4 ELSE 0) +
 (IF 3 \in s THEN 8 ELSE 0) +(IF 4 \in s THEN 16 ELSE 0) +
 (IF 5 \in s THEN 32 ELSE 0) +(IF 6 \in s THEN 64 ELSE 0) +
 (IF 7 \in s THEN 128 ELSE 0)
SetMask(s) == IF 0 \in s THEN 1+TailMask(s) ELSE TailMask(s)
Done == /\ ~settled
        /\ mask = 0 \/ Frontier = {}
        /\ settled' = TRUE
        /\ UNCHANGED <<mask,selected>>
        /\ PrintT(<<"CATALOG",mask,SetMask(Output)>>)
Expected(i) == IF i=0 THEN Nodes ELSE
    {6} \cup (IF Bit(i,0) THEN 0..5 ELSE {}) \cup
    (IF Bit(i,1) THEN 1..5 ELSE {}) \cup
    (IF Bit(i,2) THEN 2..5 ELSE {}) \cup
    (IF Bit(i,3) THEN {7} ELSE {})
Next == Add \/ Done \/ (settled /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
Parity == settled => Output = Expected(mask)
====
