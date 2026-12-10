--------------------- MODULE ShapeRelationReceipt ---------------------
EXTENDS Naturals, Sequences, FiniteSets, TLC
CONSTANT Mutant
VARIABLES kind, links, bads, stage, receipt
vars == <<kind, links, bads, stage, receipt>>
Kinds == {"list", "map", "other"}
Links == {0,1,2,3}
Slots == 1..3
Refs == <<"element", "key", "value">>
Wires == <<"wireelement", "wirekey", "wirevalue">>
Bits == <<1,2,4>>
ExpectedPresent(k) ==
  CASE k = "list" -> {1} [] k = "map" -> {2,3} [] OTHER -> {}
ActualPresent == {j \in Slots: links[j] = 1}
Mismatch == ActualPresent # ExpectedPresent(kind)
BadLinks == {j \in Slots: links[j] \in {2,3}}
LinkFault(j) == IF links[j] = 2 THEN Refs[j] ELSE "ref"
Witness(seq) == CHOOSE j \in seq: \A i \in seq: j <= i
Oracle ==
  IF BadLinks # {} THEN LinkFault(Witness(BadLinks))
  ELSE IF bads # {} THEN Wires[Witness(bads)]
  ELSE IF Mismatch THEN "ref" ELSE "ok"
Init ==
 /\ kind \in Kinds
 /\ links \in [Slots -> Links]
 /\ bads \in SUBSET Slots
 /\ stage = 1
 /\ receipt = "pending"
Emit(r) ==
 /\ receipt' = r
 /\ stage' = 8
 /\ UNCHANGED <<kind, links, bads>>
Advance ==
 /\ stage' = stage + 1
 /\ UNCHANGED <<kind, links, bads, receipt>>
Next ==
  CASE stage = 8 -> UNCHANGED vars
  [] stage = 1 /\ Mutant = "earlypresence" /\ Mismatch -> Emit("ref")
  [] stage = 1 /\ Mutant = "earlywire" /\ bads # {} -> Emit(Wires[Witness(bads)])
  [] stage \in Slots -> IF stage \in BadLinks THEN Emit(LinkFault(stage)) ELSE Advance
  [] stage \in 4..6 -> IF (stage - 3) \in bads THEN Emit(Wires[stage - 3]) ELSE Advance
  [] stage = 7 -> Emit(IF Mismatch THEN "ref" ELSE "ok")
TypeOK ==
 /\ kind \in Kinds
 /\ links \in [Slots -> Links]
 /\ bads \in SUBSET Slots
 /\ stage \in 1..8
 /\ receipt \in {"pending", "ok", "ref"} \cup {Refs[j]: j \in Slots} \cup {Wires[j]: j \in Slots}
ExactReceipt == stage # 8 \/ receipt = Oracle
Show ==
 IF stage = 8 THEN
  PrintT(<<kind, links[1], links[2], links[3],
    (IF 1 \in bads THEN 1 ELSE 0) +
    (IF 2 \in bads THEN 2 ELSE 0) +
    (IF 3 \in bads THEN 4 ELSE 0), receipt>>)
 ELSE TRUE
======================================================================
