---- MODULE FleetOrchestration ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    Accounts, NoReport,
    Pending, Running, Draining, Finalizing, Settled,
    Complete, Partial, Failed, Cancelled, TimedOut, Busy, ContractMismatch,
    MaxActive, TimeoutTicks, GraceTicks, MaxClock, MaxReports,
    BrokenCancellationFence, BrokenDuplicateRecord

ASSUME
    /\ Accounts # {}
    /\ MaxActive \in 1..Cardinality(Accounts)
    /\ TimeoutTicks \in 1..MaxClock
    /\ GraceTicks \in 1..MaxClock
    /\ MaxClock \in Nat
    /\ MaxReports \in Cardinality(Accounts)..(2 * Cardinality(Accounts))

Phases == {Pending, Running, Draining, Finalizing, Settled}
Outcomes == {Complete, Partial, Failed, Cancelled, TimedOut, Busy, ContractMismatch}
NormalOutcomes == {Complete, Partial, Failed, Busy, ContractMismatch}
DrainOutcomes == {Cancelled, TimedOut}

VARIABLES
    now, parentCancelled,
    phase, hasSlot, deadlineAt, drainAt, drainOutcome,
    effectStarted, effectInFlight, postCancelEffects,
    proposedOutcome, reports, recorded, reportMultiplicity,
    totalReports, outcomeTotals

vars == <<now, parentCancelled, phase, hasSlot, deadlineAt, drainAt,
          drainOutcome, effectStarted, effectInFlight, postCancelEffects,
          proposedOutcome, reports, recorded, reportMultiplicity,
          totalReports, outcomeTotals>>

Init ==
    /\ now = 0
    /\ parentCancelled = FALSE
    /\ phase = [a \in Accounts |-> Pending]
    /\ hasSlot = [a \in Accounts |-> FALSE]
    /\ deadlineAt = [a \in Accounts |-> 0]
    /\ drainAt = [a \in Accounts |-> 0]
    /\ drainOutcome = [a \in Accounts |-> NoReport]
    /\ effectStarted = [a \in Accounts |-> FALSE]
    /\ effectInFlight = [a \in Accounts |-> FALSE]
    /\ postCancelEffects = 0
    /\ proposedOutcome = [a \in Accounts |-> NoReport]
    /\ reports = [a \in Accounts |-> NoReport]
    /\ recorded = {}
    /\ reportMultiplicity = [a \in Accounts |-> 0]
    /\ totalReports = 0
    /\ outcomeTotals = [o \in Outcomes |-> 0]

ActiveSlots == Cardinality({a \in Accounts : hasSlot[a]})

\* The final clock bucket represents all later timer firings. No pending
\* deadline can lie beyond the horizon of this finite abstraction.
TimerAfter(ticks) == IF now + ticks > MaxClock THEN MaxClock ELSE now + ticks

Admit(a) ==
    /\ a \in Accounts
    /\ phase[a] = Pending
    /\ ~parentCancelled
    /\ ActiveSlots < MaxActive
    /\ phase' = [phase EXCEPT ![a] = Running]
    /\ hasSlot' = [hasSlot EXCEPT ![a] = TRUE]
    /\ deadlineAt' = [deadlineAt EXCEPT ![a] = TimerAfter(TimeoutTicks)]
    /\ UNCHANGED <<now, parentCancelled, drainAt, drainOutcome,
                    effectStarted, effectInFlight, postCancelEffects,
                    proposedOutcome, reports, recorded, reportMultiplicity,
                    totalReports, outcomeTotals>>

CancelParent ==
    /\ parentCancelled = FALSE
    /\ parentCancelled' = TRUE
    /\ UNCHANGED <<now, phase, hasSlot, deadlineAt, drainAt, drainOutcome,
                    effectStarted, effectInFlight, postCancelEffects,
                    proposedOutcome, reports, recorded, reportMultiplicity,
                    totalReports, outcomeTotals>>

ReportCancelledBeforeStart(a) ==
    /\ a \in Accounts
    /\ parentCancelled
    /\ phase[a] = Pending
    /\ phase' = [phase EXCEPT ![a] = Finalizing]
    /\ proposedOutcome' = [proposedOutcome EXCEPT ![a] = Cancelled]
    /\ UNCHANGED <<now, parentCancelled, hasSlot, deadlineAt, drainAt,
                    drainOutcome, effectStarted, effectInFlight,
                    postCancelEffects, reports, recorded, reportMultiplicity,
                    totalReports, outcomeTotals>>

BeginParentDrain(a) ==
    /\ a \in Accounts
    /\ parentCancelled
    /\ phase[a] = Running
    /\ phase' = [phase EXCEPT ![a] = Draining]
    /\ drainAt' = [drainAt EXCEPT ![a] = TimerAfter(GraceTicks)]
    /\ drainOutcome' = [drainOutcome EXCEPT ![a] = Cancelled]
    /\ UNCHANGED <<now, parentCancelled, hasSlot, deadlineAt,
                    effectStarted, effectInFlight, postCancelEffects,
                    proposedOutcome, reports, recorded, reportMultiplicity,
                    totalReports, outcomeTotals>>

BeginDeadlineDrain(a) ==
    /\ a \in Accounts
    /\ ~parentCancelled
    /\ phase[a] = Running
    /\ now >= deadlineAt[a]
    /\ phase' = [phase EXCEPT ![a] = Draining]
    /\ drainAt' = [drainAt EXCEPT ![a] = TimerAfter(GraceTicks)]
    /\ drainOutcome' = [drainOutcome EXCEPT ![a] = TimedOut]
    /\ UNCHANGED <<now, parentCancelled, hasSlot, deadlineAt,
                    effectStarted, effectInFlight, postCancelEffects,
                    proposedOutcome, reports, recorded, reportMultiplicity,
                    totalReports, outcomeTotals>>

StartEffect(a) ==
    /\ a \in Accounts
    /\ phase[a] = Running
    /\ ~effectStarted[a]
    /\ (phase[a] = Running \/ BrokenCancellationFence)
    /\ effectStarted' = [effectStarted EXCEPT ![a] = TRUE]
    /\ effectInFlight' = [effectInFlight EXCEPT ![a] = TRUE]
    /\ postCancelEffects' = IF phase[a] = Running
                              THEN postCancelEffects
                              ELSE postCancelEffects + 1
    /\ UNCHANGED <<now, parentCancelled, phase, hasSlot, deadlineAt,
                    drainAt, drainOutcome, proposedOutcome, reports, recorded,
                    reportMultiplicity, totalReports, outcomeTotals>>

StartEffectAfterCancellation(a) ==
    /\ BrokenCancellationFence
    /\ a \in Accounts
    /\ phase[a] = Draining
    /\ ~effectStarted[a]
    /\ effectStarted' = [effectStarted EXCEPT ![a] = TRUE]
    /\ effectInFlight' = [effectInFlight EXCEPT ![a] = TRUE]
    /\ postCancelEffects' = postCancelEffects + 1
    /\ UNCHANGED <<now, parentCancelled, phase, hasSlot, deadlineAt,
                    drainAt, drainOutcome, proposedOutcome, reports, recorded,
                    reportMultiplicity, totalReports, outcomeTotals>>

FinishEffect(a) ==
    /\ a \in Accounts
    /\ effectInFlight[a]
    /\ phase[a] \in {Running, Draining}
    /\ effectInFlight' = [effectInFlight EXCEPT ![a] = FALSE]
    /\ UNCHANGED <<now, parentCancelled, phase, hasSlot, deadlineAt,
                    drainAt, drainOutcome, effectStarted, postCancelEffects,
                    proposedOutcome, reports, recorded, reportMultiplicity,
                    totalReports, outcomeTotals>>

FinishNormally(a, result) ==
    /\ a \in Accounts
    /\ result \in NormalOutcomes
    /\ phase[a] = Running
    /\ ~effectInFlight[a]
    /\ phase' = [phase EXCEPT ![a] = Finalizing]
    /\ proposedOutcome' = [proposedOutcome EXCEPT ![a] = result]
    /\ UNCHANGED <<now, parentCancelled, hasSlot, deadlineAt, drainAt,
                    drainOutcome, effectStarted, effectInFlight,
                    postCancelEffects, reports, recorded, reportMultiplicity,
                    totalReports, outcomeTotals>>

FinishDraining(a) ==
    /\ a \in Accounts
    /\ phase[a] = Draining
    /\ (~effectInFlight[a] \/ now >= drainAt[a])
    /\ phase' = [phase EXCEPT ![a] = Finalizing]
    /\ proposedOutcome' = [proposedOutcome EXCEPT ![a] = drainOutcome[a]]
    /\ effectInFlight' = [effectInFlight EXCEPT ![a] = FALSE]
    /\ UNCHANGED <<now, parentCancelled, hasSlot, deadlineAt, drainAt,
                    drainOutcome, effectStarted, postCancelEffects,
                    reports, recorded, reportMultiplicity, totalReports,
                    outcomeTotals>>

RecordOutcome(a) ==
    /\ a \in Accounts
    /\ phase[a] = Finalizing
    /\ proposedOutcome[a] \in Outcomes
    /\ a \notin recorded
    /\ phase' = [phase EXCEPT ![a] = Settled]
    /\ hasSlot' = [hasSlot EXCEPT ![a] = FALSE]
    /\ reports' = [reports EXCEPT ![a] = proposedOutcome[a]]
    /\ recorded' = recorded \cup {a}
    /\ reportMultiplicity' = [reportMultiplicity EXCEPT ![a] = @ + 1]
    /\ totalReports' = totalReports + 1
    /\ outcomeTotals' = [outcomeTotals EXCEPT ![proposedOutcome[a]] = @ + 1]
    /\ UNCHANGED <<now, parentCancelled, deadlineAt, drainAt, drainOutcome,
                    effectStarted, effectInFlight, postCancelEffects,
                    proposedOutcome>>

DuplicateOutcome(a) ==
    /\ BrokenDuplicateRecord
    /\ a \in recorded
    /\ reportMultiplicity[a] < 2
    /\ reportMultiplicity' = [reportMultiplicity EXCEPT ![a] = @ + 1]
    /\ totalReports' = totalReports + 1
    /\ outcomeTotals' = [outcomeTotals EXCEPT ![reports[a]] = @ + 1]
    /\ UNCHANGED <<now, parentCancelled, phase, hasSlot, deadlineAt,
                    drainAt, drainOutcome, effectStarted, effectInFlight,
                    postCancelEffects, proposedOutcome, reports, recorded>>

AdvanceTime ==
    /\ now < MaxClock
    /\ now' = now + 1
    /\ UNCHANGED <<parentCancelled, phase, hasSlot, deadlineAt, drainAt,
                    drainOutcome, effectStarted, effectInFlight,
                    postCancelEffects, proposedOutcome, reports, recorded,
                    reportMultiplicity, totalReports, outcomeTotals>>

Next ==
    \/ \E a \in Accounts : Admit(a)
    \/ CancelParent
    \/ \E a \in Accounts : ReportCancelledBeforeStart(a)
    \/ \E a \in Accounts : BeginParentDrain(a)
    \/ \E a \in Accounts : BeginDeadlineDrain(a)
    \/ \E a \in Accounts : StartEffect(a)
    \/ \E a \in Accounts : StartEffectAfterCancellation(a)
    \/ \E a \in Accounts : FinishEffect(a)
    \/ \E a \in Accounts : \E o \in NormalOutcomes : FinishNormally(a, o)
    \/ \E a \in Accounts : FinishDraining(a)
    \/ \E a \in Accounts : RecordOutcome(a)
    \/ \E a \in Accounts : DuplicateOutcome(a)
    \/ AdvanceTime
    \/ UNCHANGED vars

TypeOK ==
    /\ now \in 0..MaxClock
    /\ parentCancelled \in BOOLEAN
    /\ phase \in [Accounts -> Phases]
    /\ hasSlot \in [Accounts -> BOOLEAN]
    /\ deadlineAt \in [Accounts -> 0..MaxClock]
    /\ drainAt \in [Accounts -> 0..MaxClock]
    /\ drainOutcome \in [Accounts -> {NoReport, Cancelled, TimedOut}]
    /\ effectStarted \in [Accounts -> BOOLEAN]
    /\ effectInFlight \in [Accounts -> BOOLEAN]
    /\ postCancelEffects \in 0..Cardinality(Accounts)
    /\ proposedOutcome \in [Accounts -> {NoReport} \cup Outcomes]
    /\ reports \in [Accounts -> {NoReport} \cup Outcomes]
    /\ recorded \subseteq Accounts
    /\ reportMultiplicity \in [Accounts -> 0..2]
    /\ totalReports \in 0..MaxReports
    /\ outcomeTotals \in [Outcomes -> 0..MaxReports]

AdmissionBound == ActiveSlots <= MaxActive
NoPostCancelStart == postCancelEffects = 0
NoEffectAfterSettlement ==
    \A a \in Accounts : phase[a] = Settled => ~effectInFlight[a]
ReportsExactlyOnce ==
    /\ totalReports = Cardinality(recorded)
    /\ recorded = {a \in Accounts : reports[a] # NoReport}
    /\ \A a \in Accounts :
         reportMultiplicity[a] = IF a \in recorded THEN 1 ELSE 0
OutcomeTotalsAccurate ==
    \A o \in Outcomes :
      outcomeTotals[o] = Cardinality({a \in recorded : reports[a] = o})
AllSelectedAccountsSettled ==
    \A a \in Accounts : phase[a] = Settled <=> a \in recorded

Safety ==
    /\ TypeOK
    /\ AdmissionBound
    /\ NoPostCancelStart
    /\ NoEffectAfterSettlement
    /\ ReportsExactlyOnce
    /\ OutcomeTotalsAccurate
    /\ AllSelectedAccountsSettled

FairSpec ==
    Init /\ [][Next]_vars
    /\ WF_vars(AdvanceTime)
    /\ \A a \in Accounts :
        WF_vars(Admit(a))
        /\ WF_vars(ReportCancelledBeforeStart(a))
        /\ WF_vars(BeginParentDrain(a))
        /\ WF_vars(BeginDeadlineDrain(a))
        /\ WF_vars(StartEffect(a))
        /\ WF_vars(FinishNormally(a, Complete))
        /\ WF_vars(FinishNormally(a, Partial))
        /\ WF_vars(FinishNormally(a, Failed))
        /\ WF_vars(FinishNormally(a, Busy))
        /\ WF_vars(FinishNormally(a, ContractMismatch))
        /\ WF_vars(FinishDraining(a))
        /\ WF_vars(RecordOutcome(a))

EverySelectedAccountEventuallyReported ==
    \A a \in Accounts : <> (a \in recorded)

ShutdownEventuallyReportsAll ==
    parentCancelled ~> (\A a \in Accounts : a \in recorded)

Spec == Init /\ [][Next]_vars

====
