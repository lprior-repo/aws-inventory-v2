--------------------------- MODULE SnapshotTempOwner ---------------------------
EXTENDS TLC
CONSTANTS DeleteSharedStage, ReleasePublisherLock, SkipSeal
Ids == {"a", "b"}
None == "none"
VARIABLES phase, temp, lock, output
vars == <<phase, temp, lock, output>>

Init == /\ phase = [i \in Ids |-> "Idle"]
        /\ temp = [i \in Ids |-> None]
        /\ lock = None
        /\ output = None

Admit(i) == /\ phase[i] = "Idle" /\ lock = None /\ output = None
            /\ phase' = [phase EXCEPT ![i] = "Creating"]
            /\ lock' = i
            /\ UNCHANGED <<temp, output>>

Create(i) == /\ phase[i] \in {"Creating", "Detached"} /\ temp[i] = None
             /\ temp' = [temp EXCEPT ![i] = "Job"]
             /\ UNCHANGED <<phase, lock, output>>

Receive(i) == /\ phase[i] = "Creating" /\ temp[i] = "Job"
              /\ phase' = [phase EXCEPT ![i] = "Writing"]
              /\ temp' = [temp EXCEPT ![i] = "Waiter"]
              /\ UNCHANGED <<lock, output>>

DropCreator(i) == /\ phase[i] = "Creating"
                  /\ phase' = [phase EXCEPT ![i] = "Detached"]
                  /\ lock' = None
                  /\ UNCHANGED <<temp, output>>

JobCleanup(i) == /\ phase[i] = "Detached" /\ temp[i] = "Job"
                 /\ phase' = [phase EXCEPT ![i] = "Done"]
                 /\ temp' = IF DeleteSharedStage THEN [j \in Ids |-> None]
                            ELSE [temp EXCEPT ![i] = None]
                 /\ UNCHANGED <<lock, output>>

AbortWriting(i) == /\ phase[i] \in {"Writing", "Ready"}
                   /\ phase' = [phase EXCEPT ![i] = "Done"]
                   /\ temp' = [temp EXCEPT ![i] = None]
                   /\ lock' = None
                   /\ UNCHANGED output

ProcessStop(i) == /\ phase[i] \in {"Writing", "Ready"}
                  /\ phase' = [phase EXCEPT ![i] = "Done"]
                  /\ temp' = [temp EXCEPT ![i] = "Orphan"]
                  /\ lock' = None
                  /\ UNCHANGED output

Seal(i) == /\ phase[i] = "Writing"
           /\ phase' = [phase EXCEPT ![i] = "Ready"]
           /\ UNCHANGED <<temp, lock, output>>

HandoffSealed(i) == /\ phase[i] = "Ready" \/ (SkipSeal /\ phase[i] = "Writing")
                    /\ phase' = [phase EXCEPT ![i] = "Publishing"]
                    /\ temp' = [temp EXCEPT ![i] = IF phase[i] = "Ready" THEN "Publisher" ELSE "UnsealedPublisher"]
                    /\ UNCHANGED <<lock, output>>

DropPublishWaiter(i) == /\ phase[i] = "Publishing"
                        /\ phase' = [phase EXCEPT ![i] = "PublishDetached"]
                        /\ lock' = IF ReleasePublisherLock THEN None ELSE lock
                        /\ UNCHANGED <<temp, output>>

Finalize(i) == /\ phase[i] \in {"Publishing", "PublishDetached"}
               /\ temp[i] = "Publisher"
               /\ phase' = [phase EXCEPT ![i] = "Done"]
               /\ temp' = [temp EXCEPT ![i] = None]
               /\ lock' = IF lock = i THEN None ELSE lock
               /\ output' \in IF output = None THEN {None, i} ELSE {output}

Next == \E i \in Ids :
    Admit(i) \/ Create(i) \/ Receive(i) \/ DropCreator(i) \/ JobCleanup(i) \/
    AbortWriting(i) \/ ProcessStop(i) \/ Seal(i) \/ HandoffSealed(i) \/ DropPublishWaiter(i) \/ Finalize(i)

Spec == Init /\ [][Next]_vars
LiveOwnsTemp == \A i \in Ids :
    /\ (phase[i] \in {"Writing", "Ready"} => temp[i] = "Waiter")
    /\ (phase[i] \in {"Publishing", "PublishDetached"} => temp[i] = "Publisher")
ActiveOwnsLock == \A i \in Ids :
    phase[i] \in {"Creating", "Writing", "Ready", "Publishing", "PublishDetached"} => lock = i
NoDetachedOverlap == ~(phase["a"] = "Detached" /\ temp["a"] = "Job" /\ phase["b"] = "Writing")
NoOrphanRestart == ~(temp["a"] = "Orphan" /\ output = "b")
=============================================================================
