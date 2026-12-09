---- MODULE SeedStepPublication ----
EXTENDS FiniteSets, Naturals
CONSTANTS Reporting, Fault
Steps == 1..3
MaxAttempts == 2
Deps(i) == IF i = 3 THEN {2} ELSE {}
VARIABLES phase, status, tries, keys, effects
vars == <<phase, status, tries, keys, effects>>
Terminal == {"accepted", "rejected", "skipped"}
Init ==
  /\ phase = "preflight"
  /\ status = [i \in Steps |-> "pending"]
  /\ tries = [i \in Steps |-> 0]
  /\ keys = [i \in Steps |-> 0]
  /\ effects = {}
Preflight ==
  /\ phase = "preflight"
  /\ phase' \in {"identify", "failed"}
  /\ UNCHANGED <<status, tries, keys, effects>>
Identify ==
  /\ phase = "identify"
  /\ phase' \in {"first", "failed"}
  /\ UNCHANGED <<status, tries, keys, effects>>
Batch ==
  IF phase = "first" THEN (IF Reporting THEN {1,2} ELSE {1})
  ELSE IF phase = "second" THEN {2}
  ELSE IF phase = "third" THEN {3}
  ELSE {}
Prereqs(i) == \A j \in Deps(i) : status[j] = "accepted"
Start(i) ==
  /\ i \in Batch
  /\ status[i] = "pending"
  /\ Prereqs(i) \/ Fault = "bypassDeps"
  /\ status' = [status EXCEPT ![i] = "calling"]
  /\ tries' = [tries EXCEPT ![i] = 1]
  /\ UNCHANGED <<phase, keys, effects>>
RejectInput(i) ==
  /\ i \in Batch /\ status[i] = "pending" /\ Prereqs(i)
  /\ status' = [status EXCEPT ![i] = "bad"]
  /\ UNCHANGED <<phase, tries, keys, effects>>
Skip(i) ==
  /\ i \in Batch /\ Reporting
  /\ status[i] = "pending"
  /\ ~Prereqs(i)
  /\ status' = [status EXCEPT ![i] = "skipped"]
  /\ UNCHANGED <<phase, tries, keys, effects>>
Retry(i) ==
  /\ i \in Batch /\ status[i] = "calling"
  /\ tries[i] < MaxAttempts \/ (Fault = "extraRetry" /\ tries[i] = MaxAttempts)
  /\ tries' = [tries EXCEPT ![i] = @ + 1]
  /\ UNCHANGED <<phase, status, keys, effects>>
FinishCall(i) ==
  /\ i \in Batch /\ status[i] = "calling"
  /\ \/ /\ status' = [status EXCEPT ![i] = "good"]
         /\ \E k \in 1..3 : keys' = [keys EXCEPT ![i] = k]
         /\ effects' = effects \cup {i}
      \/ /\ status' = [status EXCEPT ![i] = "bad"]
         /\ UNCHANGED keys
         /\ effects' \in {effects, effects \cup {i}}
  /\ UNCHANGED <<phase, tries>>
BatchReady == \A j \in Batch : status[j] \in ({"good", "bad"} \cup Terminal)
Duplicate(i) == \E j \in Steps : status[j] = "accepted" /\ keys[j] = keys[i]
Publish(i) ==
  /\ i \in Batch /\ status[i] \in {"good", "bad"}
  /\ BatchReady
  /\ \A j \in Batch : j < i => status[j] \in Terminal
  /\ LET accept == status[i] = "good" /\ (~Duplicate(i) \/ Fault = "duplicate")
     IN /\ status' = [status EXCEPT ![i] = IF accept THEN "accepted" ELSE "rejected"]
        /\ phase' = IF ~Reporting /\ ~accept /\ Fault # "continueSequential" THEN "failed" ELSE phase
  /\ UNCHANGED <<tries, keys, effects>>
Advance ==
  /\ Batch # {} /\ \A i \in Batch : status[i] \in Terminal
  /\ phase' = CASE phase = "first" -> IF Reporting THEN "third" ELSE "second"
                   [] phase = "second" -> "third"
                   [] OTHER -> "complete"
  /\ UNCHANGED <<status, tries, keys, effects>>
Stop == /\ phase \in {"failed", "complete"} /\ UNCHANGED vars
Next ==
  Preflight \/ Identify \/ Advance \/ Stop
  \/ (\E i \in Steps : Start(i) \/ RejectInput(i) \/ Skip(i) \/ Retry(i) \/ FinishCall(i) \/ Publish(i))
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"preflight","identify","first","second","third","complete","failed"}
  /\ status \in [Steps -> {"pending","calling","good","bad"} \cup Terminal]
  /\ tries \in [Steps -> 0..(MaxAttempts + 1)]
  /\ keys \in [Steps -> 0..3]
  /\ effects \subseteq Steps
Bounds == \A i \in Steps : tries[i] <= MaxAttempts
AcceptedDependency == \A i \in Steps : tries[i] > 0 => Prereqs(i)
UniqueAccepted == \A i,j \in Steps : i # j /\ status[i] = "accepted" /\ status[j] = "accepted" => keys[i] # keys[j]
SequentialStops == ~Reporting => (\A i,j \in Steps : i < j /\ status[i] = "rejected" => tries[j] = 0)
BeforeIdentityNoCalls == phase \in {"preflight","identify"} => \A i \in Steps : tries[i] = 0
NoRejectedEffect == \A i \in Steps : status[i] = "rejected" /\ keys[i] > 0 => i \notin effects
NoPartialReport == ~(Reporting /\ phase = "complete" /\ status[1] = "accepted" /\ status[2] = "rejected" /\ status[3] = "skipped")
====
