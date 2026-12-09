------------------------- MODULE WorkerShutdown -------------------------
EXTENDS Naturals
CONSTANTS Capacity, Mode
VARIABLES owner, worker, rx, cmd, out
vars == <<owner, worker, rx, cmd, out>>
Init == /\ owner = "Running" /\ worker = "Waiting"
        /\ rx = TRUE /\ cmd = FALSE /\ out = 0
UserCommand == /\ owner = "Running" /\ ~cmd /\ cmd' = TRUE
               /\ UNCHANGED <<owner, worker, rx, out>>
WorkerReceive ==
    /\ worker = "Waiting" /\ cmd
    /\ worker' = IF owner = "Running" THEN "Query" ELSE "Done"
    /\ cmd' = FALSE
    /\ UNCHANGED <<owner, rx, out>>
QuerySettles ==
    /\ worker = "Query"
    /\ worker' = IF owner = "Running" THEN "Publishing" ELSE "Done"
    /\ UNCHANGED <<owner, rx, cmd, out>>
SendBuffered ==
    /\ worker = "Publishing" /\ rx /\ out < Capacity
    /\ out' = out + 1 /\ worker' = "Waiting"
    /\ UNCHANGED <<owner, rx, cmd>>
Drain ==
    /\ owner = "Running" /\ out > 0
    /\ out' = out - 1
    /\ UNCHANGED <<owner, worker, rx, cmd>>
UnbufferedRendezvous ==
    /\ Capacity = 0 /\ owner = "Running" /\ rx /\ worker = "Publishing"
    /\ worker' = "Waiting"
    /\ UNCHANGED <<owner, rx, cmd, out>>
SignalStop ==
    /\ owner = "Running" /\ owner' = "Signaled"
    /\ UNCHANGED <<worker, rx, cmd, out>>
ReleaseOutput ==
    /\ owner = "Signaled" /\ owner' = "OutputStep"
    /\ rx' = (Mode = "KeepReceiver")
    /\ out' = IF rx' THEN out ELSE 0
    /\ UNCHANGED <<worker, cmd>>
WakeCommand ==
    /\ owner = "OutputStep" /\ owner' = "Joining"
    /\ cmd' = (cmd \/ (Mode # "SkipWake" /\ worker # "Done"))
    /\ UNCHANGED <<worker, rx, out>>
SendDisconnected ==
    /\ worker = "Publishing" /\ ~rx /\ worker' = "Done"
    /\ UNCHANGED <<owner, rx, cmd, out>>
Join ==
    /\ owner = "Joining" /\ worker = "Done" /\ owner' = "Joined"
    /\ UNCHANGED <<worker, rx, cmd, out>>
Next == UserCommand \/ WorkerReceive \/ QuerySettles \/ SendBuffered \/ Drain
        \/ UnbufferedRendezvous \/ SignalStop \/ ReleaseOutput \/ WakeCommand
        \/ SendDisconnected \/ Join
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
TypeOK == /\ owner \in {"Running","Signaled","OutputStep","Joining","Joined"}
          /\ worker \in {"Waiting","Query","Publishing","Done"}
          /\ rx \in BOOLEAN /\ cmd \in BOOLEAN /\ out \in 0..Capacity
JoinOwnsExit == owner = "Joined" => worker = "Done"
StopsJoin == (owner # "Running") ~> (owner = "Joined")
NoFullQueueWitness == ~(owner = "Running" /\ worker = "Publishing" /\ out = Capacity)
=============================================================================
