---- MODULE AssessmentAib08 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario

MaxPeriods == 12
MaxGroups == 16
MaxDims == 5
GroupKey == <<"EC2", "us-east-1">>
AmountTexts == {"1.2345678901", "-0.0000000001", "bad", "0"}
AmountRepresentatives == {"positive", "negative", "zero"}
Phases == {"ready", "accepted", "rejected", "recovered"}

Point(period, group, amount, source) ==
  [period |-> period, dimensions |-> group, amount |-> amount, source |-> source]

PointPeriod(index) == ((index - 1) \div MaxGroups) + 1
PointType == [period : 1..MaxPeriods, dimensions : {GroupKey},
    amount : AmountRepresentatives, source : {"source-a"}]
BoundedPoints(sequence) ==
  \E count \in 0..(MaxPeriods * MaxGroups):
    DOMAIN sequence = 1..count
      /\ \A index \in 1..count: sequence[index] \in PointType

VARIABLES inputPeriods, inputGroups, dimensions, amountText, sourceId,
          pagePending, phase, points, status, error, seen, recovered,
          rejectedSeen, acceptedSeen
vars == <<inputPeriods, inputGroups, dimensions, amountText, sourceId,
          pagePending, phase, points, status, error, seen, recovered,
          rejectedSeen, acceptedSeen>>

Init ==
  /\ Scenario \in {"happy", "failure", "edge", "recovery", "partial"}
  /\ inputPeriods = IF Scenario = "edge" THEN 0 ELSE MaxPeriods
  /\ inputGroups = IF Scenario = "edge" THEN 0 ELSE MaxGroups
  /\ dimensions = 2
  /\ amountText = "1.2345678901"
  /\ sourceId = "source-a"
  /\ pagePending = (Scenario = "partial")
  /\ phase = "ready"
  /\ points = <<>>
  /\ status = "unobserved"
  /\ error = "none"
  /\ seen = FALSE
  /\ recovered = FALSE
  /\ rejectedSeen = FALSE
  /\ acceptedSeen = FALSE

Accept ==
  /\ phase = "ready"
  /\ inputPeriods \in 0..MaxPeriods
  /\ inputGroups \in 0..MaxGroups
  /\ dimensions \in 1..MaxDims
  /\ amountText \in {"1.2345678901", "-0.0000000001", "0"}
  /\ phase' = "accepted"
  /\ points' = IF inputPeriods = 0 \/ inputGroups = 0 THEN <<>>
      ELSE [index \in 1..(inputPeriods * inputGroups) |->
        Point(PointPeriod(index), GroupKey,
          IF amountText = "0" THEN "zero"
          ELSE IF amountText = "-0.0000000001" THEN "negative"
          ELSE "positive",
          sourceId)]
  /\ status' = IF pagePending THEN "partial"
      ELSE IF inputPeriods = 0 \/ inputGroups = 0 THEN "observed-empty"
      ELSE "complete"
  /\ error' = "none"
  /\ seen' = TRUE
  /\ acceptedSeen' = TRUE
  /\ UNCHANGED <<inputPeriods, inputGroups, dimensions, amountText,
      sourceId, pagePending, recovered, rejectedSeen>>

Reject ==
  /\ Scenario \in {"failure", "recovery"}
  /\ phase = "accepted"
  /\ amountText = "1.2345678901"
  /\ phase' = "rejected"
  /\ points' = <<>>
  /\ status' = "unobserved"
  /\ error' = "invalid-input"
  /\ seen' = FALSE
  /\ amountText' = "bad"
  /\ rejectedSeen' = TRUE
  /\ UNCHANGED <<inputPeriods, inputGroups, dimensions, sourceId,
      pagePending, recovered, acceptedSeen>>

Recover ==
  /\ Scenario = "recovery"
  /\ phase = "rejected"
  /\ phase' = "recovered"
  /\ inputPeriods' = MaxPeriods
  /\ inputGroups' = MaxGroups
  /\ dimensions' = 2
  /\ amountText' = "1.2345678901"
  /\ points' = [index \in 1..(MaxPeriods * MaxGroups) |->
      Point(PointPeriod(index), GroupKey, "positive", sourceId)]
  /\ status' = "complete"
  /\ error' = "none"
  /\ seen' = TRUE
  /\ recovered' = TRUE
  /\ pagePending' = FALSE
  /\ UNCHANGED <<sourceId, rejectedSeen, acceptedSeen>>

Next == Accept \/ Reject \/ Recover \/ (phase \in {"accepted", "recovered"} /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ inputPeriods \in 0..MaxPeriods
  /\ inputGroups \in 0..MaxGroups
  /\ dimensions \in 1..MaxDims
  /\ amountText \in AmountTexts
  /\ sourceId \in {"source-a"}
  /\ pagePending \in BOOLEAN
  /\ phase \in Phases
  /\ BoundedPoints(points)
  /\ status \in {"unobserved", "partial", "complete", "observed-empty"}
  /\ error \in {"none", "invalid-input"}
  /\ seen \in BOOLEAN
  /\ recovered \in BOOLEAN
  /\ rejectedSeen \in BOOLEAN
  /\ acceptedSeen \in BOOLEAN

KeyAndAmountPreserved ==
  phase \in {"accepted", "recovered"} =>
    \A index \in 1..Len(points):
      points[index].period = PointPeriod(index)
        /\ points[index].dimensions = GroupKey
        /\ points[index].source = sourceId
        /\ points[index].amount =
          IF amountText = "0" THEN "zero"
          ELSE IF amountText = "-0.0000000001" THEN "negative"
          ELSE "positive"

NoSuccessAfterReject ==
  phase = "rejected" => status = "unobserved" /\ points = <<>> /\ ~seen
RecoveryReplacesRejectedResult ==
  recovered => acceptedSeen /\ rejectedSeen /\ phase = "recovered"
    /\ error = "none" /\ status = "complete"
    /\ Len(points) = inputPeriods * inputGroups /\ seen
InvalidResultIsNotSuccess ==
  phase = "rejected" => error = "invalid-input" /\ points = <<>>
EmptyIsNotZero ==
  inputPeriods = 0 /\ phase = "accepted" => points = <<>> /\ seen
PartialIsVisible ==
  pagePending /\ phase = "accepted" => status = "partial"

HappyWitness ==
  Scenario = "happy" /\ phase = "accepted"
    /\ amountText = "1.2345678901"
    /\ inputPeriods = MaxPeriods /\ inputGroups = MaxGroups /\ dimensions = 2
    /\ Len(points) = inputPeriods * inputGroups
    /\ points[1].period = 1 /\ points[1].amount = "positive"
    /\ points[1].dimensions = GroupKey
    /\ \A index \in 1..Len(points):
      points[index].period = PointPeriod(index)
        /\ points[index].amount = "positive"
FailureWitness ==
  Scenario = "failure" /\ acceptedSeen /\ rejectedSeen
    /\ phase = "rejected" /\ amountText = "bad"
    /\ error = "invalid-input" /\ points = <<>>
    /\ ~seen /\ status = "unobserved"
EdgeWitness ==
  Scenario = "edge" /\ phase = "accepted"
    /\ inputPeriods = 0 /\ inputGroups = 0 /\ dimensions = 2
    /\ Len(points) = 0 /\ status = "observed-empty" /\ seen
RecoveryWitness ==
  Scenario = "recovery" /\ acceptedSeen /\ rejectedSeen /\ recovered
    /\ phase = "recovered" /\ inputPeriods = MaxPeriods
    /\ inputGroups = MaxGroups /\ dimensions = 2
    /\ amountText = "1.2345678901" /\ error = "none"
    /\ Len(points) = inputPeriods * inputGroups
    /\ points[1].period = 1 /\ points[1].amount = "positive"
    /\ status = "complete"
    /\ \A index \in 1..Len(points):
      points[index].period = PointPeriod(index)
        /\ points[index].amount = "positive"

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedInvalid == ~(phase = "rejected" /\ amountText = "bad")
====
