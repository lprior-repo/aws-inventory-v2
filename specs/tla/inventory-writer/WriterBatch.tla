---- MODULE WriterBatch ----
EXTENDS Naturals, FiniteSets, Sequences, TLC

CONSTANTS
    Items,
    ItemA,
    ItemB,
    ScopeA,
    ScopeB,
    QueueCapacity,
    PayloadCapacity,
    BatchLimit,
    BatchByteLimit,
    MaxGeneration,
    RetryAfterAmbiguous

ASSUME Items = {ItemA, ItemB}
ASSUME ScopeA # ScopeB
ASSUME QueueCapacity \in Nat \ {0}
ASSUME PayloadCapacity \in Nat \ {0}
ASSUME BatchLimit \in Nat \ {0}
ASSUME BatchByteLimit \in Nat \ {0}
ASSUME MaxGeneration \in Nat \ {1}
ASSUME RetryAfterAmbiguous \in BOOLEAN

NoOutcome == "no-outcome"
Range(sequence) == {sequence[index] : index \in 1..Len(sequence)}
ScopeOf == [i \in Items |-> IF i = ItemA THEN ScopeA ELSE ScopeB]
ReportStates == {NoOutcome, "committed", "rejected", "ambiguous"}
LocStates == {"offered", "lane", "bytes", "slot", "accepted", "queued", "batch", "terminal", "cancelled"}
Phases == {"idle", "gather", "ready", "validating", "locked", "committing", "ack-success", "reject", "retry"}

VARIABLE state
vars == <<state>>

Init ==
    state =
        [ phase |-> "idle",
          loc |-> [i \in Items |-> "offered"],
          accepted |-> {},
          reported |-> [i \in Items |-> NoOutcome],
          reportCount |-> [i \in Items |-> 0],
          byteHeld |-> {},
          queue |-> <<>>,
          batch |-> <<>>,
          timerDue |-> FALSE,
          durable |-> {},
          writeCount |-> [i \in Items |-> 0],
          writeGeneration |-> [i \in Items |-> 0],
          leaseExpired |-> [i \in Items |-> FALSE],
          currentGeneration |-> [i \in Items |-> 1],
          validatedGeneration |-> [i \in Items |-> 0],
          fenceChecked |-> {},
          txLocked |-> {},
          txItems |-> <<>>,
          txCursor |-> 1,
          txStaged |-> {},
          fallback |-> FALSE,
          fallbackIndex |-> 0,
          retryUsed |-> FALSE,
          replayCount |-> [i \in Items |-> 0],
          ambiguousSeen |-> {},
          accountOutstanding |-> 0 ]

LaneUsage == Cardinality({i \in Items : state.loc[i] \in {"lane", "bytes", "slot", "accepted", "queued"}})
ChannelUsed == Len(state.queue) + Cardinality({i \in Items : state.loc[i] \in {"slot", "accepted"}})
BatchBytes(sequence) == Len(sequence)
BatchScopes(sequence) == {ScopeOf[i] : i \in Range(sequence)}
BatchFits(sequence, i) ==
    Len(sequence) < BatchLimit
    /\ BatchBytes(sequence) + 1 <= BatchByteLimit
    /\ ScopeOf[i] \notin BatchScopes(sequence)
FencePass(sequence) ==
    \A i \in Range(sequence) : state.currentGeneration[i] = 1 /\ ~state.leaseExpired[i]

Settle(s, ids, outcome) ==
    [s EXCEPT
        !.reported = [i \in Items |-> IF i \in ids THEN outcome ELSE s.reported[i]],
        !.reportCount = [i \in Items |-> IF i \in ids THEN s.reportCount[i] + 1 ELSE s.reportCount[i]],
        !.loc = [i \in Items |-> IF i \in ids THEN "terminal" ELSE s.loc[i]],
        !.byteHeld = @ \ ids,
        !.accountOutstanding = @ - Cardinality(ids)]

ClearBatch(s) ==
    [s EXCEPT
        !.phase = "idle",
        !.batch = <<>>,
        !.timerDue = FALSE,
        !.txItems = <<>>,
        !.txCursor = 1,
        !.txStaged = {},
        !.txLocked = @ \ Range(s.txItems),
        !.fallback = FALSE,
        !.fallbackIndex = 0,
        !.retryUsed = FALSE]

ContinueOrFinish(s, outcome) ==
    LET ids == Range(s.txItems)
        settled == Settle(s, ids, outcome)
    IN IF s.fallback /\ s.fallbackIndex < Len(s.batch)
       THEN [settled EXCEPT
            !.phase = "validating",
            !.txItems = <<s.batch[s.fallbackIndex + 1]>>,
            !.txCursor = 1,
            !.txStaged = {},
            !.txLocked = @ \ ids,
            !.fallbackIndex = @ + 1,
            !.retryUsed = FALSE]
       ELSE ClearBatch(settled)

ReserveLane(i) ==
    /\ state.loc[i] = "offered"
    /\ LaneUsage < QueueCapacity
    /\ state' = [state EXCEPT
         !.loc[i] = "lane"]

ReserveBytes(i) ==
    /\ state.loc[i] = "lane"
    /\ Cardinality(state.byteHeld) < PayloadCapacity
    /\ state' = [state EXCEPT
         !.loc[i] = "bytes",
         !.byteHeld = @ \cup {i}]

AcquireChannelSlot(i) ==
    /\ state.loc[i] = "bytes"
    /\ ChannelUsed < QueueCapacity
    /\ state' = [state EXCEPT !.loc[i] = "slot"]

Accept(i) ==
    /\ state.loc[i] = "slot"
    /\ state' = [state EXCEPT
         !.loc[i] = "accepted",
         !.accepted = @ \cup {i},
         !.accountOutstanding = @ + 1]

SendWork(i) ==
    /\ state.loc[i] = "accepted"
    /\ Len(state.queue) < QueueCapacity
    /\ state' = [state EXCEPT
         !.loc[i] = "queued",
         !.queue = Append(@, i)]

TimeoutAdmission(i) ==
    /\ state.loc[i] \in {"offered", "lane", "bytes", "slot"}
    /\ state' = [state EXCEPT
         !.loc[i] = "cancelled",
         !.byteHeld = IF state.loc[i] \in {"bytes", "slot"} THEN @ \ {i} ELSE @]

TakeHead ==
    /\ state.phase \in {"idle", "gather"}
    /\ Len(state.queue) > 0
    /\ BatchFits(state.batch, Head(state.queue))
    /\ LET i == Head(state.queue)
       IN state' = [state EXCEPT
            !.phase = "gather",
            !.queue = Tail(@),
            !.loc[i] = "batch",
            !.batch = Append(@, i),
            !.timerDue = FALSE]

ExpireBatchTimer ==
    /\ state.phase = "gather"
    /\ Len(state.batch) > 0
    /\ Len(state.queue) = 0
    /\ ~state.timerDue
    /\ state' = [state EXCEPT !.timerDue = TRUE]

MakeReady ==
    /\ state.phase = "gather"
    /\ Len(state.batch) > 0
    /\ (Len(state.batch) = BatchLimit
       \/ (Len(state.queue) = 0 /\ state.timerDue)
       \/ (Len(state.queue) > 0 /\ ~BatchFits(state.batch, Head(state.queue))))
    /\ state' = [state EXCEPT !.phase = "ready"]

StartTransaction ==
    /\ state.phase = "ready"
    /\ Len(state.batch) > 0
    /\ state' = [state EXCEPT
         !.phase = "validating",
         !.txItems = state.batch,
         !.txCursor = 1,
         !.txStaged = {},
         !.txLocked = {},
         !.fallback = FALSE,
         !.fallbackIndex = 0,
         !.retryUsed = FALSE]

ValidateFence ==
    /\ state.phase = "validating"
    /\ FencePass(state.txItems)
    /\ state' = [state EXCEPT
         !.phase = "locked",
         !.txLocked = @ \cup Range(state.txItems),
         !.fenceChecked = @ \cup Range(state.txItems),
         !.validatedGeneration = [i \in Items |->
              IF i \in Range(state.txItems) THEN state.currentGeneration[i]
              ELSE state.validatedGeneration[i]]]

RejectFence ==
    /\ state.phase = "validating"
    /\ ~FencePass(state.txItems)
    /\ state' = [state EXCEPT
         !.phase = "reject",
         !.txLocked = @ \ Range(state.txItems),
         !.txCursor = 1,
         !.txStaged = {}]

PersistNext ==
    /\ state.phase = "locked"
    /\ state.txCursor <= Len(state.txItems)
    /\ LET i == state.txItems[state.txCursor]
       IN /\ i \in state.txLocked
          /\ state.validatedGeneration[i] = state.currentGeneration[i]
          /\ state' = [state EXCEPT
               !.txStaged = @ \cup {i},
               !.txCursor = @ + 1]

BeginCommit ==
    /\ state.phase = "locked"
    /\ state.txCursor > Len(state.txItems)
    /\ state.txStaged = Range(state.txItems)
    /\ state' = [state EXCEPT !.phase = "committing"]

CommitSuccess ==
    /\ state.phase = "committing"
    /\ state' = [state EXCEPT
         !.phase = "ack-success",
         !.durable = @ \cup Range(state.txItems),
         !.writeCount = [i \in Items |->
              IF i \in Range(state.txItems) THEN state.writeCount[i] + 1 ELSE state.writeCount[i]],
         !.writeGeneration = [i \in Items |->
              IF i \in Range(state.txItems) THEN state.currentGeneration[i]
              ELSE state.writeGeneration[i]],
         !.txLocked = @ \ Range(state.txItems)]

CommitRejected ==
    /\ state.phase = "committing"
    /\ state' = [state EXCEPT
         !.phase = "reject",
         !.txStaged = {},
         !.txCursor = 1,
         !.txLocked = @ \ Range(state.txItems)]

AmbiguousCommit ==
    /\ state.phase = "committing"
    /\ \E landed \in BOOLEAN :
       LET s0 == [state EXCEPT
            !.durable = IF landed THEN @ \cup Range(state.txItems) ELSE @,
            !.writeCount = IF landed
                THEN [i \in Items |-> IF i \in Range(state.txItems)
                     THEN state.writeCount[i] + 1 ELSE state.writeCount[i]]
                ELSE state.writeCount,
            !.writeGeneration = IF landed
                THEN [i \in Items |-> IF i \in Range(state.txItems)
                     THEN state.currentGeneration[i] ELSE state.writeGeneration[i]]
                ELSE state.writeGeneration,
            !.ambiguousSeen = @ \cup Range(state.txItems),
            !.txLocked = @ \ Range(state.txItems)]
       IN state' =
          IF RetryAfterAmbiguous /\ ~state.retryUsed
          THEN [s0 EXCEPT !.phase = "retry"]
          ELSE ContinueOrFinish(s0, "ambiguous")

RetryAmbiguous ==
    /\ state.phase = "retry"
    /\ ~state.retryUsed
    /\ state' = [state EXCEPT
         !.phase = "validating",
         !.retryUsed = TRUE,
         !.replayCount = [i \in Items |->
              IF i \in Range(state.txItems) THEN state.replayCount[i] + 1 ELSE state.replayCount[i]],
         !.txCursor = 1,
         !.txStaged = {},
         !.txLocked = {}]

StartIsolation ==
    /\ state.phase = "reject"
    /\ ~state.fallback
    /\ Len(state.batch) > 1
    /\ state' = [state EXCEPT
         !.phase = "validating",
         !.fallback = TRUE,
         !.fallbackIndex = 1,
         !.txItems = <<state.batch[1]>>,
         !.txCursor = 1,
         !.txStaged = {},
         !.txLocked = {},
         !.retryUsed = FALSE]

RejectCurrent ==
    /\ state.phase = "reject"
    /\ (state.fallback \/ Len(state.batch) = 1)
    /\ state' = ContinueOrFinish(state, "rejected")

AckSuccess ==
    /\ state.phase = "ack-success"
    /\ state' = ContinueOrFinish(state, "committed")

ExpireLease(i) ==
    /\ state.currentGeneration[i] = 1
    /\ ~state.leaseExpired[i]
    /\ i \notin state.txLocked
    /\ state' = [state EXCEPT !.leaseExpired[i] = TRUE]

ReclaimLease(i) ==
    /\ state.currentGeneration[i] < MaxGeneration
    /\ state.leaseExpired[i]
    /\ i \notin state.txLocked
    /\ state' = [state EXCEPT
         !.currentGeneration[i] = @ + 1,
         !.leaseExpired[i] = FALSE]
TerminalStutter ==
    /\ state.phase = "idle"
    /\ Len(state.queue) = 0
    /\ \A iTerminal \in Items : state.loc[iTerminal] \in {"terminal", "cancelled"}
    /\ UNCHANGED state

Next ==
    \/ \E i \in Items :
         ReserveLane(i) \/ ReserveBytes(i) \/ AcquireChannelSlot(i)
         \/ Accept(i) \/ SendWork(i) \/ TimeoutAdmission(i)
         \/ ExpireLease(i) \/ ReclaimLease(i)
    \/ TakeHead \/ ExpireBatchTimer \/ MakeReady \/ StartTransaction
    \/ ValidateFence \/ RejectFence \/ PersistNext \/ BeginCommit
    \/ CommitSuccess \/ CommitRejected \/ AmbiguousCommit \/ RetryAmbiguous
    \/ StartIsolation \/ RejectCurrent \/ AckSuccess \/ TerminalStutter
FairSpec ==
    Init /\ [][Next]_vars
    /\ \A iReserve \in Items : WF_vars(ReserveLane(iReserve))
    /\ \A iBytes \in Items : WF_vars(ReserveBytes(iBytes))
    /\ \A iSlot \in Items : WF_vars(AcquireChannelSlot(iSlot))
    /\ \A iAccept \in Items : WF_vars(Accept(iAccept))
    /\ \A iSend \in Items : WF_vars(SendWork(iSend))
    /\ \A iTimeout \in Items : WF_vars(TimeoutAdmission(iTimeout))
    /\ WF_vars(TakeHead)
    /\ WF_vars(ExpireBatchTimer)
    /\ WF_vars(MakeReady)
    /\ WF_vars(StartTransaction)
    /\ WF_vars(ValidateFence \/ RejectFence)
    /\ WF_vars(PersistNext)
    /\ WF_vars(BeginCommit)
    /\ WF_vars(CommitSuccess \/ CommitRejected \/ AmbiguousCommit)
    /\ WF_vars(RetryAmbiguous)
    /\ WF_vars(StartIsolation)
    /\ WF_vars(RejectCurrent)
    /\ WF_vars(AckSuccess)

AcceptedEventuallySettled ==
    \A i \in Items : (i \in state.accepted) ~> (state.reported[i] # NoOutcome)

TypeOK ==
    /\ state.phase \in Phases
    /\ state.loc \in [Items -> LocStates]
    /\ state.accepted \subseteq Items
    /\ state.reported \in [Items -> ReportStates]
    /\ state.reportCount \in [Items -> 0..1]
    /\ state.byteHeld \subseteq Items
    /\ state.queue \in Seq(Items)
    /\ state.batch \in Seq(Items)
    /\ state.timerDue \in BOOLEAN
    /\ state.durable \subseteq Items
    /\ state.writeCount \in [Items -> 0..2]
    /\ state.writeGeneration \in [Items -> 0..MaxGeneration]
    /\ state.leaseExpired \in [Items -> BOOLEAN]
    /\ state.currentGeneration \in [Items -> 1..MaxGeneration]
    /\ state.validatedGeneration \in [Items -> 0..MaxGeneration]
    /\ state.fenceChecked \subseteq Items
    /\ state.txLocked \subseteq Items
    /\ state.txItems \in Seq(Items)
    /\ state.txCursor \in 1..(BatchLimit + 1)
    /\ state.txStaged \subseteq Items
    /\ state.fallback \in BOOLEAN
    /\ state.fallbackIndex \in 0..(BatchLimit + 1)
    /\ state.retryUsed \in BOOLEAN
    /\ state.replayCount \in [Items -> 0..1]
    /\ state.ambiguousSeen \subseteq Items
    /\ state.accountOutstanding \in 0..Cardinality(Items)

LaneUsageBound == LaneUsage <= QueueCapacity
ChannelBound == ChannelUsed <= QueueCapacity
QueueBound == Len(state.queue) <= QueueCapacity
PayloadBound == Cardinality(state.byteHeld) <= PayloadCapacity
ByteOwnership == state.byteHeld = {iByte \in Items :
         state.loc[iByte] \in {"bytes", "slot", "accepted", "queued", "batch"}}
BatchLengthBound == Len(state.batch) <= BatchLimit
BatchByteBound == BatchBytes(state.batch) <= BatchByteLimit
BatchScopeUnique == Cardinality(BatchScopes(state.batch)) = Len(state.batch)
QueueLocationConsistent == \A iQueue \in Items : (state.loc[iQueue] = "queued") <=> (iQueue \in Range(state.queue))
PendingBatchItems ==
    IF state.fallback
    THEN {state.batch[index] : index \in state.fallbackIndex..Len(state.batch)}
    ELSE Range(state.batch)
BatchLocationConsistent ==
    \A iBatch \in Items : (state.loc[iBatch] = "batch") <=> (iBatch \in PendingBatchItems)
OutstandingConsistent == state.accountOutstanding = Cardinality({iOutstanding \in state.accepted : state.reported[iOutstanding] = NoOutcome})
AcceptedAccounted == state.accepted \subseteq
         ({iReported \in Items : state.reported[iReported] # NoOutcome}
          \cup {iActive \in Items : state.loc[iActive] \in {"accepted", "queued", "batch"}})
ReportConsistent == \A iReport \in Items :
         /\ state.reportCount[iReport] \in 0..1
         /\ ((state.reportCount[iReport] = 1) <=> (state.reported[iReport] # NoOutcome))
         /\ (state.reported[iReport] # NoOutcome) => iReport \in state.accepted
DurableFenced == \A iWrite \in state.durable :
         /\ state.writeCount[iWrite] \in 1..2
         /\ state.writeGeneration[iWrite] = 1
         /\ iWrite \in state.fenceChecked
NoDuplicateWrites == \A iOnce \in Items : state.writeCount[iOnce] <= 1
AmbiguousNotReplayed == \A iNoReplay \in state.ambiguousSeen : state.replayCount[iNoReplay] = 0
LocksValid == \A iLocked \in state.txLocked :
         /\ iLocked \in Range(state.txItems)
         /\ state.phase \in {"locked", "committing"}
         /\ state.validatedGeneration[iLocked] = state.currentGeneration[iLocked]

ResourceInvariantsExceptReplay ==
    /\ LaneUsageBound
    /\ ChannelBound
    /\ QueueBound
    /\ PayloadBound
    /\ ByteOwnership
    /\ BatchLengthBound
    /\ BatchByteBound
    /\ BatchScopeUnique
    /\ QueueLocationConsistent
    /\ BatchLocationConsistent
    /\ OutstandingConsistent
    /\ AcceptedAccounted
    /\ ReportConsistent
    /\ DurableFenced
    /\ LocksValid

ResourceInvariants ==
    /\ ResourceInvariantsExceptReplay
    /\ NoDuplicateWrites
    /\ AmbiguousNotReplayed

====
