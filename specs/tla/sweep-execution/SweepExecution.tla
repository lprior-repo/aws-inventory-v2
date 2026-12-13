---- MODULE SweepExecution ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Workers, Roots, Parent, Child, PageCapacity, WorkerWidth,
          ResumeMode, PriorAvailable, FenceEnabled, ActivityAccountingGuard,
          GenerationLimit, LeaseDuration, ShutdownGrace

NoWorker == "no-worker"
AllScopes == Roots \cup {Child}
RunModes == {"Fresh", "IfPresent", "Required"}
RunStates == {"Selecting", "Seeding", "Draining", "Stopping", "Crashed", "Returned", "Rejected"}
WorkStates == {"Absent", "Pending", "Leased", "Done"}
WorkerStates == {"Dormant", "Active", "Waiting", "Exited"}
ProcessStates == {"Up", "Down"}
PagePhase == {"Staged", "Committed", "Failed"}
LeaseTokens == {<<w, s, g>> : w \in Workers, s \in AllScopes, g \in 1..GenerationLimit}

ASSUME /\ Workers # {}
       /\ Roots # {}
       /\ Parent \in Roots
       /\ Child \notin Roots
       /\ PageCapacity > 0
       /\ WorkerWidth > 0
       /\ GenerationLimit >= 2
       /\ LeaseDuration = 2
       /\ ShutdownGrace > 0
       /\ ResumeMode \in RunModes

VARIABLES runState, processState, sweepKind, cancelled, cancelIssued,
          queueState, expected, owner, generation, leaseUntil, remaining,
          terminalCount, clock, available, reserved, claimOut, localLeases,
          staged, committedLocal, failedLocal, queueEmpty, workerPhase,
          activityDone, notifyVersion, seenVersion, graceLeft, crashedOnce,
          staleWrite

vars == <<runState, processState, sweepKind, cancelled, cancelIssued,
          queueState, expected, owner, generation, leaseUntil, remaining,
          terminalCount, clock, available, reserved, claimOut, localLeases,
          staged, committedLocal, failedLocal, queueEmpty, workerPhase,
          activityDone, notifyVersion, seenVersion, graceLeft, crashedOnce,
          staleWrite>>

PriorIsSelected == ResumeMode # "Fresh" /\ PriorAvailable
InitialExpected == IF PriorIsSelected THEN AllScopes ELSE {}
InitialQueue == [s \in AllScopes |->
    IF PriorIsSelected
    THEN IF s = Parent THEN "Done" ELSE "Pending"
    ELSE "Absent"]
InitialTerminal == [s \in AllScopes |-> IF PriorIsSelected /\ s = Parent THEN 1 ELSE 0]
InitialRemaining == [s \in AllScopes |-> IF s = Parent /\ ~PriorIsSelected THEN 1 ELSE 0]

Init ==
    /\ runState = "Selecting"
    /\ processState = "Up"
    /\ sweepKind = "none"
    /\ cancelled = FALSE
    /\ cancelIssued = FALSE
    /\ queueState = InitialQueue
    /\ expected = InitialExpected
    /\ owner = [s \in AllScopes |-> NoWorker]
    /\ generation = [s \in AllScopes |-> 0]
    /\ leaseUntil = [s \in AllScopes |-> 0]
    /\ remaining = InitialRemaining
    /\ terminalCount = InitialTerminal
    /\ clock = 0
    /\ available = PageCapacity
    /\ reserved = [w \in Workers |-> 0]
    /\ claimOut = {}
    /\ localLeases = {}
    /\ staged = {}
    /\ committedLocal = {}
    /\ failedLocal = {}
    /\ queueEmpty = [w \in Workers |-> FALSE]
    /\ workerPhase = [w \in Workers |-> "Dormant"]
    /\ activityDone = FALSE
    /\ notifyVersion = 0
    /\ seenVersion = [w \in Workers |-> 0]
    /\ graceLeft = 0
    /\ crashedOnce = FALSE
    /\ staleWrite = FALSE

ActiveWorkers == {w \in Workers : workerPhase[w] = "Active"}
DormantWorkers == {w \in Workers : workerPhase[w] = "Dormant"}
LocalTokens(w) == {t \in localLeases : t[1] = w}
OutputTokens(w) == {t \in claimOut : t[1] = w}
EligibleScopes == {s \in AllScopes :
    queueState[s] = "Pending" \/ (queueState[s] = "Leased" /\ leaseUntil[s] <= clock)}
CurrentLease(t) ==
    /\ queueState[t[2]] = "Leased"
    /\ owner[t[2]] = t[1]
    /\ generation[t[2]] = t[3]
    /\ leaseUntil[t[2]] > clock
ReservedTotal == Cardinality({p \in (Workers \X (1..WorkerWidth)) : p[2] <= reserved[p[1]]})
OpenExpected == {s \in expected : queueState[s] # "Done"}
AllLocalStateClear == /\ localLeases = {}
                     /\ claimOut = {}
                     /\ ReservedTotal = 0
AllWorkersExited == \A w \in Workers : workerPhase[w] \in {"Dormant", "Exited"}
Latest(S) == CHOOSE e \in S : \A x \in S : x <= e

ChooseSweep ==
    /\ runState = "Selecting"
    /\ IF ResumeMode = "Fresh"
          THEN /\ runState' = "Seeding" /\ sweepKind' = "fresh"
          ELSE IF PriorAvailable
                  THEN /\ runState' = "Seeding" /\ sweepKind' = "resumed"
                  ELSE IF ResumeMode = "Required"
                          THEN /\ runState' = "Rejected" /\ sweepKind' = "none"
                          ELSE /\ runState' = "Seeding" /\ sweepKind' = "fresh"
    /\ UNCHANGED <<processState, cancelled, cancelIssued, queueState, expected,
                    owner, generation, leaseUntil, remaining, terminalCount,
                    clock, available, reserved, claimOut, localLeases, staged,
                    committedLocal, failedLocal, queueEmpty, workerPhase,
                    activityDone, notifyVersion, seenVersion, graceLeft,
                    crashedOnce, staleWrite>>

SeedRoots ==
    /\ runState = "Seeding"
    /\ queueState' = [s \in AllScopes |->
          IF s \in Roots /\ queueState[s] = "Absent" THEN "Pending" ELSE queueState[s]]
    /\ expected' = expected \cup Roots
    /\ remaining' = [s \in AllScopes |-> IF s = Parent /\ sweepKind = "fresh" THEN 1 ELSE remaining[s]]
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    owner, generation, leaseUntil, terminalCount, clock, available,
                    reserved, claimOut, localLeases, staged, committedLocal,
                    failedLocal, queueEmpty, workerPhase, activityDone,
                    notifyVersion, seenVersion, graceLeft, crashedOnce, staleWrite>>

BeginDrain ==
    /\ runState = "Seeding"
    /\ runState' = "Draining"
    /\ workerPhase' = [w \in Workers |-> "Active"]
    /\ activityDone' = FALSE
    /\ queueEmpty' = [w \in Workers |-> FALSE]
    /\ seenVersion' = [w \in Workers |-> notifyVersion]
    /\ UNCHANGED <<processState, sweepKind, cancelled, cancelIssued, queueState,
                    expected, owner, generation, leaseUntil, remaining,
                    terminalCount, clock, available, reserved, claimOut,
                    localLeases, staged, committedLocal, failedLocal,
                    notifyVersion, graceLeft, crashedOnce, staleWrite>>

Reserve(w) ==
    /\ runState = "Draining"
    /\ processState = "Up"
    /\ ~cancelled
    /\ workerPhase[w] = "Active"
    /\ ~queueEmpty[w]
    /\ available > 0
    /\ Cardinality(LocalTokens(w)) + reserved[w] + Cardinality(OutputTokens(w)) < WorkerWidth
    /\ available' = available - 1
    /\ reserved' = [reserved EXCEPT ![w] = @ + 1]
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil, remaining,
                    terminalCount, clock, claimOut, localLeases, staged,
                    committedLocal, failedLocal, queueEmpty, workerPhase,
                    activityDone, notifyVersion, seenVersion, graceLeft,
                    crashedOnce, staleWrite>>

ClaimBatch(w) ==
    /\ runState = "Draining"
    /\ processState = "Up"
    /\ ~cancelled
    /\ workerPhase[w] = "Active"
    /\ ~queueEmpty[w]
    /\ reserved[w] > 0
    /\ OutputTokens(w) = {}
    /\ LET room == WorkerWidth - Cardinality(LocalTokens(w))
           eligible == {s \in EligibleScopes : generation[s] < GenerationLimit}
           limit == IF reserved[w] < room THEN reserved[w] ELSE room
       IN \E batch \in SUBSET eligible :
            /\ batch # {}
            /\ Cardinality(batch) <= limit
            /\ queueState' = [s \in AllScopes |-> IF s \in batch THEN "Leased" ELSE queueState[s]]
            /\ owner' = [s \in AllScopes |-> IF s \in batch THEN w ELSE owner[s]]
            /\ generation' = [s \in AllScopes |-> IF s \in batch THEN generation[s] + 1 ELSE generation[s]]
            /\ leaseUntil' = [s \in AllScopes |-> IF s \in batch THEN clock + LeaseDuration ELSE leaseUntil[s]]
            /\ claimOut' = claimOut \cup {<<w, s, generation[s] + 1>> : s \in batch}
            /\ queueEmpty' = [queueEmpty EXCEPT ![w] = FALSE]
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    expected, remaining, terminalCount, clock, available, reserved,
                    localLeases, staged, committedLocal, failedLocal,
                    workerPhase, activityDone, notifyVersion, seenVersion,
                    graceLeft, crashedOnce, staleWrite>>

ClaimEmpty(w) ==
    /\ runState = "Draining"
    /\ processState = "Up"
    /\ ~cancelled
    /\ workerPhase[w] = "Active"
    /\ ~queueEmpty[w]
    /\ reserved[w] > 0
    /\ OutputTokens(w) = {}
    /\ EligibleScopes = {}
    /\ queueEmpty' = [queueEmpty EXCEPT ![w] = (LocalTokens(w) = {})]
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil, remaining,
                    terminalCount, clock, available, reserved, claimOut, localLeases,
                    staged, committedLocal, failedLocal, workerPhase, activityDone,
                    notifyVersion, seenVersion, graceLeft, crashedOnce, staleWrite>>

ClaimGenerationOverflow(w) ==
    /\ runState = "Draining"
    /\ processState = "Up"
    /\ ~cancelled
    /\ workerPhase[w] = "Active"
    /\ ~queueEmpty[w]
    /\ reserved[w] > 0
    /\ OutputTokens(w) = {}
    /\ {s \in EligibleScopes : generation[s] >= GenerationLimit} # {}
    /\ cancelled' = TRUE
    /\ cancelIssued' = TRUE
    /\ runState' = "Stopping"
    /\ graceLeft' = ShutdownGrace
    /\ UNCHANGED <<processState, sweepKind, queueState, expected, owner,
                    generation, leaseUntil, remaining, terminalCount, clock,
                    available, reserved, claimOut, localLeases, staged,
                    committedLocal, failedLocal, queueEmpty, workerPhase,
                    activityDone, notifyVersion, seenVersion, crashedOnce,
                    staleWrite>>

Admit(t) ==
    /\ t \in claimOut
    /\ reserved[t[1]] > 0
    /\ claimOut' = claimOut \ {t}
    /\ localLeases' = localLeases \cup {t}
    /\ reserved' = [reserved EXCEPT ![t[1]] = @ - 1]
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil, remaining,
                    terminalCount, clock, available, staged,
                    committedLocal, failedLocal, queueEmpty, workerPhase,
                    activityDone, notifyVersion, seenVersion, graceLeft,
                    crashedOnce, staleWrite>>

DropUnused(w) ==
    /\ reserved[w] > 0
    /\ OutputTokens(w) = {}
    /\ (queueEmpty[w] \/ cancelled)
    /\ available' = available + reserved[w]
    /\ reserved' = [reserved EXCEPT ![w] = 0]
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil, remaining,
                    terminalCount, clock, claimOut, localLeases, staged,
                    committedLocal, failedLocal, queueEmpty, workerPhase,
                    activityDone, notifyVersion, seenVersion, graceLeft,
                    crashedOnce, staleWrite>>

Stage(t) ==
    /\ runState \in {"Draining", "Stopping"}
    /\ processState = "Up"
    /\ t \in localLeases
    /\ t \notin staged \cup committedLocal \cup failedLocal
    /\ (~cancelled \/ graceLeft > 0)
    /\ staged' = staged \cup {t}
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil, remaining,
                    terminalCount, clock, available, reserved, claimOut,
                    localLeases, committedLocal, failedLocal, queueEmpty,
                    workerPhase, activityDone, notifyVersion, seenVersion,
                    graceLeft, crashedOnce, staleWrite>>

Renew(t) ==
    /\ runState \in {"Draining", "Stopping"}
    /\ processState = "Up"
    /\ t \in localLeases
    /\ CurrentLease(t)
    /\ (~cancelled \/ graceLeft > 0)
    /\ leaseUntil' = [leaseUntil EXCEPT ![t[2]] = clock + LeaseDuration]
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, remaining,
                    terminalCount, clock, available, reserved, claimOut,
                    localLeases, staged, committedLocal, failedLocal,
                    queueEmpty, workerPhase, activityDone, notifyVersion,
                    seenVersion, graceLeft, crashedOnce, staleWrite>>

CommitPage(t) ==
    /\ runState \in {"Draining", "Stopping"}
    /\ processState = "Up"
    /\ t \in staged
    /\ (~cancelled \/ graceLeft > 0)
    /\ (~FenceEnabled \/ CurrentLease(t))
    /\ LET s == t[2]
           final == remaining[s] = 0
           addChild == final /\ s = Parent /\ Child \notin expected
       IN /\ staged' = staged \ {t}
          /\ remaining' = [remaining EXCEPT ![s] = IF final THEN @ ELSE @ - 1]
          /\ queueState' = [x \in AllScopes |->
                IF x = s /\ final THEN "Done"
                ELSE IF x = Child /\ addChild THEN "Pending"
                ELSE queueState[x]]
          /\ expected' = IF addChild THEN expected \cup {Child} ELSE expected
          /\ owner' = [x \in AllScopes |-> IF x = s /\ final THEN NoWorker ELSE owner[x]]
          /\ terminalCount' = [x \in AllScopes |-> IF x = s /\ final THEN terminalCount[x] + 1 ELSE terminalCount[x]]
          /\ committedLocal' = IF final THEN committedLocal \cup {t} ELSE committedLocal
          /\ notifyVersion' = IF addChild THEN notifyVersion + 1 ELSE notifyVersion
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    generation, leaseUntil, clock, available, reserved,
                    claimOut, localLeases, failedLocal, queueEmpty,
                    workerPhase, activityDone, seenVersion, graceLeft,
                    crashedOnce>>
    /\ staleWrite' = (staleWrite \/ (FenceEnabled = FALSE /\ ~CurrentLease(t)))

FinishScope(t) ==
    /\ runState \in {"Draining", "Stopping"}
    /\ processState = "Up"
    /\ t \in staged
    /\ (~cancelled \/ graceLeft > 0)
    /\ (~FenceEnabled \/ CurrentLease(t))
    /\ LET s == t[2]
       IN /\ staged' = staged \ {t}
          /\ queueState' = [queueState EXCEPT ![s] = "Done"]
          /\ owner' = [owner EXCEPT ![s] = NoWorker]
          /\ terminalCount' = [terminalCount EXCEPT ![s] = @ + 1]
          /\ committedLocal' = committedLocal \cup {t}
          /\ staleWrite' = (staleWrite \/ (FenceEnabled = FALSE /\ ~CurrentLease(t)))
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    expected, generation, leaseUntil, remaining, clock, available,
                    reserved, claimOut, localLeases, failedLocal, queueEmpty,
                    workerPhase, activityDone, notifyVersion, seenVersion,
                    graceLeft, crashedOnce>>

RejectStale(t) ==
    /\ runState \in {"Draining", "Stopping"}
    /\ processState = "Up"
    /\ FenceEnabled
    /\ t \in staged
    /\ ~CurrentLease(t)
    /\ staged' = staged \ {t}
    /\ failedLocal' = failedLocal \cup {t}
    /\ cancelled' = TRUE
    /\ cancelIssued' = TRUE
    /\ runState' = "Stopping"
    /\ graceLeft' = ShutdownGrace
    /\ UNCHANGED <<processState, sweepKind, queueState, expected, owner,
                    generation, leaseUntil, remaining, terminalCount, clock,
                    available, reserved, claimOut, localLeases, committedLocal,
                    queueEmpty, workerPhase, activityDone, notifyVersion,
                    seenVersion, crashedOnce, staleWrite>>

ReleaseLocal(t) ==
    /\ t \in localLeases
    /\ (cancelled \/ t \in failedLocal \/ t \in committedLocal)
    /\ LET s == t[2]
           releaseCurrent == CurrentLease(t)
       IN /\ queueState' = [queueState EXCEPT ![s] = IF releaseCurrent THEN "Pending" ELSE @]
          /\ owner' = [owner EXCEPT ![s] = IF releaseCurrent THEN NoWorker ELSE @]
          /\ leaseUntil' = [leaseUntil EXCEPT ![s] = IF releaseCurrent THEN 0 ELSE @]
    /\ localLeases' = localLeases \ {t}
    /\ staged' = staged \ {t}
    /\ committedLocal' = committedLocal \ {t}
    /\ failedLocal' = failedLocal \ {t}
    /\ available' = available + 1
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    expected, generation, remaining, terminalCount, clock,
                    reserved, claimOut, queueEmpty, workerPhase, activityDone,
                    notifyVersion, seenVersion, graceLeft, crashedOnce, staleWrite>>

FinishPass(w) ==
    /\ runState \in {"Draining", "Stopping"}
    /\ workerPhase[w] = "Active"
    /\ LocalTokens(w) = {}
    /\ OutputTokens(w) = {}
    /\ reserved[w] = 0
    /\ (queueEmpty[w] \/ cancelled)
    /\ LET lastActive == Cardinality(ActiveWorkers) = 1
           premature == ~ActivityAccountingGuard /\ ~lastActive
           wakeDone == lastActive
       IN /\ workerPhase' = [workerPhase EXCEPT ![w] =
                IF cancelled \/ lastActive \/ premature THEN "Exited" ELSE "Waiting"]
          /\ activityDone' = IF premature THEN TRUE ELSE lastActive
          /\ notifyVersion' = IF wakeDone THEN notifyVersion + 1 ELSE notifyVersion
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil,
                    remaining, terminalCount, clock, available, reserved,
                    claimOut, localLeases, staged, committedLocal, failedLocal,
                    queueEmpty, seenVersion, graceLeft, crashedOnce, staleWrite>>

Reenter(w) ==
    /\ runState = "Draining"
    /\ ~cancelled
    /\ workerPhase[w] = "Waiting"
    /\ ~activityDone
    /\ notifyVersion > seenVersion[w]
    /\ workerPhase' = [workerPhase EXCEPT ![w] = "Active"]
    /\ activityDone' = FALSE
    /\ queueEmpty' = [queueEmpty EXCEPT ![w] = FALSE]
    /\ seenVersion' = [seenVersion EXCEPT ![w] = notifyVersion]
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil,
                    remaining, terminalCount, clock, available, reserved,
                    claimOut, localLeases, staged, committedLocal, failedLocal,
                    notifyVersion, graceLeft, crashedOnce, staleWrite>>

WakeDone(w) ==
    /\ workerPhase[w] = "Waiting"
    /\ activityDone
    /\ workerPhase' = [workerPhase EXCEPT ![w] = "Exited"]
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil,
                    remaining, terminalCount, clock, available, reserved,
                    claimOut, localLeases, staged, committedLocal, failedLocal,
                    queueEmpty, activityDone, notifyVersion, seenVersion,
                    graceLeft, crashedOnce, staleWrite>>

StopWaiting(w) ==
    /\ cancelled
    /\ workerPhase[w] = "Waiting"
    /\ workerPhase' = [workerPhase EXCEPT ![w] = "Exited"]
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil,
                    remaining, terminalCount, clock, available, reserved,
                    claimOut, localLeases, staged, committedLocal, failedLocal,
                    queueEmpty, activityDone, notifyVersion, seenVersion,
                    graceLeft, crashedOnce, staleWrite>>

Cancel ==
    /\ runState = "Draining"
    /\ processState = "Up"
    /\ ~cancelIssued
    /\ cancelled' = TRUE
    /\ cancelIssued' = TRUE
    /\ runState' = "Stopping"
    /\ graceLeft' = ShutdownGrace
    /\ UNCHANGED <<processState, sweepKind, queueState, expected, owner,
                    generation, leaseUntil, remaining, terminalCount, clock,
                    available, reserved, claimOut, localLeases, staged,
                    committedLocal, failedLocal, queueEmpty, workerPhase,
                    activityDone, notifyVersion, seenVersion, crashedOnce, staleWrite>>

AdvanceClock ==
    /\ processState = "Up"
    /\ clock = 0
    /\ clock' = 2
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil,
                    remaining, terminalCount, available, reserved, claimOut,
                    localLeases, staged, committedLocal, failedLocal, queueEmpty,
                    workerPhase, activityDone, notifyVersion, seenVersion,
                    graceLeft, crashedOnce, staleWrite>>

SpendGrace ==
    /\ cancelled
    /\ graceLeft > 0
    /\ graceLeft' = graceLeft - 1
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil,
                    remaining, terminalCount, clock, available, reserved,
                    claimOut, localLeases, staged, committedLocal, failedLocal,
                    queueEmpty, workerPhase, activityDone, notifyVersion,
                    seenVersion, crashedOnce, staleWrite>>

ShutdownTimeout(w) ==
    /\ runState = "Stopping"
    /\ processState = "Up"
    /\ graceLeft = 0
    /\ workerPhase[w] = "Active"
    /\ OutputTokens(w) = {}
    /\ workerPhase' = [workerPhase EXCEPT ![w] = "Exited"]
    /\ available' = available + reserved[w]
    /\ reserved' = [reserved EXCEPT ![w] = 0]
    /\ staged' = staged \ LocalTokens(w)
    /\ activityDone' = (ActiveWorkers \ {w} = {})
    /\ notifyVersion' = IF activityDone' THEN notifyVersion + 1 ELSE notifyVersion
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil,
                    remaining, terminalCount, clock, claimOut, localLeases,
                    committedLocal, failedLocal, queueEmpty, seenVersion,
                    graceLeft, crashedOnce, staleWrite>>

WorkerCrash(w) ==
    /\ runState = "Draining"
    /\ processState = "Up"
    /\ ~crashedOnce
    /\ workerPhase[w] = "Active"
    /\ cancelled' = TRUE
    /\ cancelIssued' = TRUE
    /\ runState' = "Stopping"
    /\ failedLocal' = failedLocal \cup LocalTokens(w)
    /\ UNCHANGED <<processState, sweepKind, queueState, expected, owner,
                    generation, leaseUntil, remaining, terminalCount, clock,
                    available, reserved, claimOut, localLeases, staged,
                    committedLocal, queueEmpty, workerPhase, activityDone,
                    notifyVersion, seenVersion, graceLeft, crashedOnce,
                    staleWrite>>

ProcessCrash ==
    /\ runState \in {"Draining", "Stopping"}
    /\ processState = "Up"
    /\ ~crashedOnce
    /\ processState' = "Down"
    /\ runState' = "Crashed"
    /\ cancelled' = TRUE
    /\ workerPhase' = [w \in Workers |-> "Exited"]
    /\ activityDone' = TRUE
    /\ available' = PageCapacity
    /\ reserved' = [w \in Workers |-> 0]
    /\ claimOut' = {}
    /\ localLeases' = {}
    /\ staged' = {}
    /\ committedLocal' = {}
    /\ failedLocal' = {}
    /\ crashedOnce' = TRUE
    /\ UNCHANGED <<sweepKind, cancelIssued, queueState, expected, owner,
                    generation, leaseUntil, remaining, terminalCount, clock,
                    queueEmpty, notifyVersion, seenVersion, graceLeft, staleWrite>>

WaitForExpiry ==
    /\ processState = "Down"
    /\ LET expiries == {leaseUntil[s] : s \in {x \in AllScopes : queueState[x] = "Leased"}}
       IN /\ expiries # {}
          /\ clock < Latest(expiries)
          /\ clock' = Latest(expiries)
    /\ UNCHANGED <<runState, processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil,
                    remaining, terminalCount, available, reserved, claimOut,
                    localLeases, staged, committedLocal, failedLocal,
                    queueEmpty, workerPhase, activityDone, notifyVersion,
                    seenVersion, graceLeft, crashedOnce, staleWrite>>

Restart ==
    /\ runState = "Crashed"
    /\ processState = "Down"
    /\ ResumeMode # "Fresh"
    /\ \A s \in AllScopes : queueState[s] # "Leased" \/ leaseUntil[s] <= clock
    /\ processState' = "Up"
    /\ runState' = "Seeding"
    /\ sweepKind' = "resumed"
    /\ cancelled' = FALSE
    /\ available' = PageCapacity
    /\ reserved' = [w \in Workers |-> 0]
    /\ claimOut' = {}
    /\ localLeases' = {}
    /\ staged' = {}
    /\ committedLocal' = {}
    /\ failedLocal' = {}
    /\ workerPhase' = [w \in Workers |-> "Dormant"]
    /\ activityDone' = FALSE
    /\ queueEmpty' = [w \in Workers |-> FALSE]
    /\ notifyVersion' = 0
    /\ seenVersion' = [w \in Workers |-> 0]
    /\ graceLeft' = 0
    /\ UNCHANGED <<cancelIssued, queueState, expected, owner, generation,
                    leaseUntil, remaining, terminalCount, clock, crashedOnce,
                    staleWrite>>

ReturnNormal ==
    /\ runState = "Draining"
    /\ processState = "Up"
    /\ activityDone
    /\ OpenExpected = {}
    /\ AllLocalStateClear
    /\ AllWorkersExited
    /\ runState' = "Returned"
    /\ UNCHANGED <<processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil,
                    remaining, terminalCount, clock, available, reserved,
                    claimOut, localLeases, staged, committedLocal, failedLocal,
                    queueEmpty, workerPhase, activityDone, notifyVersion,
                    seenVersion, graceLeft, crashedOnce, staleWrite>>

ReturnCancelled ==
    /\ runState = "Stopping"
    /\ processState = "Up"
    /\ AllWorkersExited
    /\ AllLocalStateClear
    /\ runState' = "Returned"
    /\ UNCHANGED <<processState, sweepKind, cancelled, cancelIssued,
                    queueState, expected, owner, generation, leaseUntil,
                    remaining, terminalCount, clock, available, reserved,
                    claimOut, localLeases, staged, committedLocal, failedLocal,
                    queueEmpty, workerPhase, activityDone, notifyVersion,
                    seenVersion, graceLeft, crashedOnce, staleWrite>>

Next ==
    \/ ChooseSweep
    \/ SeedRoots
    \/ BeginDrain
    \/ \E w \in Workers : Reserve(w)
    \/ \E w \in Workers : ClaimBatch(w)
    \/ \E w \in Workers : ClaimEmpty(w)
    \/ \E w \in Workers : ClaimGenerationOverflow(w)
    \/ \E t \in LeaseTokens : Admit(t)
    \/ \E w \in Workers : DropUnused(w)
    \/ \E t \in LeaseTokens : Stage(t)
    \/ \E t \in LeaseTokens : Renew(t)
    \/ \E t \in LeaseTokens : CommitPage(t)
    \/ \E t \in LeaseTokens : FinishScope(t)
    \/ \E t \in LeaseTokens : RejectStale(t)
    \/ \E t \in LeaseTokens : ReleaseLocal(t)
    \/ \E w \in Workers : FinishPass(w)
    \/ \E w \in Workers : Reenter(w)
    \/ \E w \in Workers : WakeDone(w)
    \/ \E w \in Workers : StopWaiting(w)
    \/ Cancel
    \/ AdvanceClock
    \/ SpendGrace
    \/ \E w \in Workers : ShutdownTimeout(w)
    \/ \E w \in Workers : WorkerCrash(w)
    \/ ProcessCrash
    \/ WaitForExpiry
    \/ Restart
    \/ ReturnNormal
    \/ ReturnCancelled
    \/ IF runState \in {"Returned", "Rejected"} THEN UNCHANGED vars ELSE FALSE

TypeOK ==
    /\ runState \in RunStates
    /\ processState \in ProcessStates
    /\ sweepKind \in {"none", "fresh", "resumed"}
    /\ cancelled \in BOOLEAN
    /\ cancelIssued \in BOOLEAN
    /\ queueState \in [AllScopes -> WorkStates]
    /\ expected \subseteq AllScopes
    /\ owner \in [AllScopes -> (Workers \cup {NoWorker})]
    /\ generation \in [AllScopes -> 0..GenerationLimit]
    /\ leaseUntil \in [AllScopes -> 0..(2 * GenerationLimit + LeaseDuration)]
    /\ remaining \in [AllScopes -> 0..1]
    /\ terminalCount \in [AllScopes -> 0..2]
    /\ clock \in 0..(2 * GenerationLimit + LeaseDuration)
    /\ available \in 0..PageCapacity
    /\ reserved \in [Workers -> 0..WorkerWidth]
    /\ claimOut \subseteq LeaseTokens
    /\ localLeases \subseteq LeaseTokens
    /\ staged \subseteq localLeases
    /\ committedLocal \subseteq localLeases
    /\ failedLocal \subseteq localLeases
    /\ queueEmpty \in [Workers -> BOOLEAN]
    /\ workerPhase \in [Workers -> WorkerStates]
    /\ activityDone \in BOOLEAN
    /\ notifyVersion \in 0..(2 * Cardinality(AllScopes) + 2)
    /\ seenVersion \in [Workers -> 0..(2 * Cardinality(AllScopes) + 2)]
    /\ graceLeft \in 0..ShutdownGrace
    /\ crashedOnce \in BOOLEAN
    /\ staleWrite \in BOOLEAN

PermitConservation == available + ReservedTotal + Cardinality(localLeases) = PageCapacity

LeaseOwnership ==
    \A s \in AllScopes :
        (queueState[s] = "Leased" => owner[s] \in Workers)
        /\ (queueState[s] \in {"Absent", "Pending", "Done"} => owner[s] = NoWorker)

NoLostScopes ==
    /\ expected \subseteq {s \in AllScopes : queueState[s] \in {"Pending", "Leased", "Done"}}
    /\ \A s \in AllScopes : queueState[s] # "Absent" => s \in expected

NoDoubleSettlement == \A s \in AllScopes : terminalCount[s] <= 1
NoStaleWrites == ~staleWrite
ActivityAccounting ==
    (runState \in {"Draining", "Stopping"} => activityDone = (ActiveWorkers = {}))
NoPrematureDrain ==
    (runState = "Draining" /\ activityDone => OpenExpected = {})
DrainReturnsOnlyAfterCompletion ==
    (runState = "Returned" /\ ~cancelled => OpenExpected = {})
ResumePreservesPriorScopes ==
    (sweepKind = "resumed" => AllScopes \subseteq expected)
NoEffectsAfterReturn ==
    (runState = "Returned" => localLeases = {} /\ claimOut = {} /\ ReservedTotal = 0)

Safety ==
    /\ TypeOK
    /\ PermitConservation
    /\ LeaseOwnership
    /\ NoLostScopes
    /\ NoDoubleSettlement
    /\ NoStaleWrites
    /\ ActivityAccounting
    /\ NoPrematureDrain
    /\ DrainReturnsOnlyAfterCompletion
    /\ ResumePreservesPriorScopes
    /\ NoEffectsAfterReturn

DrainTerminates == <> (runState \in {"Returned", "Rejected"})
ShutdownTerminates == (cancelIssued => <> (runState = "Returned"))

Spec == Init /\ [][Next]_vars

FairSpec == Spec
    /\ WF_vars(ChooseSweep)
    /\ WF_vars(SeedRoots)
    /\ WF_vars(BeginDrain)
    /\ \A w \in Workers :
          /\ WF_vars(Reserve(w))
          /\ WF_vars(ClaimBatch(w) \/ ClaimEmpty(w) \/ ClaimGenerationOverflow(w))
          /\ WF_vars(FinishPass(w))
          /\ WF_vars(Reenter(w))
          /\ WF_vars(WakeDone(w) \/ StopWaiting(w))
          /\ WF_vars(ShutdownTimeout(w))
          /\ WF_vars(WorkerCrash(w))
    /\ \A t \in LeaseTokens :
          /\ WF_vars(Admit(t))
          /\ WF_vars(Stage(t))
          /\ WF_vars(Renew(t))
          /\ WF_vars(CommitPage(t) \/ FinishScope(t) \/ RejectStale(t))
          /\ WF_vars(ReleaseLocal(t))
    /\ \A worker \in Workers : WF_vars(DropUnused(worker))
    /\ WF_vars(Cancel)
    /\ WF_vars(AdvanceClock)
    /\ WF_vars(SpendGrace)
    /\ WF_vars(ProcessCrash)
    /\ WF_vars(WaitForExpiry)
    /\ WF_vars(Restart)
    /\ WF_vars(ReturnNormal \/ ReturnCancelled)

LiveSpec == FairSpec
THEOREM LiveSpec => DrainTerminates /\ ShutdownTerminates
====
