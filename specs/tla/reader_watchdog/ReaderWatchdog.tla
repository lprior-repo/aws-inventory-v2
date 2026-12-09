---- MODULE ReaderWatchdog ----
CONSTANT OmitRollback
VARIABLES pc, rolled, closed, confirmed, retried
vars == <<pc, rolled, closed, confirmed, retried>>
Init ==
    /\ pc = "Connecting"
    /\ rolled = FALSE /\ closed = FALSE
    /\ confirmed = FALSE /\ retried = FALSE

Move(next) == /\ pc' = next /\ UNCHANGED <<rolled, closed, confirmed, retried>>
Connect == /\ pc = "Connecting" /\ Move("Begin")
BeforeGuardExit == /\ pc = "Connecting" /\ Move("ExitedBeforeGuard")
Begin == /\ pc = "Begin" /\ Move("Query")
QueryOK == /\ pc = "Query" /\ Move("Rollback")
Rollback ==
    /\ pc = "Rollback"
    /\ pc' = "Close" /\ rolled' = TRUE
    /\ UNCHANGED <<closed, confirmed, retried>>
SkipRollback == /\ OmitRollback /\ pc = "Rollback" /\ Move("Close")
CloseOK ==
    /\ pc = "Close"
    /\ pc' = "Success" /\ closed' = TRUE
    /\ UNCHANGED <<rolled, confirmed, retried>>
CloseFailure == /\ pc = "Close" /\ Move("UnarmedExit")
OtherFailure == /\ pc \in {"Begin", "Query", "Rollback"} /\ Move("UnarmedExit")
Expire == /\ pc \in {"Begin", "Query", "Rollback"} /\ Move("SynchronousCleanup")
DropArmed == /\ pc \in {"Begin", "Query", "Rollback"} /\ Move("DetachedCleanup")
FinishTimeout ==
    /\ pc = "SynchronousCleanup"
    /\ pc' = "OriginalTimeoutReturned" /\ confirmed' = TRUE
    /\ UNCHANGED <<rolled, closed, retried>>
RerouteCleanup ==
    /\ pc = "SynchronousCleanup"
    /\ pc' = "DetachedCleanup" /\ retried' = TRUE
    /\ UNCHANGED <<rolled, closed, confirmed>>
FinishDetached ==
    /\ pc = "DetachedCleanup"
    /\ pc' = "Dropped" /\ confirmed' = TRUE
    /\ UNCHANGED <<rolled, closed, retried>>
DetachedUnconfirmed == /\ pc = "DetachedCleanup" /\ Move("Unconfirmed")
Next == Connect \/ BeforeGuardExit \/ Begin \/ QueryOK \/ Rollback \/ SkipRollback
        \/ CloseOK \/ CloseFailure \/ OtherFailure \/ Expire \/ DropArmed
        \/ FinishTimeout \/ RerouteCleanup \/ FinishDetached \/ DetachedUnconfirmed
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

SuccessRequiresRollbackAndClose == pc = "Success" => (rolled /\ closed)
OriginalTimeoutOnlyAfterConfirmation == pc = "OriginalTimeoutReturned" => confirmed
RetryReachability == ~retried
ConfirmedCleanupEventually ==
    (pc \in {"SynchronousCleanup", "DetachedCleanup"}) ~> confirmed
=========================================================================
