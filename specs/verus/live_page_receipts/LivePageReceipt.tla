--------------------------- MODULE LivePageReceipt ---------------------------
EXTENDS Naturals, TLC, Sequences
CONSTANT Early
VARIABLES input, phase, receipt, seen
vars == <<input,phase,receipt,seen>>
Inputs == (0..3) \X (0..1) \X (0..1) \X (0..3) \X (0..1) \X (0..4)
Init == /\ input \in Inputs /\ phase = "Open" /\ receipt = "none" /\ seen = ""
Step(next, result, log) ==
  /\ phase' = next /\ receipt' = result /\ seen' = log /\ UNCHANGED input
Return(result, log) ==
  /\ Step("Terminal", result, log)
  /\ PrintT(<<"RECEIPT",input,result,log>>)
Open ==
  /\ phase = "Open"
  /\ CASE input[1]=0 -> Step("Budget","none","O")
     [] input[1]=1 -> Return("openerr","O")
     [] input[1]=2 -> Return("cancel","O")
     [] OTHER -> Return("cancel","")
BudgetInput ==
  /\ phase="Budget"
  /\ CASE input[2]=1 -> Return("budget","O")
     [] input[3]=1 -> Return("input","O")
     [] OTHER -> Step("Read","none","O")
Read ==
  /\ phase = "Read"
  /\ CASE input[4]=0 -> Step("Encode","none","OR")
     [] input[4]=1 -> Return("readerr","OR")
     [] input[4]=2 -> Return("cancel","OR")
     [] OTHER -> Return("cancel","O")
Encode ==
  /\ phase="Encode"
  /\ CASE input[5]=1 -> Return("output","OR")
     [] Early -> Return("page","OR")
     [] OTHER -> Step("Finish","none","OR")
Finish ==
  /\ phase = "Finish"
  /\ CASE input[6]=0 -> Return("page","ORF")
     [] input[6]=1 -> Return("finisherr","ORF")
     [] input[6]=2 -> Return("cancel","ORF")
     [] input[6]=3 -> Return("cancel","OR")
     [] OTHER -> Return("timeout","ORF")
Next == Open \/ BudgetInput \/ Read \/ Encode \/ Finish
Spec == Init /\ [][Next]_vars
ReceiptRequiresSuccessfulFinish ==
  receipt = "page" => (phase="Terminal" /\ input[6]=0 /\ seen="ORF")
NoSuccessfulReceipt == receipt # "page"
NoFinishTimeout == receipt # "timeout"
NoInFlightCancel == ~(phase="Terminal" /\ receipt="cancel" /\ seen="ORF")
NoBiasedCancel == ~(phase="Terminal" /\ receipt="cancel" /\ seen="OR" /\ input[4]=0 /\ input[6]=3 /\ input[5]=0)
==============================================================================
