---- MODULE MetricsControl ----
EXTENDS Integers, FiniteSets, TLC, Sequences

CONSTANTS Workers, ProgressEnabled, ChannelCapacity, MaxCounter, Times, SaturatingCounters

SenderStates == {"Disabled", "Open", "Closed"}
Events == {"Started", "Scope", "Page", "Queue", "Finished"}
\* Rust uses u64::MAX to distinguish an unset timestamp from a valid 0 ms.
\* The model uses a value outside all elapsed-time samples.
NoTime == -1
TimeValues == {NoTime} \cup Times
PhaseSlots == {"first-request", "last-response", "final-commit", "exit"}
LatestSlots == {"last-response", "final-commit"}
CounterNames == {"decode", "store-commit-ns", "store-commits", "claims",
                 "claim-calls", "claim-empty", "claim-reserve-ns",
                 "claim-store-ns", "children-skipped"}
OtherCounterNames == CounterNames \ {"store-commits"}

ASSUME /\ Workers # {}
       /\ ChannelCapacity > 0
       /\ MaxCounter > 0
       /\ Times # {} /\ Times \subseteq Nat
       /\ SaturatingCounters \in BOOLEAN
       /\ ProgressEnabled \in BOOLEAN

VARIABLES senderState, queue, dropped, finishPhase, summaryDropped,
          finishedEventPublished, finishedEventDrop, reportedDropped,
          phaseReady, phaseSlots, requestSamples, responseSamples,
          commitSamples, counters, scopeWall, scopePages, scopeRetries

vars == <<senderState, queue, dropped, finishPhase, summaryDropped,
          finishedEventPublished, finishedEventDrop, reportedDropped,
          phaseReady, phaseSlots, requestSamples, responseSamples,
          commitSamples, counters, scopeWall, scopePages, scopeRetries>>

Init ==
    /\ senderState = IF ProgressEnabled THEN "Open" ELSE "Disabled"
    /\ queue = <<>>
    /\ dropped = 0
    /\ finishPhase = "Idle"
    /\ summaryDropped = 0
    /\ finishedEventPublished = FALSE
    /\ finishedEventDrop = 0
    /\ reportedDropped = 0
    /\ phaseReady = FALSE
    /\ phaseSlots = [slot \in PhaseSlots |-> NoTime]
    /\ requestSamples = {}
    /\ responseSamples = {}
    /\ commitSamples = {}
    /\ counters = [name \in CounterNames |-> 0]
    /\ scopeWall = 0
    /\ scopePages = 0
    /\ scopeRetries = 0

Increment(value) == IF SaturatingCounters /\ value = MaxCounter THEN value ELSE value + 1
Minimum(S) == CHOOSE value \in S : \A other \in S : value <= other
Maximum(S) == CHOOSE value \in S : \A other \in S : value >= other

BeginCollection ==
    /\ ~phaseReady
    /\ phaseReady' = TRUE
    /\ UNCHANGED <<senderState, queue, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseSlots, requestSamples, responseSamples, commitSamples,
                    counters, scopeWall, scopePages, scopeRetries>>

FirstRequest(t) ==
    /\ phaseReady
    /\ phaseSlots["exit"] = NoTime
    /\ t \in Times
    /\ phaseSlots' = [phaseSlots EXCEPT !["first-request"] =
          IF @ = NoTime \/ t < @ THEN t ELSE @]
    /\ requestSamples' = requestSamples \cup {t}
    /\ UNCHANGED <<senderState, queue, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, responseSamples, commitSamples, counters,
                    scopeWall, scopePages, scopeRetries>>

\* call.rs::send_attempt marks a request before awaiting its response.
\* A commit is allowed independently, including local page processing.
SampleAllowed(slot, t) ==
    IF slot = "last-response"
    THEN \E sent \in requestSamples : sent <= t
    ELSE t \in commitSamples

LatestUpdate(slot, t) ==
    /\ phaseReady
    /\ phaseSlots["exit"] = NoTime
    /\ slot \in LatestSlots
    /\ t \in Times
    /\ SampleAllowed(slot, t)
    /\ phaseSlots[slot] = NoTime \/ phaseSlots[slot] < t
    /\ phaseSlots' = [phaseSlots EXCEPT ![slot] = t]
    /\ responseSamples' = IF slot = "last-response" THEN responseSamples \cup {t} ELSE responseSamples
    /\ UNCHANGED <<senderState, queue, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, requestSamples, commitSamples, counters, scopeWall,
                    scopePages, scopeRetries>>

LatestNoChange(slot, t) ==
    /\ phaseReady
    /\ phaseSlots["exit"] = NoTime
    /\ slot \in LatestSlots
    /\ t \in Times
    /\ SampleAllowed(slot, t)
    /\ phaseSlots[slot] # NoTime
    /\ phaseSlots[slot] >= t
    /\ responseSamples' = IF slot = "last-response" THEN responseSamples \cup {t} ELSE responseSamples
    /\ UNCHANGED <<senderState, queue, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, commitSamples,
                    counters, scopeWall, scopePages, scopeRetries>>

\* finished() follows the awaited drain. A monotonic elapsed sample
\* cannot predate any clock observation made by a settled worker.
ExitStamp(t) == t
StaleExitStamp(t) == Minimum(Times)
ExitCollection(t) ==
    /\ phaseReady
    /\ phaseSlots["exit"] = NoTime
    /\ t \in Times
    /\ \A sample \in requestSamples \cup responseSamples \cup commitSamples : sample <= t
    /\ IF commitSamples = {} THEN phaseSlots["final-commit"] = NoTime
       ELSE phaseSlots["final-commit"] = Maximum(commitSamples)
    /\ phaseSlots' = [phaseSlots EXCEPT !["exit"] = ExitStamp(t)]
    /\ UNCHANGED <<senderState, queue, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, requestSamples, responseSamples, commitSamples,
                    counters, scopeWall, scopePages, scopeRetries>>

CounterAdd(name) ==
    /\ phaseReady
    /\ phaseSlots["exit"] = NoTime
    /\ name \in OtherCounterNames
    /\ counters' = [counters EXCEPT ![name] = Increment(@)]
    /\ UNCHANGED <<senderState, queue, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, responseSamples,
                    commitSamples, scopeWall, scopePages, scopeRetries>>

SuccessfulCommitCount(t) ==
    /\ phaseReady
    /\ phaseSlots["exit"] = NoTime
    /\ t \in Times
    /\ counters' = [counters EXCEPT !["store-commits"] = Increment(@)]
    /\ commitSamples' = commitSamples \cup {t}
    /\ UNCHANGED <<senderState, queue, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, responseSamples,
                    scopeWall, scopePages, scopeRetries>>

ScopeMutexUpdate ==
    /\ phaseReady
    /\ phaseSlots["exit"] = NoTime
    /\ scopeWall' = Increment(scopeWall)
    /\ scopePages' = Increment(scopePages)
    /\ scopeRetries' = Increment(scopeRetries)
    /\ UNCHANGED counters
    /\ UNCHANGED <<senderState, queue, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, responseSamples,
                    commitSamples>>

SendQueued(event) ==
    /\ senderState = "Open"
    /\ Len(queue) < ChannelCapacity
    /\ event \in Events \ {"Finished"}
    /\ finishPhase = "Idle"
    /\ queue' = Append(queue, event)
    /\ UNCHANGED <<senderState, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, responseSamples,
                    commitSamples, counters, scopeWall, scopePages, scopeRetries>>

SendDropped(event) ==
    /\ senderState = "Open"
    /\ Len(queue) >= ChannelCapacity
    /\ event \in Events \ {"Finished"}
    /\ finishPhase = "Idle"
    /\ dropped' = Increment(dropped)
    /\ UNCHANGED <<senderState, queue, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, responseSamples,
                    commitSamples, counters, scopeWall, scopePages, scopeRetries>>

Receive ==
    /\ Len(queue) > 0
    /\ queue' = Tail(queue)
    /\ UNCHANGED <<senderState, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, responseSamples,
                    commitSamples, counters, scopeWall, scopePages, scopeRetries>>

CloseSender ==
    /\ senderState = "Open"
    /\ senderState' = "Closed"
    /\ UNCHANGED <<queue, dropped, finishPhase, summaryDropped,
                    finishedEventPublished, finishedEventDrop, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, responseSamples,
                    commitSamples, counters, scopeWall, scopePages, scopeRetries>>

FinishBegin ==
    /\ phaseReady
    /\ finishPhase = "Idle"
    /\ finishPhase' = "Snapshot"
    /\ summaryDropped' = dropped
    /\ UNCHANGED <<senderState, queue, dropped, finishedEventPublished,
                    finishedEventDrop, reportedDropped, phaseReady, phaseSlots,
                    requestSamples, responseSamples, commitSamples, counters,
                    scopeWall, scopePages, scopeRetries>>

FinishSendQueued ==
    /\ finishPhase = "Snapshot"
    /\ senderState = "Open"
    /\ Len(queue) < ChannelCapacity
    /\ queue' = Append(queue, "Finished")
    /\ finishedEventPublished' = TRUE
    /\ finishedEventDrop' = summaryDropped
    /\ finishPhase' = "AfterEmit"
    /\ UNCHANGED <<senderState, dropped, summaryDropped, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, responseSamples,
                    commitSamples, counters, scopeWall, scopePages, scopeRetries>>

FinishSendDropped ==
    /\ finishPhase = "Snapshot"
    /\ senderState = "Open"
    /\ Len(queue) >= ChannelCapacity
    /\ dropped' = Increment(dropped)
    /\ finishedEventPublished' = FALSE
    /\ finishedEventDrop' = summaryDropped
    /\ finishPhase' = "AfterEmit"
    /\ UNCHANGED <<senderState, queue, summaryDropped, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, responseSamples,
                    commitSamples, counters, scopeWall, scopePages, scopeRetries>>

FinishSendClosed ==
    /\ finishPhase = "Snapshot"
    /\ senderState \in {"Disabled", "Closed"}
    /\ finishedEventPublished' = FALSE
    /\ finishedEventDrop' = summaryDropped
    /\ finishPhase' = "AfterEmit"
    /\ UNCHANGED <<senderState, queue, dropped, summaryDropped, reportedDropped,
                    phaseReady, phaseSlots, requestSamples, responseSamples,
                    commitSamples, counters, scopeWall, scopePages, scopeRetries>>

FinishReadBack ==
    /\ finishPhase = "AfterEmit"
    /\ reportedDropped' = dropped
    /\ finishPhase' = "Returned"
    /\ UNCHANGED <<senderState, queue, dropped, summaryDropped,
                    finishedEventPublished, finishedEventDrop, phaseReady,
                    phaseSlots, requestSamples, responseSamples, commitSamples,
                    counters, scopeWall, scopePages, scopeRetries>>

TimingStep ==
    \/ \E t \in Times : FirstRequest(t)
    \/ \E slot \in LatestSlots, t \in Times : LatestUpdate(slot, t)
    \/ \E slot \in LatestSlots, t \in Times : LatestNoChange(slot, t)
    \/ \E t \in Times : ExitCollection(t)
    \/ \E t \in Times : SuccessfulCommitCount(t)

CounterStep ==
    \/ \E name \in OtherCounterNames : CounterAdd(name)
    \/ ScopeMutexUpdate

ProgressStep ==
    \/ \E event \in Events \ {"Finished"} : SendQueued(event)
    \/ \E event \in Events \ {"Finished"} : SendDropped(event)
    \/ Receive
    \/ CloseSender
    \/ FinishBegin
    \/ FinishSendQueued
    \/ FinishSendDropped
    \/ FinishSendClosed
    \/ FinishReadBack
    \/ IF finishPhase = "Returned" THEN UNCHANGED vars ELSE FALSE

Next == BeginCollection \/ TimingStep \/ CounterStep \/ ProgressStep

TypeOK ==
    /\ senderState \in SenderStates
    /\ queue \in Seq(Events)
    /\ Len(queue) <= ChannelCapacity
    /\ dropped \in 0..MaxCounter
    /\ finishPhase \in {"Idle", "Snapshot", "AfterEmit", "Returned"}
    /\ summaryDropped \in 0..MaxCounter
    /\ finishedEventPublished \in BOOLEAN
    /\ finishedEventDrop \in 0..MaxCounter
    /\ reportedDropped \in 0..MaxCounter
    /\ phaseReady \in BOOLEAN
    /\ phaseSlots \in [PhaseSlots -> TimeValues]
    /\ requestSamples \subseteq Times
    /\ responseSamples \subseteq Times
    /\ commitSamples \subseteq Times
    /\ counters \in [CounterNames -> 0..MaxCounter]
    /\ scopeWall \in 0..MaxCounter
    /\ scopePages \in 0..MaxCounter
    /\ scopeRetries \in 0..MaxCounter

ProgressDropBound == dropped <= MaxCounter
FirstRequestMinimum ==
    IF requestSamples = {} THEN phaseSlots["first-request"] = NoTime
    ELSE phaseSlots["first-request"] = Minimum(requestSamples)
LatestPhaseValues ==
    /\ (responseSamples = {} => phaseSlots["last-response"] = NoTime)
    /\ (responseSamples # {} => phaseSlots["last-response"] = Maximum(responseSamples))
    /\ (commitSamples = {} => phaseSlots["final-commit"] = NoTime)
    /\ (commitSamples # {} =>
          (phaseSlots["final-commit"] = NoTime \/ phaseSlots["final-commit"] \in commitSamples))
CommitAtExit ==
    (phaseSlots["exit"] # NoTime /\ commitSamples # {}) =>
        phaseSlots["final-commit"] = Maximum(commitSamples)
ResponseFollowsRequest ==
    phaseSlots["last-response"] # NoTime =>
        (phaseSlots["first-request"] # NoTime /\
         phaseSlots["first-request"] <= phaseSlots["last-response"])
ExitAfterPhases ==
    phaseSlots["exit"] # NoTime =>
        \A slot \in PhaseSlots \ {"exit"} : phaseSlots[slot] <= phaseSlots["exit"]
PhaseSlotType == phaseSlots["exit"] \in TimeValues
ReturnedDropCount == (finishPhase = "Returned" => reportedDropped = dropped)
FinishedSnapshotConsistent ==
    (finishedEventPublished => finishedEventDrop = summaryDropped)
CountersSaturate == \A name \in CounterNames : counters[name] <= MaxCounter

Safety == /\ TypeOK
          /\ ProgressDropBound
          /\ FirstRequestMinimum
          /\ LatestPhaseValues
          /\ CommitAtExit
          /\ ResponseFollowsRequest
          /\ ExitAfterPhases
          /\ PhaseSlotType
          /\ ReturnedDropCount
          /\ FinishedSnapshotConsistent
          /\ CountersSaturate

RegularSend == \E event \in Events \ {"Finished"} : SendQueued(event) \/ SendDropped(event)

FinishEventuallyReturns == finishPhase = "Snapshot" ~> finishPhase = "Returned"
Spec == Init /\ [][Next]_vars
FairSpec == Spec
    /\ WF_vars(BeginCollection)
    /\ \A stamp \in Times : WF_vars(FirstRequest(stamp))
    /\ \A slot \in LatestSlots :
          \A sample \in Times : WF_vars(LatestUpdate(slot, sample) \/ LatestNoChange(slot, sample))
    /\ \A exitSample \in Times : WF_vars(ExitCollection(exitSample))
    /\ \A counterName \in OtherCounterNames : WF_vars(CounterAdd(counterName))
    /\ \A commitSample \in Times : WF_vars(SuccessfulCommitCount(commitSample))
    /\ WF_vars(ScopeMutexUpdate)
    /\ WF_vars(RegularSend \/ Receive \/ CloseSender)
    /\ WF_vars(FinishBegin)
    /\ WF_vars(FinishSendQueued \/ FinishSendDropped \/ FinishSendClosed)
    /\ WF_vars(FinishReadBack)
\* Component checks share the exact actions above. Each omits steps that
\* stutter on its observations. See README for the projection argument.
ProgressSpec ==
    /\ Init /\ [][BeginCollection \/ ProgressStep]_vars
    /\ WF_vars(FinishSendQueued \/ FinishSendDropped \/ FinishSendClosed)
    /\ WF_vars(FinishReadBack)
ClockSpec ==
    Init /\ [][BeginCollection \/ TimingStep
               \/ (phaseSlots["exit"] # NoTime /\ UNCHANGED vars)]_vars
CounterSpec == Init /\ [][BeginCollection \/ CounterStep]_vars

THEOREM FairSpec => FinishEventuallyReturns
====
