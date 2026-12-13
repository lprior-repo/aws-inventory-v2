---- MODULE Writer ----
EXTENDS Naturals, FiniteSets, Sequences, TLC

CONSTANTS
    Items,
    Lanes,
    ItemA,
    ItemB,
    LaneA,
    LaneB,
    ScopeA,
    ScopeB,
    SpreadItems,
    QueueCapacity,
    PayloadCapacity,
    BatchLimit,
    BatchByteLimit,
    MaxLockAttempts,
    MaxGeneration,
    FenceCheckEnabled,
    FleetCheckEnabled

ASSUME Items \subseteq {ItemA, ItemB} /\ Items # {}
ASSUME Lanes \subseteq {LaneA, LaneB} /\ Lanes # {}
ASSUME ScopeA # ScopeB
ASSUME SpreadItems \in BOOLEAN
ASSUME QueueCapacity \in Nat \ {0}
ASSUME PayloadCapacity \in Nat \ {0}
ASSUME BatchLimit \in Nat \ {0}
ASSUME BatchByteLimit \in Nat \ {0}
ASSUME MaxLockAttempts \in Nat \ {0}
ASSUME MaxGeneration \in Nat \ {1}
ASSUME FenceCheckEnabled \in BOOLEAN
ASSUME FleetCheckEnabled \in BOOLEAN

LaneOf == [i \in Items |-> IF SpreadItems /\ i = ItemB THEN LaneB ELSE LaneA]
ScopeOf == [i \in Items |-> IF i = ItemA THEN ScopeA ELSE ScopeB]


NoCommand == [kind |-> "none", id |-> ItemA]
NoOutcome == "no-outcome"
NoAck == "no-ack"
Range(sequence) == {sequence[index] : index \in 1..Len(sequence)}

WorkCmd(i) == [kind |-> "work", id |-> i]
BarrierCmd(l) == [kind |-> "barrier", id |-> l]
CmdLane(c) == IF c.kind = "work" THEN LaneOf[c.id] ELSE c.id
Commands == {WorkCmd(i) : i \in Items} \cup {BarrierCmd(l) : l \in Lanes}

AdmissionStates == {"offered", "lane", "bytes", "slot", "accepted", "queued",
                    "batch", "pending", "terminal", "cancelled"}
ReportStates == {NoOutcome, "committed", "rejected", "ambiguous", "aborted"}
WorkerStates == {"idle", "gather", "ready", "validating", "reject-ready", "locked", "committing",
                 "replying", "isolate-ready", "failed", "stopped"}
BarrierStates == {"none", "lane", "slot", "queued", "pending", "done", "cancelled"}
BarrierResults == {"not-requested", "waiting", "ok", "error", "timeout"}

VARIABLE state
vars == <<state>>

Init ==
    state =
        [ closing |-> FALSE,
          ownerAlive |-> TRUE,
          drainRequested |-> FALSE,
          graceExpired |-> FALSE,
          drained |-> FALSE,
          loc |-> [i \in Items |-> "offered"],
          accepted |-> {},
          reported |-> [i \in Items |-> NoOutcome],
          reportCount |-> [i \in Items |-> 0],
          ticketOpen |-> [i \in Items |-> TRUE],
          byteHeld |-> {},
          queue |-> [l \in Lanes |-> <<>>],
          slotHolders |-> {},
          batch |-> [l \in Lanes |-> <<>>],
          pending |-> [l \in Lanes |-> NoCommand],
          worker |-> [l \in Lanes |-> "idle"],
          receiverClosed |-> [l \in Lanes |-> FALSE],
          timerDue |-> [l \in Lanes |-> FALSE],
          barrier |-> [l \in Lanes |-> "none"],
          barrierResult |-> [l \in Lanes |-> "not-requested"],
          durable |-> {},
          leaseExpired |-> [i \in Items |-> FALSE],
          currentGeneration |-> [i \in Items |-> 1],
          writeGeneration |-> [i \in Items |-> 0],
          fenceChecked |-> {},
          txItems |-> [l \in Lanes |-> <<>>],
          txCursor |-> [l \in Lanes |-> 1],
          txStaged |-> [l \in Lanes |-> {}],
          txLocked |-> {},
          txAttempt |-> [l \in Lanes |-> 0],
          fallbackIndex |-> [l \in Lanes |-> 0],
          ackShape |-> [l \in Lanes |-> NoAck],
          backendBlocked |-> [l \in Lanes |-> FALSE],
          accountOutstanding |-> 0,
          accountUncertain |-> FALSE,
          accountFlush |-> "idle",
          fleetEpoch |-> 1,
          oldFleetAdmitted |-> FALSE,
          oldFleetRejected |-> FALSE,
          workerError |-> [l \in Lanes |-> FALSE],
          joined |-> [l \in Lanes |-> FALSE],
          workerFailures |-> 0 ]

LaneUsage(l) == Cardinality({c \in state.slotHolders : CmdLane(c) = l})
ChannelUsed(l) ==
    Len(state.queue[l])
    + Cardinality({i \in Items : LaneOf[i] = l /\ state.loc[i] \in {"slot", "accepted"}})
    + IF state.barrier[l] = "slot" THEN 1 ELSE 0
AllQueued == UNION {Range(state.queue[l]) : l \in Lanes}
QueuedItems == {i \in Items : WorkCmd(i) \in AllQueued}
BatchedItems == UNION {Range(state.batch[l]) : l \in Lanes}
PendingItems == {i \in Items : \E l \in Lanes : state.pending[l] = WorkCmd(i)}
NoOutcomeItems == {i \in Items : state.reported[i] = NoOutcome}
UnreportedOwned(l) ==
    {i \in Items : LaneOf[i] = l /\ state.reported[i] = NoOutcome
       /\ (state.loc[i] \in {"accepted", "queued", "batch", "pending"})}
NoSendPermit(l) ==
    Cardinality({i \in Items : LaneOf[i] = l /\ state.loc[i] \in {"slot", "accepted"}}) = 0
    /\ state.barrier[l] # "slot"
BatchBytes(l) == Len(state.batch[l])
BatchScopes(l) == {ScopeOf[i] : i \in Range(state.batch[l])}
BatchFits(l, i) ==
    Len(state.batch[l]) < BatchLimit
    /\ BatchBytes(l) + 1 <= BatchByteLimit
    /\ ScopeOf[i] \notin BatchScopes(l)
FencePass(l) ==
    \A i \in Range(state.txItems[l]) :
        state.currentGeneration[i] = 1 /\ ~state.leaseExpired[i]

ReportMap(old, ids, outcome) ==
    [i \in Items |-> IF i \in ids THEN outcome ELSE old[i]]
CountMap(old, ids) ==
    [i \in Items |-> IF i \in ids THEN old[i] + 1 ELSE old[i]]
GenerationMap(old, s, ids) ==
    [i \in Items |-> IF i \in ids THEN s.currentGeneration[i] ELSE old[i]]

Settle(s, ids, outcome) ==
    [s EXCEPT
        !.reported = ReportMap(@, ids, outcome),
        !.reportCount = CountMap(@, ids),
        !.loc = [i \in Items |-> IF i \in ids THEN "terminal" ELSE s.loc[i]],
        !.byteHeld = @ \ ids,
        !.slotHolders = @ \ {WorkCmd(i) : i \in ids},
        !.accountOutstanding = @ - Cardinality(ids),
        !.accountUncertain = @ \/ (outcome \in {"ambiguous", "aborted"})]

MarkDurable(s, l) ==
    [s EXCEPT
        !.durable = @ \cup Range(s.txItems[l]),
        !.writeGeneration = GenerationMap(@, s, Range(s.txItems[l])),
        !.txLocked = @ \ Range(s.txItems[l])]

ClearTx(s, l) ==
    [s EXCEPT
        !.txItems[l] = <<>>,
        !.txCursor[l] = 1,
        !.txStaged[l] = {},
        !.txLocked = @ \ Range(s.txItems[l]),
        !.txAttempt[l] = 0,
        !.ackShape[l] = NoAck,
        !.backendBlocked[l] = FALSE]

FinishBatch(s, l) ==
    [s EXCEPT
        !.worker[l] = "idle",
        !.batch[l] = <<>>,
        !.fallbackIndex[l] = 0,
        !.timerDue[l] = FALSE]

AdvanceFallback(s, l) ==
    [s EXCEPT
        !.worker[l] = "isolate-ready",
        !.fallbackIndex[l] = @ + 1]

TypeOK ==
    /\ state.closing \in BOOLEAN
    /\ state.ownerAlive \in BOOLEAN
    /\ state.drainRequested \in BOOLEAN
    /\ state.graceExpired \in BOOLEAN
    /\ state.drained \in BOOLEAN
    /\ state.loc \in [Items -> AdmissionStates]
    /\ state.accepted \subseteq Items
    /\ state.reported \in [Items -> ReportStates]
    /\ state.reportCount \in [Items -> 0..1]
    /\ state.ticketOpen \in [Items -> BOOLEAN]
    /\ state.byteHeld \subseteq Items
    /\ state.queue \in [Lanes -> Seq(Commands)]
    /\ state.slotHolders \subseteq Commands
    /\ state.batch \in [Lanes -> Seq(Items)]
    /\ state.pending \in [Lanes -> (Commands \cup {NoCommand})]
    /\ state.worker \in [Lanes -> WorkerStates]
    /\ state.receiverClosed \in [Lanes -> BOOLEAN]
    /\ state.timerDue \in [Lanes -> BOOLEAN]
    /\ state.barrier \in [Lanes -> BarrierStates]
    /\ state.barrierResult \in [Lanes -> BarrierResults]
    /\ state.durable \subseteq Items
    /\ state.leaseExpired \in [Items -> BOOLEAN]
    /\ state.currentGeneration \in [Items -> 1..MaxGeneration]
    /\ state.writeGeneration \in [Items -> 0..MaxGeneration]
    /\ state.fenceChecked \subseteq Items
    /\ state.txItems \in [Lanes -> Seq(Items)]
    /\ state.txCursor \in [Lanes -> 1..(BatchLimit + 1)]
    /\ state.txStaged \in [Lanes -> SUBSET Items]
    /\ state.txLocked \subseteq Items
    /\ state.txAttempt \in [Lanes -> 0..MaxLockAttempts]
    /\ state.fallbackIndex \in [Lanes -> 0..(BatchLimit + 1)]
    /\ state.ackShape \in [Lanes -> ({NoAck, "good", "bad"})]
    /\ state.backendBlocked \in [Lanes -> BOOLEAN]
    /\ state.accountOutstanding \in 0..Cardinality(Items)
    /\ state.accountUncertain \in BOOLEAN
    /\ state.accountFlush \in {"idle", "waiting", "ok", "error", "timeout"}
    /\ state.fleetEpoch \in {1, 2}
    /\ state.oldFleetAdmitted \in BOOLEAN
    /\ state.oldFleetRejected \in BOOLEAN
    /\ state.workerError \in [Lanes -> BOOLEAN]
    /\ state.joined \in [Lanes -> BOOLEAN]
    /\ state.workerFailures \in 0..Cardinality(Lanes)

ReserveLane(i) ==
    LET l == LaneOf[i]
    IN /\ state.loc[i] = "offered"
       /\ ~state.closing
       /\ LaneUsage(l) < QueueCapacity
       /\ state' = [state EXCEPT
            !.loc[i] = "lane",
            !.slotHolders = @ \cup {WorkCmd(i)}]

ReserveBytes(i) ==
    LET l == LaneOf[i]
    IN /\ state.loc[i] = "lane"
       /\ ~state.closing
       /\ Cardinality(state.byteHeld) < PayloadCapacity
       /\ state' = [state EXCEPT
            !.loc[i] = "bytes",
            !.byteHeld = @ \cup {i}]

AcquireChannelSlot(i) ==
    LET l == LaneOf[i]
    IN /\ state.loc[i] = "bytes"
       /\ ~state.closing
       /\ ~state.receiverClosed[l]
       /\ ChannelUsed(l) < QueueCapacity
       /\ state' = [state EXCEPT !.loc[i] = "slot"]

Accept(i) ==
    /\ state.loc[i] = "slot"
    /\ ~state.closing
    /\ state' = [state EXCEPT
         !.loc[i] = "accepted",
         !.accepted = @ \cup {i},
         !.accountOutstanding = @ + 1]

SendWork(i) ==
    LET l == LaneOf[i]
    IN /\ state.loc[i] = "accepted"
       /\ Len(state.queue[l]) < QueueCapacity
       /\ state' = [state EXCEPT
            !.loc[i] = "queued",
            !.queue[l] = Append(@, WorkCmd(i))]

CancelUnaccepted(i) ==
    LET l == LaneOf[i]
        reserved == state.loc[i] \in {"lane", "bytes", "slot"}
    IN /\ (state.closing \/ state.loc[i] = "offered")
       /\ state.loc[i] \in {"offered", "lane", "bytes", "slot"}
       /\ state' = [state EXCEPT
            !.loc[i] = "cancelled",
            !.byteHeld = IF state.loc[i] \in {"bytes", "slot"} THEN @ \ {i} ELSE @,
            !.slotHolders = IF reserved THEN @ \ {WorkCmd(i)} ELSE @]

TimeoutAdmission(i) ==
    LET l == LaneOf[i]
        reserved == state.loc[i] \in {"lane", "bytes", "slot"}
    IN /\ ~state.closing
       /\ state.loc[i] \in {"offered", "lane", "bytes", "slot"}
       /\ state' = [state EXCEPT
            !.loc[i] = "cancelled",
            !.byteHeld = IF state.loc[i] \in {"bytes", "slot"} THEN @ \ {i} ELSE @,
            !.slotHolders = IF reserved THEN @ \ {WorkCmd(i)} ELSE @]

RequestBarrier(l) ==
    /\ ~state.closing
    /\ state.barrier[l] = "none"
    /\ LaneUsage(l) < QueueCapacity
    /\ state' = [state EXCEPT
         !.barrier[l] = "lane",
         !.barrierResult[l] = "waiting",
         !.slotHolders = @ \cup {BarrierCmd(l)}]

AcquireBarrierSlot(l) ==
    /\ state.barrier[l] = "lane"
    /\ ~state.closing
    /\ ~state.receiverClosed[l]
    /\ ChannelUsed(l) < QueueCapacity
    /\ state' = [state EXCEPT !.barrier[l] = "slot"]

SendBarrier(l) ==
    /\ state.barrier[l] = "slot"
    /\ Len(state.queue[l]) < QueueCapacity
    /\ state' = [state EXCEPT
         !.barrier[l] = "queued",
         !.queue[l] = Append(@, BarrierCmd(l))]

CancelBarrier(l) ==
    /\ state.closing
    /\ state.barrier[l] = "lane"
    /\ state' = [state EXCEPT
         !.barrier[l] = "cancelled",
         !.barrierResult[l] = IF state.barrierResult[l] = "waiting" THEN "error" ELSE @,
         !.slotHolders = @ \ {BarrierCmd(l)}]

TimeoutBarrier(l) ==
    /\ state.barrierResult[l] = "waiting"
    /\ state' = [state EXCEPT !.barrierResult[l] = "timeout"]

TakeHead(l) ==
    /\ state.worker[l] = "idle"
    /\ Len(state.queue[l]) > 0
    /\ LET cmd == Head(state.queue[l])
       IN state' =
            IF cmd.kind = "work"
            THEN [state EXCEPT
                !.queue[l] = Tail(@),
                !.slotHolders = @ \ {cmd},
                !.loc[cmd.id] = "batch",
                !.batch[l] = <<cmd.id>>,
                !.worker[l] = "gather",
                !.timerDue[l] = FALSE]
            ELSE [state EXCEPT
                !.queue[l] = Tail(@),
                !.slotHolders = @ \ {cmd},
                !.barrier[l] = "done",
                !.barrierResult[l] = IF state.barrierResult[l] = "waiting" THEN "ok" ELSE @]

GatherHead(l) ==
    /\ state.worker[l] = "gather"
    /\ Len(state.batch[l]) < BatchLimit
    /\ Len(state.queue[l]) > 0
    /\ LET cmd == Head(state.queue[l])
       IN IF cmd.kind = "barrier"
          THEN state' = [state EXCEPT
               !.queue[l] = Tail(@),
               !.slotHolders = @ \ {cmd},
               !.barrier[l] = "pending",
               !.pending[l] = cmd,
               !.worker[l] = "ready"]
          ELSE IF BatchFits(l, cmd.id)
               THEN state' = [state EXCEPT
                    !.queue[l] = Tail(@),
                    !.slotHolders = @ \ {cmd},
                    !.loc[cmd.id] = "batch",
                    !.batch[l] = Append(@, cmd.id)]
               ELSE state' = [state EXCEPT
                    !.queue[l] = Tail(@),
                    !.slotHolders = @ \ {cmd},
                    !.loc[cmd.id] = "pending",
                    !.pending[l] = cmd,
                    !.worker[l] = "ready"]

ExpireBatchTimer(l) ==
    /\ state.worker[l] = "gather"
    /\ ~state.timerDue[l]
    /\ state' = [state EXCEPT !.timerDue[l] = TRUE]

NoQueuedSends(l) == NoSendPermit(l)

StartTransaction(l) ==
    /\ state.worker[l] = "ready"
    /\ Len(state.batch[l]) > 0
    /\ state' = [state EXCEPT
         !.worker[l] = "validating",
         !.txItems[l] = state.batch[l],
         !.txCursor[l] = 1,
         !.txStaged[l] = {},
         !.txAttempt[l] = 1,
         !.fallbackIndex[l] = 0,
         !.ackShape[l] = NoAck]
StartIsolation(l) ==
    /\ state.worker[l] = "isolate-ready"
    /\ state.fallbackIndex[l] \in 1..Len(state.batch[l])
    /\ state' = [state EXCEPT
         !.worker[l] = "validating",
         !.txItems[l] = <<state.batch[l][state.fallbackIndex[l]]>>,
         !.txCursor[l] = 1,
         !.txStaged[l] = {},
         !.txAttempt[l] = 1,
         !.ackShape[l] = NoAck]

ValidateFence(l) ==
    /\ state.worker[l] = "validating"
    /\ FenceCheckEnabled
    /\ FencePass(l)
    /\ state' = [state EXCEPT
         !.worker[l] = "locked",
         !.txLocked = @ \cup Range(state.txItems[l]),
         !.fenceChecked = @ \cup Range(state.txItems[l])]

BypassFence(l) ==
    /\ state.worker[l] = "validating"
    /\ ~FenceCheckEnabled
    /\ state' = [state EXCEPT
         !.worker[l] = "locked",
         !.txLocked = @ \cup Range(state.txItems[l])]

LockRetry(l) ==
    /\ state.worker[l] = "validating"
    /\ state.txAttempt[l] < MaxLockAttempts
    /\ state' = [state EXCEPT !.txAttempt[l] = @ + 1]

LockExhausted(l) ==
    /\ state.worker[l] = "validating"
    /\ state.txAttempt[l] = MaxLockAttempts
    /\ state' = [state EXCEPT !.worker[l] = "reject-ready"]

PersistNext(l) ==
    /\ state.worker[l] = "locked"
    /\ state.txCursor[l] <= Len(state.txItems[l])
    /\ LET i == state.txItems[l][state.txCursor[l]]
       IN state' = [state EXCEPT
            !.txStaged[l] = @ \cup {i},
            !.txCursor[l] = @ + 1]

BeginCommit(l) ==
    /\ state.worker[l] = "locked"
    /\ state.txStaged[l] = Range(state.txItems[l])
    /\ state' = [state EXCEPT !.worker[l] = "committing"]

StallBackend(l) ==
    /\ state.worker[l] = "committing"
    /\ ~state.backendBlocked[l]
    /\ state' = [state EXCEPT !.backendBlocked[l] = TRUE]

ReleaseBackend(l) ==
    /\ state.worker[l] = "committing"
    /\ state.backendBlocked[l]
    /\ state' = [state EXCEPT !.backendBlocked[l] = FALSE]

CommitSuccess(l) ==
    /\ state.worker[l] = "committing"
    /\ ~state.backendBlocked[l]
    /\ \E shape \in {"good", "bad"} :
       state' = [MarkDurable(state, l) EXCEPT
            !.worker[l] = "replying",
            !.ackShape[l] = shape,
            !.backendBlocked[l] = FALSE]

CommitRejected(l) ==
    /\ state.worker[l] = "committing"
    /\ ~state.backendBlocked[l]
    /\ state' = [state EXCEPT
         !.worker[l] = "reject-ready",
         !.txLocked = @ \ Range(state.txItems[l]),
         !.txStaged[l] = {},
         !.txCursor[l] = 1,
         !.backendBlocked[l] = FALSE]

CommitAmbiguousWon(l) ==
    /\ state.worker[l] = "committing"
    /\ ~state.backendBlocked[l]
    /\ LET s == MarkDurable(state, l)
           ids == IF state.fallbackIndex[l] = 0
                  THEN Range(state.batch[l]) ELSE Range(state.txItems[l])
           settled == Settle(s, ids, "ambiguous")
       IN state' =
          IF state.fallbackIndex[l] = 0
          THEN FinishBatch(ClearTx(settled, l), l)
          ELSE IF state.fallbackIndex[l] < Len(state.batch[l])
               THEN AdvanceFallback(ClearTx(settled, l), l)
               ELSE FinishBatch(ClearTx(settled, l), l)

CommitAmbiguousLost(l) ==
    /\ state.worker[l] = "committing"
    /\ ~state.backendBlocked[l]
    /\ LET ids == IF state.fallbackIndex[l] = 0
                  THEN Range(state.batch[l]) ELSE Range(state.txItems[l])
           settled == Settle(state, ids, "ambiguous")
           cleared == ClearTx(settled, l)
       IN state' =
          IF state.fallbackIndex[l] = 0
          THEN FinishBatch(cleared, l)
          ELSE IF state.fallbackIndex[l] < Len(state.batch[l])
               THEN AdvanceFallback(cleared, l)
               ELSE FinishBatch(cleared, l)

BackendComplete(l) ==
    CommitSuccess(l) \/ CommitRejected(l) \/ CommitAmbiguousWon(l) \/ CommitAmbiguousLost(l)

RejectCurrent(l) ==
    /\ (state.worker[l] = "reject-ready"
       \/ (state.worker[l] = "validating" /\ FenceCheckEnabled /\ ~FencePass(l)))
    /\ LET ids == Range(state.txItems[l])
           firstBatchFailure == state.fallbackIndex[l] = 0 /\ Len(state.batch[l]) > 1
       IN IF firstBatchFailure
          THEN state' = [ClearTx(state, l) EXCEPT
               !.fallbackIndex[l] = 1,
               !.worker[l] = "isolate-ready"]
          ELSE LET settled == Settle(state, ids, "rejected")
                   cleared == ClearTx(settled, l)
               IN state' =
                  IF state.fallbackIndex[l] = 0
                     \/ state.fallbackIndex[l] = Len(state.batch[l])
                  THEN FinishBatch(cleared, l)
                  ELSE AdvanceFallback(cleared, l)

AckSuccess(l) ==
    /\ state.worker[l] = "replying"
    /\ state.ackShape[l] = "good"
    /\ LET ids == Range(state.txItems[l])
           settled == Settle(state, ids, "committed")
           cleared == ClearTx(settled, l)
       IN state' =
          IF state.fallbackIndex[l] = 0
             \/ state.fallbackIndex[l] = Len(state.batch[l])
          THEN FinishBatch(cleared, l)
          ELSE AdvanceFallback(cleared, l)

AckMalformed(l) ==
    /\ state.worker[l] = "replying"
    /\ state.ackShape[l] = "bad"
    /\ state' = [Settle(state, Range(state.txItems[l]), "ambiguous") EXCEPT
         !.closing = TRUE,
         !.worker[l] = "failed",
         !.workerError[l] = TRUE,
         !.txLocked = @ \ Range(state.txItems[l]),
         !.backendBlocked[l] = FALSE]

AccountFlushStart ==
    /\ state.accountFlush = "idle"
    /\ state' = [state EXCEPT
         !.accountFlush = IF state.accountOutstanding = 0
                          THEN IF state.accountUncertain THEN "error" ELSE "ok"
                          ELSE "waiting"]

AccountFlushComplete ==
    /\ state.accountFlush = "waiting"
    /\ state.accountOutstanding = 0
    /\ state' = [state EXCEPT
         !.accountFlush = IF state.accountUncertain THEN "error" ELSE "ok"]

AccountFlushTimeout ==
    /\ state.accountFlush = "waiting"
    /\ state' = [state EXCEPT !.accountFlush = "timeout"]

DropTicket(i) ==
    /\ i \in state.accepted
    /\ state.reported[i] = NoOutcome
    /\ state.ticketOpen[i]
    /\ state' = [state EXCEPT !.ticketOpen[i] = FALSE]

ExpireWorkLease(i) ==
    /\ ~state.leaseExpired[i]
    /\ i \notin state.durable
    /\ i \notin state.txLocked
    /\ state.reported[i] = NoOutcome
    /\ state' = [state EXCEPT !.leaseExpired[i] = TRUE]

ReclaimWorkLease(i) ==
    /\ state.leaseExpired[i]
    /\ state.currentGeneration[i] < MaxGeneration
    /\ i \notin state.txLocked
    /\ i \notin state.durable
    /\ state.reported[i] = NoOutcome
    /\ state' = [state EXCEPT
         !.currentGeneration[i] = @ + 1,
         !.leaseExpired[i] = FALSE]

FleetTakeover ==
    /\ state.fleetEpoch = 1
    /\ state' = [state EXCEPT !.fleetEpoch = 2]

UseOldFleetCapability ==
    /\ state.fleetEpoch = 2
    /\ ~state.oldFleetAdmitted
    /\ ~state.oldFleetRejected
    /\ state' = IF FleetCheckEnabled
       THEN [state EXCEPT !.oldFleetRejected = TRUE]
       ELSE [state EXCEPT !.oldFleetAdmitted = TRUE]

OwnerDrop ==
    /\ state.ownerAlive
    /\ ~state.drained
    /\ state' = [state EXCEPT
         !.closing = TRUE,
         !.ownerAlive = FALSE]

CloseWriter ==
    /\ state.ownerAlive
    /\ ~state.closing
    /\ state' = [state EXCEPT !.closing = TRUE]

DrainStart ==
    /\ state.ownerAlive
    /\ ~state.drainRequested
    /\ state' = [state EXCEPT
         !.closing = TRUE,
         !.drainRequested = TRUE]

GraceExpire ==
    /\ state.drainRequested
    /\ ~state.drained
    /\ ~state.graceExpired
    /\ state' = [state EXCEPT !.graceExpired = TRUE]

CloseReceiver(l) ==
    /\ state.closing
    /\ ~state.receiverClosed[l]
    /\ state' = [state EXCEPT !.receiverClosed[l] = TRUE]

WorkerStartCommitReady(l) ==
    /\ state.worker[l] = "gather"
    /\ Len(state.batch[l]) > 0
    /\ (Len(state.batch[l]) = BatchLimit
       \/ (Len(state.queue[l]) = 0 /\ state.timerDue[l])
       \/ (Len(state.queue[l]) = 0 /\ state.receiverClosed[l] /\ NoQueuedSends(l)))
    /\ state' = [state EXCEPT !.worker[l] = "ready"]

ProcessPending(l) ==
    /\ state.worker[l] = "idle"
    /\ state.pending[l] # NoCommand
    /\ LET cmd == state.pending[l]
       IN IF cmd.kind = "work"
          THEN state' = [state EXCEPT
               !.pending[l] = NoCommand,
               !.loc[cmd.id] = "batch",
               !.batch[l] = <<cmd.id>>,
               !.worker[l] = "gather",
               !.timerDue[l] = FALSE]
          ELSE state' = [state EXCEPT
               !.pending[l] = NoCommand,
               !.barrier[l] = "done",
               !.barrierResult[l] = IF state.barrierResult[l] = "waiting" THEN "ok" ELSE @]

ExitWorker(l) ==
    /\ state.worker[l] = "idle"
    /\ state.receiverClosed[l]
    /\ Len(state.queue[l]) = 0
    /\ NoQueuedSends(l)
    /\ state.pending[l] = NoCommand
    /\ state' = [state EXCEPT !.worker[l] = "stopped"]

DropFailedLane(l) ==
    /\ state.worker[l] = "failed"
    /\ LET ids == UnreportedOwned(l)
           settled == Settle(state, ids, "aborted")
           holders == settled.slotHolders \ {BarrierCmd(l)}
       IN state' = [settled EXCEPT
            !.queue[l] = <<>>,
            !.slotHolders = holders,
            !.batch[l] = <<>>,
            !.pending[l] = NoCommand,
            !.txItems[l] = <<>>,
            !.txStaged[l] = {},
            !.txCursor[l] = 1,
            !.txAttempt[l] = 0,
            !.fallbackIndex[l] = 0,
            !.worker[l] = "stopped",
            !.barrier[l] = IF state.barrier[l] \in {"lane", "slot", "queued", "pending"}
                           THEN "cancelled" ELSE @,
            !.barrierResult[l] = IF state.barrierResult[l] = "waiting" THEN "error" ELSE @]

AbortWorker(l) ==
    /\ (state.graceExpired \/ ~state.ownerAlive)
    /\ state.worker[l] # "stopped"
    /\ \E commitWon \in BOOLEAN :
       LET s0 == IF state.worker[l] = "committing" /\ commitWon
                 THEN MarkDurable(state, l) ELSE state
           ids == UnreportedOwned(l)
           settled == Settle(s0, ids, "aborted")
           holders == settled.slotHolders \ {BarrierCmd(l)}
       IN state' = [settled EXCEPT
            !.queue[l] = <<>>,
            !.slotHolders = holders,
            !.batch[l] = <<>>,
            !.pending[l] = NoCommand,
            !.txItems[l] = <<>>,
            !.txStaged[l] = {},
            !.txCursor[l] = 1,
            !.txLocked = @ \ Range(s0.txItems[l]),
            !.txAttempt[l] = 0,
            !.fallbackIndex[l] = 0,
            !.backendBlocked[l] = FALSE,
            !.worker[l] = "stopped",
            !.workerError[l] = TRUE,
            !.barrier[l] = IF s0.barrier[l] \in {"lane", "slot", "queued", "pending"}
                           THEN "cancelled" ELSE @,
            !.barrierResult[l] = IF s0.barrierResult[l] = "waiting" THEN "error" ELSE @]

JoinWorker(l) ==
    /\ state.drainRequested
    /\ state.worker[l] = "stopped"
    /\ ~state.joined[l]
    /\ state' = [state EXCEPT
         !.joined[l] = TRUE,
         !.workerFailures = @ + IF state.workerError[l] THEN 1 ELSE 0]

DrainFinish ==
    /\ state.drainRequested
    /\ ~state.drained
    /\ \A l \in Lanes : state.joined[l]
    /\ state' = [state EXCEPT !.drained = TRUE]

TerminalStutter ==
    /\ (state.drained \/ ~state.ownerAlive)
    /\ \A i \in Items : state.loc[i] \in {"terminal", "cancelled"}
    /\ \A l \in Lanes : state.worker[l] = "stopped"
    /\ UNCHANGED state

Next ==
    \/ \E i \in Items :
         ReserveLane(i) \/ ReserveBytes(i) \/ AcquireChannelSlot(i) \/ Accept(i)
         \/ SendWork(i) \/ CancelUnaccepted(i) \/ TimeoutAdmission(i)
         \/ DropTicket(i) \/ ExpireWorkLease(i) \/ ReclaimWorkLease(i)
    \/ \E l \in Lanes :
         RequestBarrier(l) \/ AcquireBarrierSlot(l) \/ SendBarrier(l)
         \/ CancelBarrier(l) \/ TimeoutBarrier(l) \/ TakeHead(l) \/ GatherHead(l)
         \/ ExpireBatchTimer(l) \/ StartTransaction(l) \/ StartIsolation(l)
         \/ ValidateFence(l) \/ BypassFence(l) \/ LockRetry(l) \/ LockExhausted(l)
         \/ PersistNext(l) \/ BeginCommit(l) \/ StallBackend(l) \/ ReleaseBackend(l)
         \/ BackendComplete(l) \/ RejectCurrent(l) \/ AckSuccess(l) \/ AckMalformed(l)
         \/ WorkerStartCommitReady(l) \/ ProcessPending(l) \/ ExitWorker(l)
         \/ DropFailedLane(l) \/ AbortWorker(l) \/ JoinWorker(l) \/ CloseReceiver(l)
    \/ AccountFlushStart \/ AccountFlushComplete \/ AccountFlushTimeout
    \/ FleetTakeover \/ UseOldFleetCapability
    \/ CloseWriter \/ DrainStart \/ OwnerDrop \/ GraceExpire \/ DrainFinish
    \/ TerminalStutter
SafetySpec == Init /\ [][Next]_vars

FairSpec ==
    SafetySpec
    /\ \A itemReserveLane \in Items : WF_vars(ReserveLane(itemReserveLane))
    /\ \A itemReserveBytes \in Items : WF_vars(ReserveBytes(itemReserveBytes))
    /\ \A itemAcquireSlot \in Items : WF_vars(AcquireChannelSlot(itemAcquireSlot))
    /\ \A itemAccept \in Items : WF_vars(Accept(itemAccept))
    /\ \A itemSend \in Items : WF_vars(SendWork(itemSend))
    /\ \A itemCancel \in Items : WF_vars(CancelUnaccepted(itemCancel))
    /\ \A itemTimeout \in Items : WF_vars(TimeoutAdmission(itemTimeout))
    /\ \A laneRequest \in Lanes : WF_vars(RequestBarrier(laneRequest))
    /\ \A laneBarrierSlot \in Lanes : WF_vars(AcquireBarrierSlot(laneBarrierSlot))
    /\ \A laneSendBarrier \in Lanes : WF_vars(SendBarrier(laneSendBarrier))
    /\ \A laneCancelBarrier \in Lanes : WF_vars(CancelBarrier(laneCancelBarrier))
    /\ \A laneTakeHead \in Lanes : WF_vars(TakeHead(laneTakeHead))
    /\ \A laneGather \in Lanes : WF_vars(GatherHead(laneGather))
    /\ \A laneTimer \in Lanes : WF_vars(ExpireBatchTimer(laneTimer))
    /\ \A laneStartTx \in Lanes : WF_vars(StartTransaction(laneStartTx))
    /\ \A laneStartIsolation \in Lanes : WF_vars(StartIsolation(laneStartIsolation))
    /\ \A laneValidate \in Lanes :
         WF_vars(ValidateFence(laneValidate) \/ BypassFence(laneValidate)
                 \/ LockRetry(laneValidate) \/ LockExhausted(laneValidate)
                 \/ RejectCurrent(laneValidate))
    /\ \A lanePersist \in Lanes : WF_vars(PersistNext(lanePersist))
    /\ \A laneCommit \in Lanes : WF_vars(BeginCommit(laneCommit))
    /\ \A laneBackend \in Lanes : WF_vars(BackendComplete(laneBackend))
    /\ \A laneRelease \in Lanes : WF_vars(ReleaseBackend(laneRelease))
    /\ \A laneAck \in Lanes : WF_vars(AckSuccess(laneAck) \/ AckMalformed(laneAck))
    /\ \A laneReady \in Lanes : WF_vars(WorkerStartCommitReady(laneReady))
    /\ \A lanePending \in Lanes : WF_vars(ProcessPending(lanePending))
    /\ \A laneClose \in Lanes : WF_vars(CloseReceiver(laneClose))
    /\ \A laneExit \in Lanes : WF_vars(ExitWorker(laneExit))
    /\ \A laneDrop \in Lanes : WF_vars(DropFailedLane(laneDrop))
    /\ \A laneAbort \in Lanes : WF_vars(AbortWorker(laneAbort))
    /\ \A laneJoin \in Lanes : WF_vars(JoinWorker(laneJoin))
    /\ WF_vars(AccountFlushComplete \/ AccountFlushTimeout)
    /\ WF_vars(GraceExpire)
    /\ WF_vars(DrainFinish)

DrainSettlesAccepted ==
    state.drainRequested ~>
      /\ state.drained
      /\ \A i \in Items : i \in state.accepted => state.reported[i] # NoOutcome
DrainEventuallyCompletes == state.drainRequested ~> state.drained
AccountFlushEventuallyReturns ==
    (state.accountFlush = "waiting") ~>
      (state.accountFlush \in {"ok", "error", "timeout"})

TypeInv == TypeOK
AdmissionOrder ==
    /\ \A iByte \in state.byteHeld :
         WorkCmd(iByte) \in state.slotHolders \/ state.loc[iByte] \in {"batch", "pending"}
    /\ \A iAccepted \in state.accepted : state.reportCount[iAccepted] <= 1
    /\ state.accountOutstanding = Cardinality({i \in state.accepted : state.reported[i] = NoOutcome})
QueueBounds ==
    /\ \A lQueue \in Lanes : Len(state.queue[lQueue]) <= QueueCapacity
    /\ \A lLane \in Lanes : LaneUsage(lLane) <= QueueCapacity
    /\ \A lChannel \in Lanes : ChannelUsed(lChannel) <= QueueCapacity
    /\ Cardinality(state.byteHeld) <= PayloadCapacity
BatchBounds ==
    /\ \A lCount \in Lanes : Len(state.batch[lCount]) <= BatchLimit
    /\ \A lBytes \in Lanes : BatchBytes(lBytes) <= BatchByteLimit
    /\ \A lScopes \in Lanes : Cardinality(BatchScopes(lScopes)) = Len(state.batch[lScopes])
QueueConservation ==
    /\ \A iQueued \in Items : (state.loc[iQueued] = "queued") <=> (iQueued \in QueuedItems)
    /\ \A iPending \in Items : (state.loc[iPending] = "pending") <=> (iPending \in PendingItems)
    /\ \A lBatch \in Lanes :
         \A iBatch \in Range(state.batch[lBatch]) : state.loc[iBatch] \in {"batch", "terminal"}
    /\ \A lQueuedBarrier \in Lanes :
         (state.barrier[lQueuedBarrier] = "queued")
            <=> (BarrierCmd(lQueuedBarrier) \in Range(state.queue[lQueuedBarrier]))
    /\ \A lPendingBarrier \in Lanes :
         (state.barrier[lPendingBarrier] = "pending")
            <=> (state.pending[lPendingBarrier] = BarrierCmd(lPendingBarrier))
SlotConservation ==
    state.slotHolders =
        {WorkCmd(iSlot) : iSlot \in {j \in Items :
            state.loc[j] \in {"lane", "bytes", "slot", "accepted", "queued"}}}
        \cup
        {BarrierCmd(lSlot) : lSlot \in {j \in Lanes :
            state.barrier[j] \in {"lane", "slot", "queued"}}}
NoLostAcceptedWork ==
    state.accepted \subseteq
        ({i \in Items : state.reported[i] # NoOutcome}
         \cup {i \in Items : state.loc[i] = "accepted"}
         \cup QueuedItems \cup BatchedItems \cup PendingItems)
ExactlyOnce ==
    \A i \in Items :
        /\ state.reportCount[i] \in 0..1
        /\ ((state.reportCount[i] = 1) <=> (state.reported[i] # NoOutcome))
        /\ (state.reported[i] # NoOutcome) => i \in state.accepted
NoStaleWrite ==
    \A i \in state.durable :
        /\ state.writeGeneration[i] = 1
        /\ i \in state.fenceChecked
NoStaleFleetAdmission == ~state.oldFleetAdmitted
FenceLocksHeldByCurrentTransaction ==
    \A i \in state.txLocked :
        \E l \in Lanes :
            /\ LaneOf[i] = l
            /\ i \in Range(state.txItems[l])
            /\ state.worker[l] \in {"locked", "committing"}
ResourceInvariants ==
    /\ AdmissionOrder
    /\ QueueBounds
    /\ BatchBounds
    /\ QueueConservation
    /\ SlotConservation
    /\ NoLostAcceptedWork
    /\ ExactlyOnce
    /\ NoStaleWrite
    /\ NoStaleFleetAdmission
    /\ FenceLocksHeldByCurrentTransaction

====
