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

\* worker.rs:125-130; creation.rs:23-26. No CREATE was sent.
PrepareFailed ==
    /\ phase = "Preparing"
    /\ phase' = "Done"
    /\ ready' = "Error"
    /\ client' = "Released"
    /\ done' = "NoCleanupNeeded"
    /\ UNCHANGED <<createOutcome, backend, ledger, removeCalls>>

\* creation.rs:27-34. The CREATE result is still outstanding.
StartCreate ==
    /\ phase = "Preparing"
    /\ phase' = "Creating"
    /\ backend' = "Creator"
    /\ UNCHANGED <<createOutcome, ready, client, done, ledger, removeCalls>>

\* creation.rs:40,56-68; worker.rs:144-147. Definite rejection is not ambiguous.
CreateRejected ==
    /\ phase = "Creating"
    /\ phase' = "Done"
    /\ createOutcome' = "Rejected"
    /\ ready' = "Error"
    /\ client' = "Released"
    /\ done' = "NoCleanupNeeded"
    /\ backend' = "Untracked"
    /\ UNCHANGED <<ledger, removeCalls>>

\* creation.rs:36-38; worker.rs:142-143,165-166,181-185.
\* Creation acknowledgment establishes ownership even if closing the connection fails.
CreateAcknowledged ==
    /\ phase = "Creating"
    /\ phase' = "Choosing"
    /\ createOutcome' = "Created"
    /\ backend' = "Untracked"
    /\ ready' \in {"Ok", "Error"}
    /\ client' = IF ready' = "Ok" /\ client = "Waiting" THEN "Owned" ELSE "Released"
    /\ UNCHANGED <<done, ledger, removeCalls>>

\* creation.rs:41-46,99-125. Wait for backend exit, not merely an idle query.
CreateAmbiguous ==
    /\ phase = "Creating"
    /\ phase' = "Settling"
    /\ createOutcome' = "Unknown"
    /\ UNCHANGED <<backend, ready, client, done, ledger, removeCalls>>

\* worker.rs:149-162. Observed backend exit still does NOT establish ownership.
FinishSettlement ==
    /\ phase = "Settling"
    /\ phase' = "Done"
    /\ backend' \in {"Exited", "Unconfirmed"}
    /\ ledger' = "CreateUnknown"
    /\ ready' = "Error"
    /\ done' = "CreateUnconfirmed"
    /\ client' = "Released"
    /\ UNCHANGED <<createOutcome, removeCalls>>

\* database.rs:92-100 + worker.rs:103-112. A waiting caller can time out
\* or be dropped; disconnect signals removal only if CREATE was acknowledged.
AbandonWaiting ==
    /\ client = "Waiting"
    /\ phase \in {"Preparing", "Creating", "Settling"}
    /\ client' = "Released"
    /\ UNCHANGED <<phase, createOutcome, backend, ready, done, ledger, removeCalls>>

\* worker.rs:70,103-106. Finish and drop both close the control sender.
ReleaseOwned ==
    /\ phase = "Choosing"
    /\ client = "Owned"
    /\ client' = "Released"
    /\ UNCHANGED <<phase, createOutcome, backend, ready, done, ledger, removeCalls>>

\* worker.rs:82-90,165-171. Explicit keep never follows failed readiness.
Keep ==
    /\ phase = "Choosing"
    /\ client = "Owned"
    /\ phase' = "Done"
    /\ client' = "Retained"
    /\ done' = "Kept"
    /\ UNCHANGED <<createOutcome, backend, ready, ledger, removeCalls>>

\* worker.rs:166-171; creation.rs:51-53. Disconnected owned DB: one removal.
Remove ==
    /\ phase = "Choosing"
    /\ client = "Released"
    /\ phase' = "Removing"
    /\ removeCalls' = removeCalls + 1
    /\ UNCHANGED <<createOutcome, backend, ready, client, done, ledger>>

\* worker.rs:172-178. A removal failure does not prove absence.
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

\* Not a wall-clock bound. Only asserts progress after release if modeled
\* actions eventually execute; a live handle may be held indefinitely.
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

\* Ordinary reachability witness: there is a legitimate completed removal.
NoSuccessfulRemoval == done # "Removed"
=============================================================================
