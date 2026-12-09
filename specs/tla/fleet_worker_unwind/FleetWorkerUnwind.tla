---- MODULE FleetWorkerUnwind ----
EXTENDS Integers, TLC
CONSTANT GuardBroadcast
VARIABLES earlier, later, cancelled, sawInRunner, laterJoined, extraRunner, outcome
vars == <<earlier,later,cancelled,sawInRunner,laterJoined,extraRunner,outcome>>

Init ==
 /\ earlier = "NotEntered" /\ later = "Ready"
 /\ cancelled = FALSE /\ sawInRunner = FALSE /\ laterJoined = FALSE
 /\ extraRunner = FALSE /\ outcome = "Pending"
EnterEarlier ==
 /\ earlier = "NotEntered"
 /\ earlier' = "InRunner"
 /\ UNCHANGED <<later,cancelled,sawInRunner,laterJoined,extraRunner,outcome>>
RaiseLater ==
 /\ earlier = "InRunner" /\ later = "Ready"
 /\ later' = "Unwinding"
 /\ UNCHANGED <<earlier,cancelled,sawInRunner,laterJoined,extraRunner,outcome>>
DropGuard ==
 /\ later = "Unwinding"
 /\ later' = "Exited"
 /\ cancelled' = GuardBroadcast
 /\ UNCHANGED <<earlier,sawInRunner,laterJoined,extraRunner,outcome>>
ObserveEarlier ==
 /\ earlier = "InRunner" /\ cancelled
 /\ earlier' = "Observed" /\ sawInRunner' = TRUE
 /\ UNCHANGED <<later,cancelled,laterJoined,extraRunner,outcome>>
FixtureAbandonsWait ==
 /\ earlier = "InRunner" /\ later = "Exited" /\ ~cancelled
 /\ earlier' = "Observed"
 /\ UNCHANGED <<later,cancelled,sawInRunner,laterJoined,extraRunner,outcome>>
NextAccountSample ==
 /\ earlier = "Observed"
 /\ earlier' = "Exited" /\ extraRunner' = ~cancelled
 /\ UNCHANGED <<later,cancelled,sawInRunner,laterJoined,outcome>>
JoinEarlier ==
 /\ earlier = "Exited"
 /\ earlier' = "Joined"
 /\ UNCHANGED <<later,cancelled,sawInRunner,laterJoined,extraRunner,outcome>>
JoinLater ==
 /\ earlier = "Joined" /\ later = "Exited" /\ ~laterJoined
 /\ laterJoined' = TRUE /\ cancelled' = TRUE
 /\ UNCHANGED <<earlier,later,sawInRunner,extraRunner,outcome>>
Return ==
 /\ laterJoined /\ outcome = "Pending"
 /\ outcome' = "Panicked"
 /\ UNCHANGED <<earlier,later,cancelled,sawInRunner,laterJoined,extraRunner>>
Next == EnterEarlier \/ RaiseLater \/ DropGuard \/ ObserveEarlier \/ FixtureAbandonsWait
 \/ NextAccountSample \/ JoinEarlier \/ JoinLater \/ Return
Spec == Init /\ [][Next]_vars

BeforeJoined == earlier \in {"Observed","Exited","Joined"} => sawInRunner
NoExtraRunner == ~extraRunner
Witness == ~(outcome = "Panicked" /\ sawInRunner /\ ~extraRunner)
MutantTerminalWitness == ~(outcome = "Panicked" /\ ~sawInRunner /\ extraRunner)
====
