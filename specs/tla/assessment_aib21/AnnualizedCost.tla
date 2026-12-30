---- MODULE AnnualizedCost ----
EXTENDS Naturals, Integers, FiniteSets

CONSTANTS Scenario, Periods
ASSUME /\ Scenario \in {"happy", "adverse", "boundary", "recovery", "varied-rate", "missing-rate"}
       /\ Periods = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13}

Amounts == {-10, -3, -1, 0, 1, 3, 10, 20}
NoRate == "missing-rate"
FxRateValues == {"one", "two"}
FxRates == {NoRate} \cup FxRateValues

VARIABLES phase, start, finish, coverage, values, rates, result, recovered, priorAccepted, zeroDuration
vars == <<phase, start, finish, coverage, values, rates, result, recovered, priorAccepted, zeroDuration>>

Phases == {"input", "accepted", "rejected"}
Statuses == {"complete", "partial", "missing", "unobserved"}
AcceptedResults == -240..480
StatusResults == {-1, -2, -3}

InitialStart == 1
InitialFinish == IF Scenario = "boundary" THEN 1 ELSE 12
InitialCoverage == [p \in Periods |-> IF p \in 1..12 THEN "complete" ELSE "missing"]
InitialRates == [p \in Periods |->
    IF p = 13 \/ (Scenario = "missing-rate" /\ p = 12) THEN NoRate
    ELSE IF Scenario = "varied-rate" /\ p \in 1..6 THEN "two" ELSE "one"]
InitialValues == [p \in Periods |-> IF p \in 1..12 THEN 10 ELSE 0]

Init ==
  /\ phase = "input"
  /\ start = InitialStart
  /\ finish = InitialFinish
  /\ coverage = InitialCoverage
  /\ values = InitialValues
  /\ rates = InitialRates
  /\ result = -1
  /\ recovered = FALSE
  /\ priorAccepted = FALSE
  /\ zeroDuration = (Scenario = "boundary")

ValidWindow == start \in 1..12 /\ finish \in start..13 /\ finish - start < 12
ZeroDuration == zeroDuration
WindowMonths == finish - start + 1
CompleteWindow == ValidWindow /\ \A p \in start..finish : coverage[p] = "complete"
KnownRateWindow == ValidWindow /\ \A p \in start..finish : rates[p] \in FxRateValues
RateValue(rate) == IF rate = "one" THEN 1 ELSE 2
RECURSIVE RateSum(_, _)
RateSum(first, last) ==
    IF first > last THEN 0
  ELSE values[first] * RateValue(rates[first]) + RateSum(first + 1, last)
RoundNearestEven(numerator, denominator) ==
  LET magnitude == IF numerator < 0 THEN -numerator ELSE numerator
      quotient == magnitude \div denominator
      remainder == magnitude % denominator
      roundsUp == 2 * remainder > denominator
                  \/ (2 * remainder = denominator /\ quotient % 2 = 1)
      rounded == quotient + (IF roundsUp THEN 1 ELSE 0)
  IN IF numerator < 0 THEN -rounded ELSE rounded

Annualized == RoundNearestEven(12 * RateSum(start, finish), WindowMonths)

RoundingCase(months, first, second, third, fourth, expected) ==
  [finish |-> months,
   values |-> [p \in Periods |->
      CASE p = 1 -> first [] p = 2 -> second [] p = 3 -> third
        [] p = 4 -> fourth [] OTHER -> 0],
   expected |-> expected]

RoundingCases ==
  {RoundingCase(8, 1, 0, 0, 0, 2),
   RoundingCase(8, 3, 0, 0, 0, 4),
   RoundingCase(8, -1, 0, 0, 0, -2),
   RoundingCase(8, -3, 0, 0, 0, -4),
   RoundingCase(7, 20, 20, 0, 0, 69),
   RoundingCase(7, -10, -10, -10, -10, -69),
   RoundingCase(7, 10, 0, 0, 0, 17),
   RoundingCase(7, -10, 0, 0, 0, -17)}
TransitionValid == phase # "accepted" \/ (ValidWindow /\ ~ZeroDuration /\ CompleteWindow /\ KnownRateWindow)

Accept ==
  /\ phase = "input"
  /\ ~ZeroDuration
  /\ ValidWindow
  /\ CompleteWindow
  /\ KnownRateWindow
  /\ result' = Annualized
  /\ phase' = "accepted"
  /\ priorAccepted' = TRUE
  /\ UNCHANGED <<start, finish, coverage, values, rates, recovered, zeroDuration>>

Reject ==
  /\ phase = "input"
  /\ (~ValidWindow \/ ZeroDuration \/ ~CompleteWindow \/ ~KnownRateWindow)
  /\ result' = IF ~ValidWindow \/ ZeroDuration \/ ~CompleteWindow THEN -2 ELSE -3
  /\ phase' = "rejected"
  /\ UNCHANGED <<start, finish, coverage, values, rates, recovered, priorAccepted, zeroDuration>>

TryRoundingCase ==
  /\ Scenario = "happy"
  /\ phase = "accepted"
  /\ start = InitialStart /\ finish = InitialFinish /\ values = InitialValues
  /\ \E sample \in RoundingCases :
       /\ finish' = sample.finish
       /\ values' = sample.values
  /\ phase' = "input"
  /\ result' = -1
  /\ UNCHANGED <<start, coverage, rates, recovered, priorAccepted, zeroDuration>>

MakeAdverse ==
  /\ (Scenario = "adverse" \/ Scenario = "recovery")
  /\ phase = "accepted"
  /\ priorAccepted
  /\ (Scenario = "adverse" \/ ~recovered)
  /\ coverage' = [coverage EXCEPT ![12] = "partial"]
  /\ phase' = "input"
  /\ result' = -1
  /\ UNCHANGED <<start, finish, values, rates, recovered, priorAccepted, zeroDuration>>

SetAdjacentBoundary ==
  /\ Scenario = "boundary"
  /\ phase = "rejected"
  /\ ZeroDuration
  /\ result = -2
  /\ zeroDuration' = FALSE
  /\ result' = -1
  /\ phase' = "input"
  /\ UNCHANGED <<start, finish, coverage, values, rates, recovered, priorAccepted>>

Recover ==
  /\ Scenario = "recovery"
  /\ phase = "rejected"
  /\ start' = 1
  /\ finish' = 12
  /\ coverage' = [p \in Periods |-> IF p \in 1..12 THEN "complete" ELSE "missing"]
  /\ values' = [p \in Periods |-> IF p \in 1..12 THEN 10 ELSE 0]
  /\ rates' = [p \in Periods |-> IF p \in 1..12 THEN "one" ELSE NoRate]
  /\ zeroDuration' = FALSE
  /\ result' = -1
  /\ phase' = "input"
  /\ recovered' = TRUE
  /\ UNCHANGED priorAccepted

Next == Accept \/ Reject \/ TryRoundingCase \/ MakeAdverse \/ SetAdjacentBoundary \/ Recover
        \/ (phase = "accepted" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ start \in Periods
  /\ finish \in Periods
  /\ coverage \in [Periods -> Statuses]
  /\ values \in [Periods -> Amounts]
  /\ rates \in [Periods -> FxRates]
  /\ result \in (IF phase = "accepted" THEN AcceptedResults ELSE StatusResults)
  /\ recovered \in BOOLEAN
  /\ priorAccepted \in BOOLEAN
  /\ zeroDuration \in BOOLEAN
RoundingCasesCorrect ==
  (Scenario = "happy" /\ phase = "accepted" /\ finish \in {7, 8}) =>
    /\ \E sample \in RoundingCases :
         /\ finish = sample.finish /\ values = sample.values
    /\ \A sample \in RoundingCases :
         (finish = sample.finish /\ values = sample.values) => result = sample.expected

AcceptedHasCompleteEvidence == phase = "accepted" => CompleteWindow
AcceptedHasRateEvidence == phase = "accepted" => KnownRateWindow
AdjacentBoundaryCorrect == Scenario = "boundary" /\ phase = "accepted" => start = 1 /\ finish = 1 /\ result = 120
BoundaryRejected == Scenario = "boundary" /\ phase = "rejected" => ZeroDuration /\ result = -2
AdjacentOneMonthAccepted == Scenario = "boundary" /\ phase = "accepted" => start = 1 /\ finish = 1 /\ ~ZeroDuration /\ result = 120
NoStaleResultAfterReject == phase = "rejected" => result \in {-2, -3}
NoEstimateOutsideAccepted == phase # "accepted" => result < 0
NoUnknownRateIsAccepted == phase = "accepted" => \A p \in start..finish : rates[p] \in FxRateValues
NoStaleEstimateOnRetry == phase = "input" => result = -1
Happy == Scenario = "happy" /\ phase = "accepted" /\ start = 1 /\ finish = 12 /\ result = 120
Adverse == Scenario = "adverse" /\ priorAccepted /\ coverage[12] = "partial"
  /\ phase = "rejected" /\ result = -2
Boundary == Scenario = "boundary" /\ phase = "accepted" /\ ~ZeroDuration /\ start = 1 /\ finish = 1 /\ result = 120
RecoveryWitness == Scenario = "recovery" /\ recovered /\ phase = "accepted"
  /\ start = 1
  /\ finish = 12
  /\ result = 120
RateFixturesCorrect ==
  /\ (Scenario = "varied-rate" /\ phase = "accepted" => result = 180)
  /\ (Scenario = "missing-rate" => /\ phase # "accepted"
       /\ (phase = "rejected" => result = -3))
ReachedVariedRate == Scenario = "varied-rate" /\ phase = "accepted" /\ result = 180
ReachedMissingRate == Scenario = "missing-rate" /\ phase = "rejected" /\ result = -3
NotReachedVariedRate == ~ReachedVariedRate
NotReachedMissingRate == ~ReachedMissingRate

NotReachedHappy == ~Happy
NotReachedAdverse == ~Adverse
NotReachedBoundary == ~Boundary
NotReachedRecovery == ~RecoveryWitness
====
