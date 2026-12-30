---- MODULE CostReconciliation ----
EXTENDS Integers, FiniteSets, Sequences

CONSTANTS Scenario, CurAmount, CeAmount, Tolerance
Scenarios == {"happy", "failure", "edge", "missing", "partial", "partial-ce", "partial-empty", "unobserved-cur", "negative-delta", "empty-cur", "empty-ce", "no-rows-observed", "boundary-recovery", "adjacent", "estimated-ce"}
Accounts == {"A", "B"}
Periods == {"jan", "missing"}
Metrics == {"unblended", "amortized"}
Currencies == {"USD", "EUR"}
Coverage == {"complete", "partial", "unobserved"}
Phases == {"initial", "accepted", "adverse", "rejected", "recovery-ready", "final"}

VARIABLES phase, curAccount, ceAccount, curPeriod, cePeriod, curMetric, ceMetric,
    curCurrency, ceCurrency, curCoverage, ceCoverage, curRowsObserved, ceRowsObserved, ceEstimated,
    curValue, ceValue, tolerance, result, history
vars == <<phase, curAccount, ceAccount, curPeriod, cePeriod, curMetric, ceMetric,
    curCurrency, ceCurrency, curCoverage, ceCoverage, curRowsObserved, ceRowsObserved, ceEstimated,
    curValue, ceValue, tolerance, result, history>>

ScopeMatches == (curAccount = ceAccount) /\ (curPeriod = cePeriod)
    /\ (curMetric = ceMetric) /\ (curCurrency = ceCurrency)
ScopeKnown == (curPeriod = "jan") /\ (cePeriod = "jan")
EvidenceComplete == curCoverage = "complete" /\ ceCoverage = "complete"
CurAmountKnown == curCoverage = "complete" \/ (curCoverage = "partial" /\ curRowsObserved)
CeAmountKnown == ceRowsObserved
CurAmountOutput == IF CurAmountKnown THEN curValue ELSE "none"
CeAmountOutput == IF CeAmountKnown THEN ceValue ELSE "none"
InputsComparable == ScopeMatches /\ ScopeKnown /\ EvidenceComplete
    /\ CurAmountKnown /\ ceRowsObserved /\ ~ceEstimated
PartialObservedDelta == ScopeKnown /\ ScopeMatches /\ CurAmountKnown /\ ceRowsObserved
    /\ (curCoverage = "partial" \/ ceCoverage = "partial" \/ ceEstimated)
Delta == curValue - ceValue
WithinTolerance == (-tolerance <= Delta) /\ (Delta <= tolerance)
UnknownResult == [status |-> "unknown", cur |-> "none", ce |-> "none", delta |-> "none"]
UnknownNeverMeansZero == result.status = "unknown" =>
    result.cur = "none" /\ result.ce = "none" /\ result.delta = "none"
ComparableResult == [status |-> "comparable", cur |-> curValue, ce |-> ceValue,
    delta |-> Delta, within |-> WithinTolerance]
IncompleteResult == [status |-> "incomplete", cur |-> CurAmountOutput, ce |-> CeAmountOutput,
    delta |-> "none"]
IncompleteWithDelta == [status |-> "incomplete", cur |-> curValue, ce |-> ceValue,
    delta |-> Delta]
IncomparableResult == [status |-> "incomparable", cur |-> "none", ce |-> "none",
    delta |-> "none"]

Init == /\ Scenario \in Scenarios
    /\ CurAmount \in -1000..1000
    /\ CeAmount \in -1000..1000
    /\ Tolerance \in 0..1000
    /\ phase = "initial"
    /\ curAccount = "A"
    /\ ceAccount = (IF Scenario = "failure" THEN "B" ELSE "A")
    /\ curPeriod = (IF Scenario = "missing" THEN "missing" ELSE "jan")
    /\ cePeriod = (IF Scenario = "missing" THEN "missing" ELSE "jan")
    /\ curMetric = "unblended" /\ ceMetric = "unblended"
    /\ curCurrency = "USD" /\ ceCurrency = "USD"
    /\ curCoverage = (IF Scenario = "partial" THEN "partial"
        ELSE IF Scenario = "partial-empty" THEN "partial"
        ELSE IF Scenario = "unobserved-cur" THEN "unobserved" ELSE "complete")
    /\ ceCoverage = (IF Scenario = "empty-ce" THEN "unobserved"
        ELSE IF Scenario = "no-rows-observed" THEN "unobserved"
        ELSE IF Scenario = "partial-ce" THEN "partial" ELSE "complete")
    /\ curRowsObserved = (IF Scenario = "empty-cur" THEN FALSE
        ELSE IF Scenario = "partial-empty" THEN FALSE
        ELSE IF Scenario = "unobserved-cur" THEN FALSE ELSE TRUE)
    /\ ceRowsObserved = (IF Scenario = "empty-ce" THEN FALSE
        ELSE IF Scenario = "no-rows-observed" THEN FALSE ELSE TRUE)
    /\ ceEstimated = (Scenario = "estimated-ce")
    /\ curValue = (IF Scenario = "empty-cur" THEN 0
        ELSE IF Scenario = "partial-empty" THEN 0
        ELSE IF Scenario = "unobserved-cur" THEN 0 ELSE CurAmount)
    /\ ceValue = (IF Scenario = "empty-ce" THEN 0
        ELSE IF Scenario = "no-rows-observed" THEN 0 ELSE CeAmount)
    /\ tolerance = Tolerance
    /\ result = UnknownResult
    /\ history = <<>>

EvaluateInitial == /\ phase = "initial"
    /\ result' = (IF ~ScopeKnown THEN IncompleteResult
          ELSE IF ~ScopeMatches THEN IncomparableResult
          ELSE IF InputsComparable THEN ComparableResult
          ELSE IF PartialObservedDelta THEN IncompleteWithDelta
          ELSE IncompleteResult)
    /\ phase' = (IF Scenario = "boundary-recovery" THEN "accepted" ELSE "final")
    /\ history' = Append(history, result'.status)
    /\ UNCHANGED <<curAccount, ceAccount, curPeriod, cePeriod, curMetric, ceMetric,
        curCurrency, ceCurrency, curCoverage, ceCoverage, curRowsObserved, ceRowsObserved, ceEstimated,
        curValue, ceValue, tolerance>>

AdverseAfterSuccess == /\ Scenario = "boundary-recovery" /\ phase = "accepted"
    /\ result.status = "comparable" /\ result.delta = tolerance /\ result.within
    /\ result' = UnknownResult
    /\ ceAccount' = "B"
    /\ phase' = "adverse"
    /\ UNCHANGED <<curAccount, curPeriod, cePeriod, curMetric, ceMetric,
        curCurrency, ceCurrency, curCoverage, ceCoverage, curRowsObserved, ceRowsObserved, ceEstimated,
        curValue, ceValue, tolerance, history>>

EvaluateAdverse == /\ phase = "adverse"
    /\ result' = (IF ~ScopeKnown THEN IncompleteResult
          ELSE IF ~ScopeMatches THEN IncomparableResult
          ELSE IF InputsComparable THEN ComparableResult
          ELSE IF PartialObservedDelta THEN IncompleteWithDelta
          ELSE IncompleteResult)
    /\ phase' = "rejected"
    /\ history' = Append(history, result'.status)
    /\ UNCHANGED <<curAccount, ceAccount, curPeriod, cePeriod, curMetric, ceMetric,
        curCurrency, ceCurrency, curCoverage, ceCoverage, curRowsObserved, ceRowsObserved, ceEstimated,
        curValue, ceValue, tolerance>>

Recover == /\ Scenario = "boundary-recovery" /\ phase = "rejected"
    /\ result' = UnknownResult
    /\ ceAccount' = "A"
    /\ phase' = "recovery-ready"
    /\ UNCHANGED <<curAccount, curPeriod, cePeriod, curMetric, ceMetric,
        curCurrency, ceCurrency, curCoverage, ceCoverage, curRowsObserved, ceRowsObserved, ceEstimated,
        curValue, ceValue, tolerance, history>>

EvaluateRecovery == /\ phase = "recovery-ready"
    /\ result' = (IF InputsComparable THEN ComparableResult ELSE IncompleteResult)
    /\ phase' = "final"
    /\ history' = Append(history, result'.status)
    /\ UNCHANGED <<curAccount, ceAccount, curPeriod, cePeriod, curMetric, ceMetric,
        curCurrency, ceCurrency, curCoverage, ceCoverage, curRowsObserved, ceRowsObserved, ceEstimated,
        curValue, ceValue, tolerance>>

Done == /\ phase = "final" /\ UNCHANGED vars
Next == EvaluateInitial \/ AdverseAfterSuccess \/ EvaluateAdverse \/ Recover \/ EvaluateRecovery \/ Done
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK == /\ phase \in Phases
    /\ curAccount \in Accounts /\ ceAccount \in Accounts
    /\ curPeriod \in Periods /\ cePeriod \in Periods
    /\ curMetric \in Metrics /\ ceMetric \in Metrics
    /\ curCurrency \in Currencies /\ ceCurrency \in Currencies
    /\ curCoverage \in Coverage /\ ceCoverage \in Coverage
    /\ curRowsObserved \in BOOLEAN /\ ceRowsObserved \in BOOLEAN /\ ceEstimated \in BOOLEAN
    /\ curValue \in -1000..1000
    /\ ceValue \in -1000..1000
    /\ tolerance \in 0..1000
    /\ result.status \in {"unknown", "incomplete", "incomparable", "comparable"}
    /\ (IF result.status = "comparable" THEN
        /\ result.cur = curValue
        /\ result.ce = ceValue
        /\ result.delta = Delta
    ELSE IF result.status = "incomplete" THEN
        /\ result.cur = CurAmountOutput
        /\ result.ce = CeAmountOutput
        /\ result.delta = (IF PartialObservedDelta THEN Delta ELSE "none")
    ELSE
        /\ result.cur = "none"
        /\ result.ce = "none"
        /\ result.delta = "none")
    /\ history \in Seq({"unknown", "incomplete", "incomparable", "comparable"})

SourcesRemainUnchanged == result.status = "comparable" =>
    result.cur = curValue /\ result.ce = ceValue
CoverageLabelsOutputs == result.status = "incomplete" =>
    result.cur = CurAmountOutput /\ result.ce = CeAmountOutput
DeltaIsExact == result.status = "comparable" => result.delta = curValue - ceValue
ToleranceIsInclusive == result.status = "comparable" =>
    result.within = ((-tolerance <= result.delta) /\ (result.delta <= tolerance))
EvidenceRequired == result.status = "comparable" => InputsComparable
NoDeltaForIncomplete == result.status = "incomplete" =>
    IF PartialObservedDelta THEN result.delta = curValue - ceValue
    ELSE result.delta = "none"
OnlyScopeMismatchIsIncomparable == result.status = "incomparable" => ScopeKnown /\ ~ScopeMatches
NoStaleSuccessAfterAdverse == phase \in {"adverse", "recovery-ready"} => result.status = "unknown"
RecoveryIsFresh == phase = "final" /\ Scenario = "boundary-recovery" =>
    /\ history = <<"comparable", "incomparable", "comparable">> /\ result.status = "comparable"
ScopeRejectionHasNoAmounts == result.status = "incomparable" =>
    result.cur = "none" /\ result.ce = "none" /\ result.delta = "none"
ReachedBoundary == Scenario = "boundary-recovery" /\ phase = "final"
    /\ result.status = "comparable" /\ result.delta = tolerance /\ result.within
ReachedAdjacent == Scenario = "adjacent" /\ phase = "final"
    /\ result.status = "comparable" /\ result.delta = tolerance + 1 /\ ~result.within
RejectedAfterSuccess == Scenario = "boundary-recovery" /\ phase = "rejected"
    /\ result.status = "incomparable" /\ history = <<"comparable", "incomparable">>

ReachedHappy == Scenario = "happy" /\ phase = "final" /\ result.status = "comparable"
    /\ result.delta = CurAmount - CeAmount
ReachedFailure == Scenario = "failure" /\ phase = "final" /\ result.status = "incomparable"
ReachedEdge == Scenario = "edge" /\ phase = "final" /\ result.status = "comparable"
    /\ result.delta = 0 /\ result.within
ReachedZeroBoundary == Scenario = "boundary-recovery" /\ phase = "final"
    /\ result.status = "comparable" /\ tolerance = 0 /\ result.delta = 0 /\ result.within
ReachedNegativeDelta == Scenario = "negative-delta" /\ phase = "final"
    /\ result.status = "comparable" /\ result.delta = CurAmount - CeAmount
    /\ CurAmount < CeAmount
ReachedPartial == Scenario = "partial" /\ phase = "final"
    /\ result.status = "incomplete" /\ result.delta = CurAmount - CeAmount
ReachedPartialCe == Scenario = "partial-ce" /\ phase = "final"
    /\ result.status = "incomplete" /\ result.delta = CurAmount - CeAmount
ReachedEstimatedCe == Scenario = "estimated-ce" /\ phase = "final"
    /\ result.status = "incomplete" /\ result.cur = CurAmount
    /\ result.ce = CeAmount /\ result.delta = CurAmount - CeAmount
ReachedPartialEmpty == Scenario = "partial-empty" /\ phase = "final"
    /\ result.status = "incomplete" /\ result.delta = "none"
ReachedUnobservedCur == Scenario = "unobserved-cur" /\ phase = "final"
    /\ result.status = "incomplete" /\ result.cur = "none" /\ result.delta = "none"
ReachedEmptyCur == Scenario = "empty-cur" /\ phase = "final"
    /\ result.status = "comparable" /\ result.delta = -CeAmount
ReachedEmptyCe == Scenario = "empty-ce" /\ phase = "final"
    /\ result.status = "incomplete" /\ result.delta = "none"
ReachedNoRowsObserved == Scenario = "no-rows-observed" /\ phase = "final"
    /\ result.status = "incomplete" /\ result.delta = "none"
NotReachedEmptyCe == ~ReachedEmptyCe
ReachedMissing == Scenario = "missing" /\ phase = "final" /\ result.status = "incomplete"
ReachedRecovery == Scenario = "boundary-recovery" /\ phase = "final"
    /\ history = <<"comparable", "incomparable", "comparable">>
    /\ result.status = "comparable" /\ result.delta = tolerance /\ result.within
NotReachedRecovery == ~ReachedRecovery
EventuallyAdverse == <>RejectedAfterSuccess
EventuallyHappy == <>ReachedHappy
EventuallyFailure == <>ReachedFailure
EventuallyEdge == <>ReachedEdge
EventuallyMissing == <>ReachedMissing
EventuallyRecovery == <>ReachedRecovery
EventuallyBoundary == <>ReachedBoundary
EventuallyNoRowsObserved == <>ReachedNoRowsObserved
EventuallyAdjacent == <>ReachedAdjacent
EventuallyNegativeDelta == <>ReachedNegativeDelta
EventuallyPartial == <>ReachedPartial
EventuallyPartialCe == <>ReachedPartialCe
EventuallyEstimatedCe == <>ReachedEstimatedCe
EventuallyPartialEmpty == <>ReachedPartialEmpty
EventuallyUnobservedCur == <>ReachedUnobservedCur
EventuallyEmptyCur == <>ReachedEmptyCur
EventuallyEmptyCe == <>ReachedEmptyCe
FinalResultMatchesScenario == phase = "final" =>
    IF Scenario = "happy" THEN ReachedHappy
    ELSE IF Scenario = "failure" THEN ReachedFailure
    ELSE IF Scenario = "edge" THEN ReachedEdge
    ELSE IF Scenario = "missing" THEN ReachedMissing
    ELSE IF Scenario = "partial" THEN ReachedPartial
    ELSE IF Scenario = "partial-ce" THEN ReachedPartialCe
    ELSE IF Scenario = "estimated-ce" THEN ReachedEstimatedCe
    ELSE IF Scenario = "partial-empty" THEN ReachedPartialEmpty
    ELSE IF Scenario = "unobserved-cur" THEN ReachedUnobservedCur
    ELSE IF Scenario = "negative-delta" THEN ReachedNegativeDelta
    ELSE IF Scenario = "empty-cur" THEN ReachedEmptyCur
    ELSE IF Scenario = "empty-ce" THEN ReachedEmptyCe
    ELSE IF Scenario = "no-rows-observed" THEN ReachedNoRowsObserved
    ELSE IF Scenario = "adjacent" THEN ReachedAdjacent
    ELSE ReachedBoundary /\ ReachedRecovery
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedMissing == ~ReachedMissing
NotReachedBoundary == ~ReachedBoundary
NotReachedNoRowsObserved == ~ReachedNoRowsObserved
NotReachedAdjacent == ~ReachedAdjacent
NotReachedAdverse == ~RejectedAfterSuccess
NotReachedZeroBoundary == ~ReachedZeroBoundary
NotReachedNegativeDelta == ~ReachedNegativeDelta
NotReachedPartial == ~ReachedPartial
NotReachedPartialCe == ~ReachedPartialCe
NotReachedPartialEmpty == ~ReachedPartialEmpty
====
