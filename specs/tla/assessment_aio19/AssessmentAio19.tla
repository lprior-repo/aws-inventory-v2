---- MODULE AssessmentAio19 ----
EXTENDS Integers, Sequences

MaxCoefficient == 2000001
MaxWhole == 999
MaxTimestamp == 31
MaxSourcePoints == 6
MaxPhase == 5
QuotaUnit == "Count"
NoValue == [missingChange |-> TRUE]
NoResult == [missingSummary |-> TRUE]

QuotaQuantity(coefficient, scale) == [coefficient |-> coefficient, scale |-> scale]
Normalized(quantity) == quantity.coefficient * (10 ^ (6 - quantity.scale))
QuotaUsageNone == [variant |-> "None"]
QuotaUsageSome(quantity) == [variant |-> "Some", quantity |-> quantity]
QuotaUsagePoint(timestamp, usage) == [timestamp |-> timestamp, usage |-> usage]
UtcWindow(start, end) == [start |-> start, end |-> end]

PointFirst == QuotaUsagePoint(10, QuotaUsageSome(QuotaQuantity(2000001, 6)))
PointUnknown == QuotaUsagePoint(15, QuotaUsageNone)
PointMiddle == QuotaUsagePoint(20, QuotaUsageSome(QuotaQuantity(9, 0)))
PointLast == QuotaUsagePoint(30, QuotaUsageSome(QuotaQuantity(15, 1)))
PointBeforeWindow == QuotaUsagePoint(9, QuotaUsageSome(QuotaQuantity(999, 0)))
PointAfterWindow == QuotaUsagePoint(31, QuotaUsageSome(QuotaQuantity(999, 0)))
Source == <<PointLast, PointBeforeWindow, PointMiddle, PointFirst, PointAfterWindow, PointUnknown>>

AcceptedWindow == UtcWindow(10, 30)
MissingWindow == UtcWindow(15, 15)
SingleSampleWindow == UtcWindow(20, 20)

AcceptedSummary ==
  [minimum |-> QuotaQuantity(15, 1),
   maximum |-> QuotaQuantity(9, 0),
   netChange |-> [direction |-> "Decrease",
                  whole |-> 0,
                  fractional |-> 500001,
                  scale |-> 6]]

SingleSampleSummary ==
  [minimum |-> QuotaQuantity(9, 0),
   maximum |-> QuotaQuantity(9, 0),
   netChange |-> NoValue]

CandidateIndices(window) ==
  {index \in 1..Len(Source) :
     window.start <= Source[index].timestamp /\ Source[index].timestamp <= window.end}

KeyLe(left, right) ==
  Source[left].timestamp < Source[right].timestamp \/
    (Source[left].timestamp = Source[right].timestamp /\ left <= right)

RECURSIVE SortIndices(_)
SortIndices(indices) ==
  IF indices = {}
  THEN <<>>
  ELSE LET first == CHOOSE index \in indices :
               \A other \in indices : KeyLe(index, other)
       IN <<first>> \o SortIndices(indices \ {first})

RECURSIVE ProjectIndices(_)
ProjectIndices(indices) ==
  IF Len(indices) = 0
  THEN <<>>
  ELSE <<Source[Head(indices)]>> \o ProjectIndices(Tail(indices))

QuotaUsageWindow(window) ==
  [unit |-> QuotaUnit,
   window |-> window,
   observations |-> ProjectIndices(SortIndices(CandidateIndices(window)))]

RECURSIVE KnownValues(_, _)
KnownValues(observations, index) ==
  IF index > Len(observations)
  THEN <<>>
  ELSE IF observations[index].usage.variant = "Some"
       THEN <<observations[index].usage.quantity>> \o KnownValues(observations, index + 1)
       ELSE KnownValues(observations, index + 1)

ValueSet(values) == {values[index] : index \in 1..Len(values)}
Minimum(values) == CHOOSE value \in ValueSet(values) : \A other \in ValueSet(values) : Normalized(value) <= Normalized(other)
Maximum(values) == CHOOSE value \in ValueSet(values) : \A other \in ValueSet(values) : Normalized(value) >= Normalized(other)

NetChange(first, last) ==
  LET firstValue == Normalized(first)
      lastValue == Normalized(last)
      magnitude == IF firstValue <= lastValue THEN lastValue - firstValue ELSE firstValue - lastValue
  IN [direction |-> IF firstValue < lastValue THEN "Increase"
                    ELSE IF firstValue = lastValue THEN "Unchanged" ELSE "Decrease",
      whole |-> magnitude \div 1000000,
      fractional |-> magnitude % 1000000,
      scale |-> 6]

Summary(observations) ==
  LET values == KnownValues(observations, 1)
      count == Len(values)
  IN IF count = 0
     THEN NoResult
     ELSE [minimum |-> Minimum(values),
           maximum |-> Maximum(values),
           netChange |-> IF count < 2 THEN NoValue ELSE NetChange(values[1], values[count])]

VARIABLES phase, window, selected, result, previousResult
vars == <<phase, window, selected, result, previousResult>>

Init ==
  /\ phase = 0
  /\ window = AcceptedWindow
  /\ selected = <<>>
  /\ result = NoResult
  /\ previousResult = NoResult

Accept ==
  /\ phase = 0
  /\ window' = AcceptedWindow
  /\ selected' = QuotaUsageWindow(AcceptedWindow).observations
  /\ result' = Summary(selected')
  /\ previousResult' = NoResult
  /\ phase' = 1

RepeatAccepted ==
  /\ phase = 1
  /\ window' = AcceptedWindow
  /\ selected' = QuotaUsageWindow(AcceptedWindow).observations
  /\ result' = Summary(selected')
  /\ previousResult' = result
  /\ phase' = 2

MissingAfterSuccess ==
  /\ phase = 2
  /\ window' = MissingWindow
  /\ selected' = QuotaUsageWindow(MissingWindow).observations
  /\ result' = Summary(selected')
  /\ previousResult' = result
  /\ phase' = 3

SingleSample ==
  /\ phase = 3
  /\ window' = SingleSampleWindow
  /\ selected' = QuotaUsageWindow(SingleSampleWindow).observations
  /\ result' = Summary(selected')
  /\ previousResult' = result
  /\ phase' = 4

Finish ==
  /\ phase = 4
  /\ phase' = 5
  /\ UNCHANGED <<window, selected, result, previousResult>>

Terminal ==
  /\ phase = 5
  /\ UNCHANGED vars

Next == Accept \/ RepeatAccepted \/ MissingAfterSuccess \/ SingleSample \/ Finish \/ Terminal
Spec == Init /\ [][Next]_vars

QuantityType(quantity) ==
  /\ DOMAIN quantity = {"coefficient", "scale"}
  /\ quantity.coefficient \in 0..MaxCoefficient
  /\ quantity.scale \in 0..6

UsageType(usage) ==
  /\ usage.variant \in {"None", "Some"}
  /\ IF usage.variant = "Some"
     THEN DOMAIN usage = {"variant", "quantity"} /\ QuantityType(usage.quantity)
     ELSE DOMAIN usage = {"variant"}

PointType(point) ==
  /\ DOMAIN point = {"timestamp", "usage"}
  /\ point.timestamp \in 0..MaxTimestamp
  /\ UsageType(point.usage)

PointSequence(points) ==
  /\ DOMAIN points = 1..Len(points)
  /\ Len(points) <= MaxSourcePoints
  /\ \A index \in 1..Len(points) : PointType(points[index])

WindowType(value) ==
  /\ DOMAIN value = {"start", "end"}
  /\ value.start \in 0..MaxTimestamp
  /\ value.end \in 0..MaxTimestamp
  /\ value.start <= value.end

NetChangeType(change) ==
  /\ DOMAIN change = {"direction", "whole", "fractional", "scale"}
  /\ change.direction \in {"Decrease", "Unchanged", "Increase"}
  /\ change.whole \in 0..MaxWhole
  /\ change.fractional \in 0..999999
  /\ change.scale = 6

SummaryType(value) ==
  /\ DOMAIN value = {"minimum", "maximum", "netChange"}
  /\ QuantityType(value.minimum)
  /\ QuantityType(value.maximum)
  /\ Normalized(value.minimum) <= Normalized(value.maximum)
  /\ (value.netChange = NoValue \/ NetChangeType(value.netChange))

TypeOK ==
  /\ phase \in 0..MaxPhase
  /\ WindowType(window)
  /\ PointSequence(Source)
  /\ PointSequence(selected)
  /\ (result = NoResult \/ SummaryType(result))
  /\ (previousResult = NoResult \/ SummaryType(previousResult))

RuntimeRefinement ==
  phase = 0 \/
    /\ selected = QuotaUsageWindow(window).observations
    /\ QuotaUsageWindow(window).unit = QuotaUnit
    /\ QuotaUsageWindow(window).window = window

ProjectionContract ==
  phase = 0 \/ selected = QuotaUsageWindow(window).observations

ResultContract == result = Summary(selected)

KnownSampleContract ==
  (result = NoResult) <=> (Len(KnownValues(selected, 1)) = 0)

ExtremaContract ==
  IF result = NoResult
  THEN Len(KnownValues(selected, 1)) = 0
  ELSE LET values == KnownValues(selected, 1)
       IN /\ result.minimum = Minimum(values)
          /\ result.maximum = Maximum(values)
          /\ result.minimum \in ValueSet(values)
          /\ result.maximum \in ValueSet(values)

EndpointAndChangeContract ==
  IF result = NoResult
  THEN Len(KnownValues(selected, 1)) = 0
  ELSE LET values == KnownValues(selected, 1)
       IN IF Len(values) = 1
          THEN result.netChange = NoValue
          ELSE result.netChange = NetChange(values[1], values[Len(values)])

ChangeRequiresTwoObservations ==
  result = NoResult \/ result.netChange = NoValue \/ Len(KnownValues(selected, 1)) >= 2

MissingInputsHaveNoResult ==
  /\ Summary(<<>>) = NoResult
  /\ Summary(<<PointUnknown>>) = NoResult

AcceptedObservable ==
  phase \in {1, 2} =>
    /\ selected = <<PointFirst, PointUnknown, PointMiddle, PointLast>>
    /\ result = AcceptedSummary

RepeatStable ==
  phase = 2 =>
    /\ result = previousResult
    /\ result = AcceptedSummary

NoStaleResult ==
  phase = 3 =>
    /\ window = MissingWindow
    /\ selected = <<PointUnknown>>
    /\ previousResult = AcceptedSummary
    /\ result = NoResult
    /\ result # previousResult

SingleSampleContract ==
  phase \in {4, 5} =>
    /\ selected = <<PointMiddle>>
    /\ result = SingleSampleSummary
    /\ result.minimum = QuotaQuantity(9, 0)
    /\ result.maximum = QuotaQuantity(9, 0)
    /\ result.netChange = NoValue

Safety ==
  /\ TypeOK
  /\ RuntimeRefinement
  /\ ProjectionContract
  /\ ResultContract
  /\ KnownSampleContract
  /\ ExtremaContract
  /\ EndpointAndChangeContract
  /\ ChangeRequiresTwoObservations
  /\ MissingInputsHaveNoResult
  /\ AcceptedObservable
  /\ RepeatStable
  /\ NoStaleResult
  /\ SingleSampleContract

HappyWitness ==
  /\ phase = 2
  /\ selected = <<PointFirst, PointUnknown, PointMiddle, PointLast>>
  /\ result = AcceptedSummary
  /\ previousResult = AcceptedSummary

FailureWitness ==
  /\ phase = 3
  /\ window = MissingWindow
  /\ selected = <<PointUnknown>>
  /\ result = NoResult
  /\ previousResult = AcceptedSummary

EdgeWitness ==
  /\ phase = 4
  /\ selected = <<PointMiddle>>
  /\ result = SingleSampleSummary
  /\ previousResult = NoResult

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

====
