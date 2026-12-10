---- MODULE FinishReceipt ----
EXTENDS TLC
CONSTANT DropSecondary
VARIABLES result, cleanup, receipt
Kinds == {"ok", "invalid", "io"}
Expected(r, c) ==
  CASE r = "ok" /\ c = "ok" -> <<"value", "payload">>
    [] r = "ok" /\ c = "invalid" -> <<"invalid", "cleanup">>
    [] r = "ok" /\ c = "io" -> <<"io", "cleanup">>
    [] r = "invalid" /\ c = "ok" -> <<"invalid", "operation">>
    [] r = "io" /\ c = "ok" -> <<"io", "operation">>
    [] OTHER -> <<"invalid", "operation; cleanup failed: cleanup">>
Decide(r, c) ==
  IF r = "ok"
  THEN IF c = "ok" THEN <<"value", "payload">> ELSE <<c, "cleanup">>
  ELSE IF c = "ok" \/ DropSecondary THEN <<r, "operation">>
       ELSE <<"invalid", "operation; cleanup failed: cleanup">>
Init == /\ result \in Kinds /\ cleanup \in Kinds /\ receipt = <<>>
Finish ==
  /\ receipt = <<>> /\ receipt' = Decide(result, cleanup)
  /\ PrintT(<<"finish-receipt", result, cleanup, receipt'[1], receipt'[2]>>)
  /\ UNCHANGED <<result, cleanup>>
Done == /\ receipt # <<>> /\ UNCHANGED <<result, cleanup, receipt>>
Next == Finish \/ Done
Exact == receipt = <<>> \/ receipt = Expected(result, cleanup)
====
