---- MODULE HeadToHeadStop ----
CONSTANT Mode
VARIABLES phase, pending, stopped, snapshotOK, started, compared, settled,
          cleanupOK, dbOK, reported, ready, late
v == <<phase,pending,stopped,snapshotOK,started,compared,settled,
       cleanupOK,dbOK,reported,ready,late>>
Init ==
    /\ phase = "Snapshot"
    /\ pending = FALSE /\ stopped = FALSE /\ snapshotOK = FALSE
    /\ started = FALSE /\ compared = FALSE /\ settled = FALSE
    /\ cleanupOK = FALSE /\ dbOK = FALSE /\ reported = FALSE
    /\ ready = FALSE /\ late = FALSE
Signal ==
    /\ phase \in {"Snapshot","Startup","Compare","Cleanup","LastPoll","Publish"}
    /\ ~pending /\ ~stopped /\ ~late
    /\ pending' = (phase # "Publish")
    /\ late' = (phase = "Publish")
    /\ UNCHANGED <<phase,stopped,snapshotOK,started,compared,settled,cleanupOK,
                   dbOK,reported,ready>>
SnapshotDone(ok) ==
    /\ phase = "Snapshot"
    /\ snapshotOK' = ok
    /\ stopped' = pending
    /\ phase' = IF ok /\ ~pending THEN "Startup" ELSE "Returned"
    /\ pending' = FALSE
    /\ UNCHANGED <<started,compared,settled,cleanupOK,dbOK,reported,ready,late>>
StartupDone(ok) ==
    /\ phase = "Startup"
    /\ started' = ok
    /\ stopped' = pending
    /\ phase' = IF ~ok THEN "Returned" ELSE
                 IF pending THEN "StartupCleanup" ELSE "Compare"
    /\ pending' = FALSE
    /\ UNCHANGED <<snapshotOK,compared,settled,cleanupOK,dbOK,reported,ready,late>>
StartupCleanupDone(ok) ==
    /\ phase = "StartupCleanup"
    /\ settled' = TRUE /\ cleanupOK' = ok /\ phase' = "Returned"
    /\ UNCHANGED <<pending,stopped,snapshotOK,started,compared,dbOK,reported,ready,late>>
CompareDone(ok) ==
    /\ phase = "Compare"
    /\ compared' = (ok /\ ~pending)
    /\ stopped' = pending /\ pending' = FALSE
    /\ phase' = "Cleanup"
    /\ UNCHANGED <<snapshotOK,started,settled,cleanupOK,dbOK,reported,ready,late>>
CleanupDone(ok,db) ==
    /\ phase = "Cleanup"
    /\ settled' = TRUE /\ cleanupOK' = ok /\ dbOK' = db
    /\ phase' = IF stopped \/ pending THEN "Publish" ELSE "LastPoll"
    /\ stopped' = (stopped \/ pending) /\ pending' = FALSE
    /\ UNCHANGED <<snapshotOK,started,compared,reported,ready,late>>
FinalSignalPoll ==
    /\ phase = "LastPoll"
    /\ stopped' = pending /\ pending' = FALSE /\ phase' = "Publish"
    /\ UNCHANGED <<snapshotOK,started,compared,settled,cleanupOK,dbOK,
                   reported,ready,late>>
Publish(ok) ==
    /\ (phase = "Publish" \/ (Mode = "Early" /\ phase = "Cleanup"))
    /\ reported' = ok
    /\ ready' = (ok /\ compared /\ ~stopped /\ ~late /\
                 (Mode = "IgnoreCleanup" \/ (cleanupOK /\ dbOK)))
    /\ phase' = "Returned"
    /\ UNCHANGED <<pending,stopped,snapshotOK,started,compared,settled,cleanupOK,dbOK,late>>
Next ==
    Signal \/ FinalSignalPoll \/
    (\E ok \in BOOLEAN : SnapshotDone(ok) \/ StartupDone(ok) \/
         StartupCleanupDone(ok) \/ CompareDone(ok) \/ Publish(ok)) \/
    (\E ok,db \in BOOLEAN : CleanupDone(ok,db))
Spec == Init /\ [][Next]_v
ReportAfterTeardown == reported => (snapshotOK /\ started /\ settled)
ReadyGate == ready => (reported /\ compared /\ ~stopped /\ cleanupOK /\ dbOK)
StartedReturnSettled == (phase = "Returned" /\ started) => settled
NoReadyAfterCutoff == ~(ready /\ late)
====
