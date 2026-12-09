---- MODULE WriterOwner ----
EXTENDS Naturals, FiniteSets
CONSTANTS Lanes, Grace, MutateSkipJoin
ASSUME /\ IsFiniteSet(Lanes) /\ Cardinality(Lanes) \in 1..4 /\ Grace \in Nat
       /\ MutateSkipJoin \in BOOLEAN
VARIABLES phase, workers, elapsed, expired, failures, result
vars == <<phase, workers, elapsed, expired, failures, result>>
Settled == {"Clean", "WorkerFailed", "JoinPanicked", "JoinCancelled"}
Init ==
  /\ phase = "Unstarted"
  /\ workers = [l \in Lanes |-> "NotSpawned"]
  /\ elapsed = 0 /\ expired = FALSE /\ failures = 0 /\ result = "None"
NoRuntime ==
  /\ phase = "Unstarted"
  /\ phase' = "StartFailed" /\ result' = "RuntimeError"
  /\ UNCHANGED <<workers, elapsed, expired, failures>>
Start ==
  /\ phase = "Unstarted"
  /\ phase' = "Open"
  /\ workers' = [l \in Lanes |-> "Running"]
  /\ UNCHANGED <<elapsed, expired, failures, result>>
Close ==
  /\ phase = "Open"
  /\ phase' = "TimedJoin"
  /\ UNCHANGED <<workers, elapsed, expired, failures, result>>
Settle(l, outcome) ==
  /\ phase \in {"Open", "TimedJoin", "AbortRequested", "FinalJoin", "Dropped"}
  /\ workers[l] = "Running"
  /\ outcome \in Settled
  /\ workers' = [workers EXCEPT ![l] = outcome]
  /\ UNCHANGED <<phase, elapsed, expired, failures, result>>
Tick ==
  /\ phase = "TimedJoin" /\ elapsed < Grace
  /\ elapsed' = elapsed + 1
  /\ UNCHANGED <<phase, workers, expired, failures, result>>
Join(l) ==
  /\ phase \in {"TimedJoin", "FinalJoin"}
  /\ workers[l] \in Settled
  /\ workers' = [workers EXCEPT ![l] = "Joined"]
  /\ failures' = failures + IF workers[l] = "Clean" THEN 0 ELSE 1
  /\ UNCHANGED <<phase, elapsed, expired, result>>
AllJoined == \A l \in Lanes : workers[l] = "Joined"
NormalLoopDone ==
  /\ phase = "TimedJoin" /\ AllJoined
  /\ phase' = "FinalJoin"
  /\ UNCHANGED <<workers, elapsed, expired, failures, result>>
TimedOut ==
  /\ phase = "TimedJoin" /\ elapsed = Grace /\ ~AllJoined
  /\ phase' = "AbortRequested" /\ expired' = TRUE
  /\ UNCHANGED <<workers, elapsed, failures, result>>
AbortAll ==
  /\ phase = "AbortRequested"
  /\ phase' = "FinalJoin"
  /\ UNCHANGED <<workers, elapsed, expired, failures, result>>
Return ==
  /\ phase = "FinalJoin"
  /\ AllJoined \/ (MutateSkipJoin /\ expired)
  /\ phase' = "Returned"
  /\ result' = IF expired \/ failures > 0 THEN "ShutdownError" ELSE "Ok"
  /\ UNCHANGED <<workers, elapsed, expired, failures>>
Drop ==
  /\ phase \in {"Open", "TimedJoin", "AbortRequested", "FinalJoin"}
  /\ phase' = "Dropped"
  /\ UNCHANGED <<workers, elapsed, expired, failures, result>>
Next ==
  \/ NoRuntime \/ Start \/ Close \/ Tick \/ NormalLoopDone \/ TimedOut \/ AbortAll \/ Return \/ Drop
  \/ \E l \in Lanes : Join(l) \/ (\E o \in Settled : Settle(l, o))
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"Unstarted", "StartFailed", "Open", "TimedJoin", "AbortRequested", "FinalJoin", "Returned", "Dropped"}
  /\ workers \in [Lanes -> (Settled \cup {"NotSpawned", "Running", "Joined"})]
  /\ elapsed \in 0..Grace
  /\ failures \in 0..Cardinality(Lanes)
  /\ expired \in BOOLEAN
  /\ result \in {"None", "Ok", "RuntimeError", "ShutdownError"}
ReturnedImpliesJoined == phase = "Returned" => AllJoined
ReturnVerdict ==
  /\ (phase = "Returned" => (result = "Ok" <=> (~expired /\ failures = 0)))
  /\ (phase = "StartFailed" => result = "RuntimeError")
FailureCountSound == failures <= Cardinality({l \in Lanes : workers[l] = "Joined"})
NoSpawnOnRuntimeFailure ==
  phase = "StartFailed" => \A l \in Lanes : workers[l] = "NotSpawned"
====
