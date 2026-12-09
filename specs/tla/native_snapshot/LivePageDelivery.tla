--------------------------- MODULE LivePageDelivery ---------------------------
CONSTANT PublishOnEncode
ASSUME PublishOnEncode \in BOOLEAN
VARIABLES phase, result, finished
vars == <<phase, result, finished>>
Init == /\ phase = "Open" /\ result = "none" /\ finished = FALSE
ReadStarted ==
  /\ phase = "Open" /\ phase' = "Read"
  /\ UNCHANGED <<result, finished>>
Encoded ==
  /\ phase = "Read" /\ phase' = "PendingFinish"
  /\ result' = IF PublishOnEncode THEN "page" ELSE "none"
  /\ UNCHANGED finished
BeginFinish ==
  /\ phase = "PendingFinish" /\ phase' = "Finishing"
  /\ UNCHANGED <<result, finished>>
FinishOK ==
  /\ phase = "Finishing" /\ phase' = "Terminal"
  /\ result' = "page" /\ finished' = TRUE
Fail(kind) ==
  /\ phase \in {"Open", "Read", "PendingFinish", "Finishing"}
  /\ IF phase = "PendingFinish" THEN kind = "cancelled"
     ELSE kind \in {"error", "cancelled", "timeout"}
  /\ phase' = "Terminal" /\ result' = kind
  /\ UNCHANGED finished
Next == ReadStarted \/ Encoded \/ BeginFinish \/ FinishOK
        \/ \E kind \in {"error", "cancelled", "timeout"}: Fail(kind)
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"Open", "Read", "PendingFinish", "Finishing", "Terminal"}
          /\ result \in {"none", "page", "error", "cancelled", "timeout"}
          /\ finished \in BOOLEAN
ReceiptRequiresFinish == (result = "page") => (finished /\ phase = "Terminal")
SuccessfulFinishReturnsPage == finished => (result = "page" /\ phase = "Terminal")
TerminalNotReusable == [][phase = "Terminal" => UNCHANGED vars]_vars
NoSuccessfulReceipt == result # "page"
==============================================================================
