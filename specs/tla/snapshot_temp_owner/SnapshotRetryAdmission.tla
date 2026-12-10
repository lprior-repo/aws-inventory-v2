----------------------- MODULE SnapshotRetryAdmission -----------------------
EXTENDS TLC

CONSTANT CheckFirst
VARIABLES phase, temp, lock, output, gate, receipt, knownOwned, admittedAbsent,
          busyWithVisibleOutput

Base == INSTANCE SnapshotTempOwner WITH
    DeleteSharedStage <- FALSE,
    ReleasePublisherLock <- FALSE,
    SkipSeal <- FALSE
HiddenLock ==
    IF lock \in Base!Ids
    THEN IF gate[lock] = "Holding" THEN Base!None ELSE lock
    ELSE Base!None
HiddenOutput ==
    IF output \in Base!Ids /\ lock = output
    THEN IF phase[output] \in {"Publishing", "PublishDetached"}
         THEN Base!None ELSE output
    ELSE output
Abstract == INSTANCE SnapshotTempOwner WITH
    DeleteSharedStage <- FALSE,
    ReleasePublisherLock <- FALSE,
    SkipSeal <- FALSE,
    lock <- HiddenLock,
    output <- HiddenOutput

vars == <<phase,temp,lock,output,gate,receipt,knownOwned,admittedAbsent,busyWithVisibleOutput>>
retry == <<gate,receipt,knownOwned,admittedAbsent,busyWithVisibleOutput>>

Init ==
    /\ Base!Init
    /\ gate = [i \in Base!Ids |-> "Idle"]
    /\ receipt = [i \in Base!Ids |-> "Unseen"]
    /\ knownOwned = [i \in Base!Ids |-> FALSE]
    /\ admittedAbsent = [i \in Base!Ids |-> FALSE]
    /\ busyWithVisibleOutput = FALSE

\* Concrete lock-first rejects at lock contention before reading the output name.
Busy(i) ==
    /\ phase[i] = "Idle"
    /\ gate[i] = IF CheckFirst THEN "Prechecked" ELSE "Idle"
    /\ lock # Base!None
    /\ gate' = [gate EXCEPT ![i] = "Done"]
    /\ receipt' = [receipt EXCEPT ![i] = "Busy"]
    /\ busyWithVisibleOutput' = (busyWithVisibleOutput \/ output # Base!None)
    /\ UNCHANGED <<phase,temp,lock,output,knownOwned,admittedAbsent>>

LockFirst(i) ==
    /\ ~CheckFirst /\ phase[i] = "Idle" /\ gate[i] = "Idle" /\ lock = Base!None
    /\ gate' = [gate EXCEPT ![i] = "Holding"]
    /\ lock' = i
    /\ UNCHANGED <<phase,temp,output,receipt,knownOwned,admittedAbsent,busyWithVisibleOutput>>

\* No object access succeeds solely because a path was absent before lock acquisition.
CheckHeld(i) ==
    /\ gate[i] = "Holding" /\ lock = i /\ phase[i] = "Idle"
    /\ gate' = [gate EXCEPT ![i] = "Done"]
    /\ knownOwned' = [knownOwned EXCEPT ![i] = TRUE]
    /\ IF output = Base!None
       THEN /\ phase' = [phase EXCEPT ![i] = "Creating"]
            /\ receipt' = [receipt EXCEPT ![i] = "Admitted"]
            /\ admittedAbsent' = [admittedAbsent EXCEPT ![i] = TRUE]
            /\ UNCHANGED lock
       ELSE /\ receipt' = [receipt EXCEPT ![i] = "AlreadyExists"]
            /\ lock' = Base!None
            /\ UNCHANGED <<phase,admittedAbsent>>
    /\ UNCHANGED <<temp,output,busyWithVisibleOutput>>

\* Mutation only: observe output before locking, then reuse a potentially stale reading.
Precheck(i) ==
    /\ CheckFirst /\ phase[i] = "Idle" /\ gate[i] = "Idle"
    /\ IF output = Base!None
       THEN /\ gate' = [gate EXCEPT ![i] = "Prechecked"] /\ UNCHANGED receipt
       ELSE /\ gate' = [gate EXCEPT ![i] = "Done"]
            /\ receipt' = [receipt EXCEPT ![i] = "AlreadyExists"]
    /\ UNCHANGED <<phase,temp,lock,output,knownOwned,admittedAbsent,busyWithVisibleOutput>>

AdmitStale(i) ==
    /\ CheckFirst /\ phase[i] = "Idle" /\ gate[i] = "Prechecked" /\ lock = Base!None
    /\ gate' = [gate EXCEPT ![i] = "Done"]
    /\ phase' = [phase EXCEPT ![i] = "Creating"] /\ lock' = i
    /\ receipt' = [receipt EXCEPT ![i] = "Admitted"]
    /\ admittedAbsent' = [admittedAbsent EXCEPT ![i] = (output = Base!None)]
    /\ UNCHANGED <<temp,output,knownOwned,busyWithVisibleOutput>>

\* Distinguish visible publication from lock release; no disk failure guarantee.
LinkHeld(i) ==
    /\ phase[i] \in {"Publishing", "PublishDetached"}
    /\ lock = i /\ output = Base!None /\ temp[i] = "Publisher"
    /\ output' = i
    /\ UNCHANGED <<phase,temp,lock,retry>>

Publisher(i) ==
    (Base!Create(i) \/ Base!Receive(i) \/ Base!DropCreator(i) \/ Base!JobCleanup(i) \/
     Base!AbortWriting(i) \/ Base!ProcessStop(i) \/ Base!Seal(i) \/
     Base!HandoffSealed(i) \/ Base!DropPublishWaiter(i) \/
     (Base!Finalize(i) /\ output' = output)) /\ UNCHANGED retry

Next == \E i \in Base!Ids :
    Busy(i) \/ LockFirst(i) \/ CheckHeld(i) \/ Precheck(i) \/ AdmitStale(i) \/
    LinkHeld(i) \/ Publisher(i)

Spec == Init /\ [][Next]_vars
RefinesTempOwner == Abstract!Spec
NoExistsWithoutLock == \A i \in Base!Ids : receipt[i] = "AlreadyExists" => knownOwned[i]
NoAdmissionToPresent == \A i \in Base!Ids : receipt[i] = "Admitted" => admittedAbsent[i]
OwnershipCheckedOnAdmission == \A i \in Base!Ids : receipt[i] = "Admitted" => knownOwned[i]
NoBusyAfterLinkWitness == ~busyWithVisibleOutput
NoAlreadyExistsWitness == \A i \in Base!Ids : receipt[i] # "AlreadyExists"

=============================================================================
