------------------------ MODULE ControlRetryRestart -------------------------
EXTENDS Naturals, FiniteSets
CONSTANT Fault
ASSUME Fault \in {"none", "skip-retire", "claim-with-retire", "stale-recovery", "drop-cancel-event"}

Jobs == 1..2
OldBudget == 3
NewBudget == 1
VARIABLES state, attempt, cancelled, epoch, live, budget, event, poll, retired
vars == <<state, attempt, cancelled, epoch, live, budget, event, poll, retired>>

Init ==
    /\ state = [j \in Jobs |-> "queued"]
    /\ attempt = [j \in Jobs |-> 0]
    /\ cancelled = [j \in Jobs |-> FALSE]
    /\ epoch = 1
    /\ live = TRUE
    /\ budget = OldBudget
    /\ event = [j \in Jobs |-> "submitted"]
    /\ poll = "none"
    /\ retired = {}

Running == {j \in Jobs : state[j] = "running"}
Queued == {j \in Jobs : state[j] = "queued"}
Exhausted == {j \in Queued : attempt[j] >= budget}
First(S) == CHOOSE j \in S : \A k \in S : j <= k

LoseOwner ==
    /\ live
    /\ live' = FALSE
    /\ UNCHANGED <<state, attempt, cancelled, epoch, budget, event, poll, retired>>

RequestCancel(j) ==
    /\ live /\ j \in Running /\ ~cancelled[j]
    /\ cancelled' = [cancelled EXCEPT ![j] = TRUE]
    /\ event' = IF Fault = "drop-cancel-event" THEN event
                ELSE [event EXCEPT ![j] = "cancel_requested"]
    /\ UNCHANGED <<state, attempt, epoch, live, budget, poll, retired>>

\* jobs.rs:253 cancel() accepts any nonterminal job: a queued job is cancelled
\* in the same transaction (state=4, finished_ms set, error_code 'cancelled')
\* and a cancel_requested event is recorded. Mirrors ControlJobLifecycle
\* Cancel's queued branch.
CancelQueued(j) ==
    /\ live /\ j \in Queued /\ ~cancelled[j]
    /\ cancelled' = [cancelled EXCEPT ![j] = TRUE]
    /\ state' = [state EXCEPT ![j] = "cancelled"]
    /\ event' = IF Fault = "drop-cancel-event" THEN event
                ELSE [event EXCEPT ![j] = "cancel_requested"]
    /\ UNCHANGED <<attempt, epoch, live, budget, poll, retired>>

Settle(j) ==
    /\ live /\ j \in Running
    /\ state' = [state EXCEPT ![j] = IF cancelled[j] THEN "cancelled" ELSE "done"]
    /\ event' = [event EXCEPT ![j] = "settled"]
    /\ UNCHANGED <<attempt, cancelled, epoch, live, budget, poll, retired>>

RecoveredState(j, b) ==
    IF cancelled[j] THEN "cancelled"
    ELSE IF attempt[j] >= b THEN "failed" ELSE "queued"

RecoveredEvent(j, b) ==
    CASE RecoveredState(j, b) = "cancelled" -> "recovered_cancelled"
      [] RecoveredState(j, b) = "failed" -> "recovery_exhausted"
      [] OTHER -> "recovered"

Acquire(b) ==
    /\ ~live /\ epoch < 4
    /\ b \in {budget, NewBudget}
    /\ epoch' = epoch + 1 /\ live' = TRUE /\ budget' = b
    /\ LET applied == IF Fault = "stale-recovery" THEN budget ELSE b
       IN /\ state' = [j \in Jobs |-> IF j \in Running THEN RecoveredState(j, applied)
                                      ELSE state[j]]
          /\ event' = [j \in Jobs |-> IF j \in Running THEN RecoveredEvent(j, applied)
                                      ELSE event[j]]
    /\ UNCHANGED <<attempt, cancelled, poll, retired>>

Poll ==
    /\ live /\ Running = {}
    /\ IF Exhausted # {} /\ Fault # "skip-retire"
       THEN LET j == First(Exhausted)
                eligible == Queued \ Exhausted
            IN IF Fault = "claim-with-retire" /\ eligible # {}
               THEN LET k == First(eligible)
                    IN /\ state' = [state EXCEPT ![j] = "failed", ![k] = "running"]
                       /\ attempt' = [attempt EXCEPT ![k] = @ + 1]
                       /\ event' = [event EXCEPT ![j] = "recovery_exhausted", ![k] = "started"]
                       /\ poll' = "claim"
                       /\ retired' = retired \cup {j}
               ELSE /\ state' = [state EXCEPT ![j] = "failed"]
                    /\ UNCHANGED attempt
                    /\ event' = [event EXCEPT ![j] = "recovery_exhausted"]
                    /\ poll' = "none"
                    /\ retired' = retired \cup {j}
       ELSE IF Queued # {}
            THEN LET j == First(Queued)
                 IN /\ state' = [state EXCEPT ![j] = "running"]
                    /\ attempt' = [attempt EXCEPT ![j] = @ + 1]
                    /\ event' = [event EXCEPT ![j] = "started"]
                    /\ poll' = "claim"
                    /\ UNCHANGED retired
            ELSE /\ UNCHANGED <<state, attempt, event, retired>>
                 /\ poll' = "none"
    /\ UNCHANGED <<cancelled, epoch, live, budget>>

Next ==
    \/ LoseOwner
    \/ \E j \in Jobs : RequestCancel(j) \/ CancelQueued(j) \/ Settle(j)
    \/ \E b \in {OldBudget, NewBudget} : Acquire(b)
    \/ Poll

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ state \in [Jobs -> {"queued", "running", "failed", "cancelled", "done"}]
    /\ attempt \in [Jobs -> 0..(OldBudget + 1)]
    /\ cancelled \in [Jobs -> BOOLEAN]
    /\ event \in [Jobs -> {"submitted", "started", "recovered", "recovered_cancelled",
                           "recovery_exhausted", "settled", "cancel_requested"}]
    /\ epoch \in 1..4 /\ live \in BOOLEAN /\ budget \in {OldBudget, NewBudget}
    /\ poll \in {"none", "claim"}
    /\ retired \subseteq Jobs
    /\ Cardinality(Running) <= 1

ClaimWithinBudget == [][Poll => \A j \in Jobs : attempt'[j] > attempt[j] => attempt'[j] <= budget]_vars
RetireSeparately ==
    [][(Poll /\ Exhausted # {}) =>
        LET j == First(Exhausted) IN
        /\ state' = [state EXCEPT ![j] = "failed"]
        /\ event' = [event EXCEPT ![j] = "recovery_exhausted"]
        /\ attempt' = attempt
        /\ poll' = "none"
        /\ retired' = retired \cup {j}]_vars
RecoverWithNewBudget ==
    [][(epoch' # epoch) => \A j \in Jobs :
       IF j \in Running
       THEN /\ state'[j] = RecoveredState(j, budget')
            /\ event'[j] = RecoveredEvent(j, budget')
            /\ attempt'[j] = attempt[j]
       ELSE /\ state'[j] = state[j]
            /\ event'[j] = event[j]
            /\ attempt'[j] = attempt[j]]_vars

RunningCancelHasEvent ==
    \A j \in Running : cancelled[j] => event[j] = "cancel_requested"

NoRunningCancel == \A j \in Running : ~cancelled[j]

\* A job cancelled with attempt 0 was never claimed (Running requires a claim,
\* which increments attempt), so it can only come from CancelQueued; under
\* Fault = "none" its event must be the cancellation event.
QueuedCancelTerminalWithEvent ==
    \A j \in Jobs :
        (state[j] = "cancelled" /\ attempt[j] = 0) => event[j] = "cancel_requested"

NoQueuedExhaustedAfterLower == ~(live /\ budget = NewBudget /\ Exhausted # {})
NoRetireThenOtherClaim ==
    ~(budget = NewBudget /\ 1 \in retired /\ state[1] = "failed" /\ event[1] = "recovery_exhausted"
      /\ state[2] = "running" /\ attempt[2] = 1)
=============================================================================
