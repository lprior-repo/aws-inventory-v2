------------------------ MODULE HarnessPostgresOwner ------------------------
EXTENDS Naturals

CONSTANT RecordRemovalFailure

VARIABLES phase, createOutcome, backend, ready, client, done, ledger, removeCalls

vars == <<phase, createOutcome, backend, ready, client, done, ledger, removeCalls>>

Init ==
    /\ phase = "Preparing"
    /\ createOutcome = "NotSent"
    /\ backend = "None"
    /\ ready = "None"
    /\ client = "Waiting"
    /\ done = "None"
    /\ ledger = "None"
    /\ removeCalls = 0

PrepareFailed ==
    /\ phase = "Preparing"
    /\ phase' = "Done"
    /\ ready' = "Error"
    /\ client' = "Released"
    /\ done' = "NoCleanupNeeded"
    /\ UNCHANGED <<createOutcome, backend, ledger, removeCalls>>

StartCreate ==
    /\ phase = "Preparing"
    /\ phase' = "Creating"
    /\ backend' = "Creator"
    /\ UNCHANGED <<createOutcome, ready, client, done, ledger, removeCalls>>

CreateRejected ==
    /\ phase = "Creating"
    /\ phase' = "Done"
    /\ createOutcome' = "Rejected"
    /\ ready' = "Error"
    /\ client' = "Released"
    /\ done' = "NoCleanupNeeded"
    /\ backend' = "Untracked"
    /\ UNCHANGED <<ledger, removeCalls>>

CreateAcknowledged ==
    /\ phase = "Creating"
    /\ phase' = "Choosing"
    /\ createOutcome' = "Created"
    /\ backend' = "Untracked"
    /\ ready' \in {"Ok", "Error"}
    /\ client' = IF ready' = "Ok" /\ client = "Waiting" THEN "Owned" ELSE "Released"
    /\ UNCHANGED <<done, ledger, removeCalls>>

CreateAmbiguous ==
    /\ phase = "Creating"
    /\ phase' = "Settling"
    /\ createOutcome' = "Unknown"
    /\ UNCHANGED <<backend, ready, client, done, ledger, removeCalls>>

FinishSettlement ==
    /\ phase = "Settling"
    /\ phase' = "Done"
    /\ backend' \in {"Exited", "Unconfirmed"}
    /\ ledger' = "CreateUnknown"
    /\ ready' = "Error"
    /\ done' = "CreateUnconfirmed"
    /\ client' = "Released"
    /\ UNCHANGED <<createOutcome, removeCalls>>

AbandonWaiting ==
    /\ client = "Waiting"
    /\ phase \in {"Preparing", "Creating", "Settling"}
    /\ client' = "Released"
    /\ UNCHANGED <<phase, createOutcome, backend, ready, done, ledger, removeCalls>>

ReleaseOwned ==
    /\ phase = "Choosing"
    /\ client = "Owned"
    /\ client' = "Released"
    /\ UNCHANGED <<phase, createOutcome, backend, ready, done, ledger, removeCalls>>

Keep ==
    /\ phase = "Choosing"
    /\ client = "Owned"
    /\ phase' = "Done"
    /\ client' = "Retained"
    /\ done' = "Kept"
    /\ UNCHANGED <<createOutcome, backend, ready, ledger, removeCalls>>

Remove ==
    /\ phase = "Choosing"
    /\ client = "Released"
    /\ phase' = "Removing"
    /\ removeCalls' = removeCalls + 1
    /\ UNCHANGED <<createOutcome, backend, ready, client, done, ledger>>

FinishRemove ==
    /\ phase = "Removing"
    /\ phase' = "Done"
    /\ done' \in {"Removed", "RemoveFailed"}
    /\ ledger' = IF done' = "RemoveFailed" /\ RecordRemovalFailure
                 THEN "RemoveFailed" ELSE ledger
    /\ UNCHANGED <<createOutcome, backend, ready, client, removeCalls>>

Terminated == phase = "Done" /\ UNCHANGED vars

Next ==
    \/ PrepareFailed \/ StartCreate \/ CreateRejected \/ CreateAcknowledged
    \/ CreateAmbiguous \/ FinishSettlement \/ AbandonWaiting \/ ReleaseOwned
    \/ Keep \/ Remove \/ FinishRemove \/ Terminated

Spec == Init /\ [][Next]_vars

FairSpec == Spec /\ WF_vars(Next)
ReleaseEventuallySettles == client = "Released" ~> phase = "Done"

TypeOK ==
    /\ phase \in {"Preparing", "Creating", "Settling", "Choosing", "Removing", "Done"}
    /\ createOutcome \in {"NotSent", "Rejected", "Created", "Unknown"}
    /\ backend \in {"None", "Creator", "Exited", "Unconfirmed", "Untracked"}
    /\ ready \in {"None", "Error", "Ok"}
    /\ client \in {"Waiting", "Owned", "Released", "Retained"}
    /\ done \in {"None", "NoCleanupNeeded", "CreateUnconfirmed", "Kept", "Removed", "RemoveFailed"}
    /\ ledger \in {"None", "CreateUnknown", "RemoveFailed"}
    /\ removeCalls \in 0..1

ReadyRequiresKnownOwnership == ready = "Ok" => createOutcome = "Created"
RemovalRequiresKnownOwnership == removeCalls > 0 =>
    (createOutcome = "Created" /\ client = "Released")
UnknownDoesNotRemove == createOutcome = "Unknown" => removeCalls = 0
UnknownRecordsFailure == (phase = "Done" /\ createOutcome = "Unknown") =>
    (ledger = "CreateUnknown" /\ ready = "Error" /\ done = "CreateUnconfirmed")
KeepDidNotRemove == done = "Kept" => (ready = "Ok" /\ removeCalls = 0)
CreateCloseFailureNotRetained == (createOutcome = "Created" /\ ready = "Error") =>
    client = "Released"
CleanupFailureRecorded == done = "RemoveFailed" => ledger = "RemoveFailed"
DoneHasOutcome == phase = "Done" <=> done # "None"

NoSuccessfulRemoval == done # "Removed"
=============================================================================
