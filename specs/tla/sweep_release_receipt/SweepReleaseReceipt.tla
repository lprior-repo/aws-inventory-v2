---- MODULE SweepReleaseReceipt ----
EXTENDS Naturals
CONSTANTS Fault, ProductionCaller
Errors == {"Error1", "Error2"}
ReleaseResult == {"Ok", "Stale"} \cup Errors
WorkResult == {"Ok", "Cancelled", "WorkError", "DrainTimeout"}
VARIABLES phase, cancelled, work, oracle, attempts, first, output
vars == <<phase, cancelled, work, oracle, attempts, first, output>>
Init == /\ phase = "Draining" /\ cancelled = FALSE /\ work = "Ok"
        /\ oracle \in [1..2 -> ReleaseResult] /\ attempts = 0
        /\ first = "Ok" /\ output = "None"
Drain == /\ phase = "Draining"
         /\ \E c \in BOOLEAN, r \in WorkResult:
            /\ r = "DrainTimeout" => c
            /\ (ProductionCaller /\ Fault # "DroppedCallerCancel" /\ r # "Ok") => c
            /\ cancelled' = c /\ work' = r
            /\ phase' = IF c THEN "Releasing" ELSE "Done"
            /\ output' = IF c THEN "None" ELSE r
         /\ UNCHANGED <<oracle, attempts, first>>
Release == /\ phase = "Releasing" /\ attempts < 2
           /\ attempts' = attempts + 1
           /\ first' = LET r == oracle[attempts + 1] IN
                IF r \in Errors /\ (first = "Ok" \/ Fault = "SwapFirst")
                THEN r ELSE first
           /\ UNCHANGED <<phase, cancelled, work, oracle, output>>
Timeout == /\ phase = "Releasing" /\ attempts < 2
           /\ phase' = "Done"
           /\ output' = IF Fault = "PriorErrorBeatsTimeout" /\ first \in Errors
                          THEN first ELSE "ReleaseTimeout"
           /\ UNCHANGED <<cancelled, work, oracle, attempts, first>>
AfterWork == IF work \in {"Ok", "Cancelled"} THEN "Cancelled" ELSE work
Finish == /\ phase = "Releasing"
          /\ attempts = 2 \/ (Fault = "StopOnError" /\ first \in Errors)
          /\ phase' = "Done"
          /\ output' = IF first \in Errors /\ Fault # "DropReleaseError" THEN first
                       ELSE IF Fault = "EraseWorkError" THEN "Cancelled" ELSE AfterWork
          /\ UNCHANGED <<cancelled, work, oracle, attempts, first>>
Next == Drain \/ Release \/ Timeout \/ Finish
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"Draining", "Releasing", "Done"} /\ cancelled \in BOOLEAN
          /\ work \in WorkResult /\ oracle \in [1..2 -> ReleaseResult] /\ attempts \in 0..2
          /\ first \in {"Ok"} \cup Errors
          /\ output \in WorkResult \cup Errors \cup {"None", "ReleaseTimeout"}
ReceiptExact == phase = "Done" =>
  IF ~cancelled THEN attempts = 0 /\ output = work
  ELSE IF output = "ReleaseTimeout" THEN attempts < 2
       ELSE /\ attempts = 2
            /\ output = IF oracle[1] \in Errors THEN oracle[1]
                         ELSE IF oracle[2] \in Errors THEN oracle[2] ELSE AfterWork
CallerCancelsOnError == (ProductionCaller /\ phase # "Draining" /\ work # "Ok") => cancelled
NoLaterAfterError == ~(phase = "Done" /\ cancelled /\ attempts = 2
                      /\ oracle[1] = "Error1" /\ oracle[2] = "Ok" /\ output = "Error1")
====
