-------------------------- MODULE DaemonCleanup ---------------------------
EXTENDS TLC

CONSTANTS EarlyRelease, SkipDrainOnServiceError, PoolErrorWins
VARIABLES phase, receipts, cancelled, hasWriter, shown, exit
vars == <<phase, receipts, cancelled, hasWriter, shown, exit>>
Steps == {"jobs","joined","released","control","writer","watcher","stdout","pool"}
Outcomes == {"none","ok","err"}
ServiceFault ==
    CASE receipts.joined = "err" -> "join"
      [] receipts.released = "err" -> "release"
      [] receipts.jobs = "err" -> "job"
      [] receipts.control = "err" -> "control"
      [] OTHER -> "none"
ServeFault ==
    CASE receipts.watcher = "err" -> "watcher"
      [] ServiceFault # "none" -> ServiceFault
      [] receipts.writer = "err" -> "writer"
      [] receipts.stdout = "err" -> "stdout"
      [] OTHER -> "none"
NormalExit ==
    CASE ServeFault # "none" -> ServeFault
      [] receipts.pool = "err" -> "pool"
      [] cancelled -> "interrupt"
      [] OTHER -> "success"

Init ==
    /\ phase = "jobs"
    /\ receipts = [k \in Steps |-> "none"]
    /\ cancelled = FALSE
    /\ hasWriter \in BOOLEAN
    /\ shown = FALSE
    /\ exit = "none"

Take(from, to, values) ==
    /\ phase = from
    /\ phase' = to
    /\ \E o \in values: receipts' = [receipts EXCEPT ![from] = o]
    /\ UNCHANGED <<cancelled, hasWriter, shown, exit>>

ObserveSignal ==
    /\ phase \in {"jobs","joined","released","control","writer","watcher"}
    /\ ~cancelled
    /\ cancelled' = TRUE
    /\ UNCHANGED <<phase, receipts, hasWriter, shown, exit>>

Jobs ==
    Take("jobs", IF EarlyRelease THEN "released" ELSE "joined", {"ok","err"})
Join ==
    Take("joined", IF EarlyRelease THEN "control" ELSE "released", {"ok","err"})
Release ==
    Take("released", IF EarlyRelease THEN "joined" ELSE "control", {"ok","err"})
Control ==
    Take("control",
         IF SkipDrainOnServiceError /\
            (receipts.joined = "err" \/ receipts.released = "err" \/
             receipts.jobs = "err")
         THEN "watcher" ELSE "writer",
         {"ok","err"})
Drain == Take("writer", "watcher", IF hasWriter THEN {"ok","err"} ELSE {"ok"})
Watcher ==
    /\ phase = "watcher"
    /\ \E o \in {"ok","err"}:
        /\ receipts' = [receipts EXCEPT !.watcher = o]
        /\ phase' = IF o = "ok" /\ ServiceFault = "none" /\
                       receipts.writer = "ok" THEN "stdout" ELSE "pool"
    /\ UNCHANGED <<cancelled, hasWriter, shown, exit>>
EmitSummary ==
    /\ phase = "stdout"
    /\ phase' = "pool"
    /\ \E o \in {"ok","err"}:
        /\ receipts' = [receipts EXCEPT !.stdout = o]
        /\ shown' = (o = "ok")
    /\ UNCHANGED <<cancelled, hasWriter, exit>>
Pool == Take("pool", "exit", {"ok","err"})
Exit ==
    /\ phase = "exit"
    /\ phase' = "done"
    /\ exit' = IF PoolErrorWins /\ receipts.pool = "err" THEN "pool" ELSE NormalExit
    /\ UNCHANGED <<receipts, cancelled, hasWriter, shown>>

Next == Jobs \/ Join \/ Release \/ Control \/ Drain \/ Watcher \/ EmitSummary \/ Pool \/ Exit \/ ObserveSignal
Spec == Init /\ [][Next]_vars
ReleaseAfterJoin == receipts.released # "none" => receipts.joined # "none"
CleanupAttempted ==
    /\ receipts.watcher # "none" => receipts.writer # "none"
    /\ phase = "done" =>
       \A k \in (Steps \ {"stdout"}): receipts[k] # "none"
SafePublication ==
    shown => /\ receipts.stdout = "ok"
             /\ \A k \in (Steps \ {"stdout","pool"}): receipts[k] = "ok"
ExitMatches == phase = "done" => exit = NormalExit
NoPublishedThenPoolFailure == ~(shown /\ phase = "done" /\ exit = "pool")
============================================================================
