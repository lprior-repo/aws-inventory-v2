---- MODULE SnapshotPublication ----
EXTENDS TLC

CONSTANT CancelDispatched, SkipSync
VARIABLES phase, owner, staging, output, finished, synced, waiting, observed, dispatched
vars == <<phase, owner, staging, output, finished, synced, waiting, observed, dispatched>>

Init == /\ phase = "Eof" /\ owner = "Caller"
        /\ staging = TRUE /\ output = FALSE /\ finished = FALSE
        /\ synced = FALSE /\ waiting = TRUE
        /\ observed = "None" /\ dispatched = FALSE

Finish == /\ phase = "Eof" /\ phase' = "Finished" /\ finished' = TRUE
          /\ UNCHANGED <<owner, staging, output, synced, waiting, observed, dispatched>>
Sync == /\ phase = "Finished" /\ phase' = "Sealed" /\ synced' = TRUE
        /\ UNCHANGED <<owner, staging, output, finished, waiting, observed, dispatched>>
Dispatch == /\ phase = "Sealed" \/ (SkipSync /\ phase = "Finished")
            /\ phase' = "Queued" /\ owner' = "Blocking" /\ dispatched' = TRUE
            /\ UNCHANGED <<staging, output, finished, synced, waiting, observed>>
Abort == /\ owner = "Caller"
         /\ phase' = "Aborted" /\ owner' = "None" /\ staging' = FALSE
         /\ observed' \in {"None", "Failure"} /\ waiting' = FALSE
         /\ UNCHANGED <<output, finished, synced, dispatched>>
DropWaiter == /\ owner = "Blocking" /\ waiting /\ waiting' = FALSE
              /\ IF CancelDispatched /\ phase = "Queued"
                    THEN /\ phase' = "Aborted" /\ owner' = "None" /\ staging' = FALSE
                    ELSE UNCHANGED <<phase, owner, staging>>
              /\ UNCHANGED <<output, finished, synced, observed, dispatched>>
Link ==
    /\ phase = "Queued"
    /\ \/ /\ phase' = "Linked" /\ output' = TRUE
          /\ UNCHANGED <<owner, staging, waiting, observed>>
       \/ /\ phase' = "LinkFailed" /\ owner' = "None" /\ staging' = FALSE
          /\ observed' = IF waiting THEN "Failure" ELSE "None"
          /\ waiting' = FALSE /\ output' = FALSE
    /\ UNCHANGED <<finished, synced, dispatched>>
Settle ==
    /\ phase = "Linked"
    /\ LET result == {"Published", "PostLinkErrorRetained", "PostLinkErrorCleaned"}
       IN /\ phase' \in result
          /\ staging' = (phase' = "PostLinkErrorRetained")
          /\ observed' = IF waiting THEN
                 IF phase' = "Published" THEN "Success" ELSE "PublishedError"
                        ELSE "None"
    /\ owner' = "None" /\ waiting' = FALSE
    /\ UNCHANGED <<output, finished, synced, dispatched>>
Next == Finish \/ Sync \/ Dispatch \/ Abort \/ DropWaiter \/ Link \/ Settle
Spec == Init /\ [][Next]_vars
        /\ WF_vars(Link) /\ WF_vars(Settle)
CompleteBeforeLink == output => finished /\ synced
DetachedContinues == (phase = "Queued" /\ ~waiting) ~> (output \/ phase = "LinkFailed")
OwnerKeepsStaging == owner = "Blocking" => staging
ResultNotVisibility == observed = "Success" => output /\ ~staging
PublishedErrorHasOutput == observed = "PublishedError" => output

NoAbortAfterDispatch == dispatched => phase # "Aborted"

====
