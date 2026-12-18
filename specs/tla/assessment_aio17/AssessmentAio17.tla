---- MODULE AssessmentAio17 ----
EXTENDS Naturals, FiniteSets

MaxCoefficient == 999
MaxScale == 6
MaxPhase == 10
NoRequest == [kind |-> "NoRequest"]
NotAssessed == [status |-> "NotAssessed"]
NoUtilization == [kind |-> "NoUtilization"]

PowersOfTen == [scale \in 0..MaxScale |-> 10^scale]

TargetIdentity == [code |-> "L-17", account |-> "123456789012", region |-> "us-west-2"]
OtherIdentity == [code |-> "L-18", account |-> "123456789012", region |-> "us-west-2"]
IdentityValues == {TargetIdentity, OtherIdentity}

QuotaQuantity(coefficient, scale) == [coefficient |-> coefficient, scale |-> scale]
KnownLimit(coefficient, scale) == [kind |-> "known", quantity |-> QuotaQuantity(coefficient, scale)]
MissingLimit == [kind |-> "missing"]
KnownUsage(identity, unit, coefficient, scale) ==
  [kind |-> "known", identity |-> identity, unit |-> unit,
   quantity |-> QuotaQuantity(coefficient, scale)]
MissingUsage == [kind |-> "missing"]

AcceptedInput ==
  [identity |-> TargetIdentity,
   unit |-> "requests/second",
   limit |-> KnownLimit(800, 1),
   usage |-> KnownUsage(TargetIdentity, "requests/second", 25, 0),
   coverage |-> "Fresh"]

RepeatedInput == AcceptedInput
PartialInput ==
  [identity |-> TargetIdentity,
   unit |-> "requests/second",
   limit |-> KnownLimit(800, 1),
   usage |-> KnownUsage(TargetIdentity, "requests/second", 25, 0),
   coverage |-> "Partial"]
MissingUsageInput ==
  [identity |-> TargetIdentity,
   unit |-> "requests/second",
   limit |-> KnownLimit(800, 1),
   usage |-> MissingUsage,
   coverage |-> "Partial"]
MissingLimitInput ==
  [identity |-> TargetIdentity,
   unit |-> "requests/second",
   limit |-> MissingLimit,
   usage |-> KnownUsage(TargetIdentity, "requests/second", 25, 0),
   coverage |-> "NoCoverage"]
IdentityMismatchInput ==
  [identity |-> TargetIdentity,
   unit |-> "requests/second",
   limit |-> KnownLimit(800, 1),
   usage |-> KnownUsage(OtherIdentity, "requests/second", 25, 0),
   coverage |-> "Fresh"]
UnitMismatchInput ==
  [identity |-> TargetIdentity,
   unit |-> "requests/second",
   limit |-> KnownLimit(800, 1),
   usage |-> KnownUsage(TargetIdentity, "tokens", 25, 0),
   coverage |-> "Fresh"]
StaleInput ==
  [identity |-> TargetIdentity,
   unit |-> "requests/second",
   limit |-> KnownLimit(800, 1),
   usage |-> KnownUsage(TargetIdentity, "requests/second", 25, 0),
   coverage |-> "Stale"]
ZeroLimitInput ==
  [identity |-> TargetIdentity,
   unit |-> "requests/second",
   limit |-> KnownLimit(0, 0),
   usage |-> KnownUsage(TargetIdentity, "requests/second", 25, 0),
   coverage |-> "Fresh"]

PartialZeroInput == [ZeroLimitInput EXCEPT !.coverage = "Partial"]

InputCases ==
  {AcceptedInput, RepeatedInput, PartialInput, MissingUsageInput,
   MissingLimitInput, IdentityMismatchInput, UnitMismatchInput,
   StaleInput, ZeroLimitInput, PartialZeroInput}

QuantityType(quantity) ==
  /\ DOMAIN quantity = {"coefficient", "scale"}
  /\ quantity.coefficient \in 0..MaxCoefficient
  /\ quantity.scale \in 0..MaxScale

IdentityType(identity) ==
  identity \in IdentityValues

LimitType(limit) ==
  \/ limit = MissingLimit
  \/ /\ DOMAIN limit = {"kind", "quantity"}
     /\ limit.kind = "known"
     /\ QuantityType(limit.quantity)

UsageType(usage) ==
  \/ usage = MissingUsage
  \/ /\ DOMAIN usage = {"kind", "identity", "unit", "quantity"}
     /\ usage.kind = "known"
     /\ IdentityType(usage.identity)
     /\ usage.unit \in {"requests/second", "tokens"}
     /\ QuantityType(usage.quantity)

InputType(input) ==
  /\ DOMAIN input = {"identity", "unit", "limit", "usage", "coverage"}
  /\ input.identity = TargetIdentity
  /\ input.unit \in {"requests/second", "tokens"}
  /\ LimitType(input.limit)
  /\ UsageType(input.usage)
  /\ input.coverage \in {"Fresh", "Stale", "Partial", "NoCoverage", "Unreadable"}

Compatible(input) ==
  IF input.usage = MissingUsage
  THEN FALSE
  ELSE IF input.usage.kind = "known"
       THEN /\ input.usage.identity = input.identity
            /\ input.usage.unit = input.unit
            /\ input.coverage = "Fresh"
       ELSE FALSE

ExactRatio(input) ==
  [numerator |-> input.usage.quantity.coefficient * PowersOfTen[input.limit.quantity.scale],
   denominator |-> input.limit.quantity.coefficient * PowersOfTen[input.usage.quantity.scale]]

Outcome(input) ==
  IF input.limit.kind = "missing" \/ ~Compatible(input) THEN "unknown"
  ELSE IF input.limit.quantity.coefficient = 0 THEN "undefined"
  ELSE "known"

Assessment(input) ==
  [identity |-> input.identity,
   unit |-> input.unit,
   coverage |-> input.coverage,
   status |-> Outcome(input),
   utilization |-> IF Outcome(input) = "known" THEN ExactRatio(input) ELSE NoUtilization]

AcceptedResult == Assessment(AcceptedInput)
RepeatedResult == Assessment(RepeatedInput)
PartialResult == Assessment(PartialInput)
MissingUsageResult == Assessment(MissingUsageInput)
MissingLimitResult == Assessment(MissingLimitInput)
IdentityMismatchResult == Assessment(IdentityMismatchInput)
UnitMismatchResult == Assessment(UnitMismatchInput)
StaleResult == Assessment(StaleInput)
ZeroLimitResult == Assessment(ZeroLimitInput)

VARIABLES phase, request, result, previousResult
vars == <<phase, request, result, previousResult>>

Init ==
  /\ phase = 0
  /\ request = NoRequest
  /\ result = NotAssessed
  /\ previousResult = NotAssessed

Apply(input, nextPhase) ==
  /\ request' = input
  /\ result' = Assessment(input)
  /\ previousResult' = result
  /\ phase' = nextPhase

Accept ==
  /\ phase = 0
  /\ Apply(AcceptedInput, 1)

RepeatAccepted ==
  /\ phase = 1
  /\ Apply(RepeatedInput, 2)

PartialCoverage ==
  /\ phase = 8
  /\ Apply(PartialInput, 9)

MissingUsageAfterSuccess ==
  /\ phase = 2
  /\ Apply(MissingUsageInput, 3)

MissingLimitAfterSuccess ==
  /\ phase = 3
  /\ Apply(MissingLimitInput, 4)

IdentityMismatch ==
  /\ phase = 4
  /\ Apply(IdentityMismatchInput, 5)

UnitMismatch ==
  /\ phase = 5
  /\ Apply(UnitMismatchInput, 6)

StaleEvidence ==
  /\ phase = 6
  /\ Apply(StaleInput, 7)

ZeroLimit ==
  /\ phase = 7
  /\ Apply(ZeroLimitInput, 8)

PartialZeroLimit ==
  /\ phase = 9
  /\ Apply(PartialZeroInput, 10)

Terminal ==
  /\ phase = 10
  /\ UNCHANGED vars

Next ==
  \/ Accept
  \/ RepeatAccepted
  \/ PartialCoverage
  \/ MissingUsageAfterSuccess
  \/ MissingLimitAfterSuccess
  \/ IdentityMismatch
  \/ UnitMismatch
  \/ StaleEvidence
  \/ ZeroLimit
  \/ PartialZeroLimit
  \/ Terminal

Spec == Init /\ [][Next]_vars

FractionType(value) ==
  /\ DOMAIN value = {"numerator", "denominator"}
  /\ value.numerator \in 0..999000000
  /\ value.denominator \in 1..999000000

ResultType(value) ==
  /\ DOMAIN value = {"identity", "unit", "coverage", "status", "utilization"}
  /\ IdentityType(value.identity)
  /\ value.unit \in {"requests/second", "tokens"}
  /\ value.coverage \in {"Fresh", "Stale", "Partial", "NoCoverage", "Unreadable"}
  /\ value.status \in {"known", "unknown", "undefined"}
  /\ IF value.status = "known"
     THEN FractionType(value.utilization)
     ELSE value.utilization = NoUtilization

TypeOK ==
  /\ phase \in 0..MaxPhase
  /\ (request = NoRequest \/ InputType(request))
  /\ (result = NotAssessed \/ ResultType(result))
  /\ (previousResult = NotAssessed \/ ResultType(previousResult))
  /\ \A input \in InputCases : InputType(input)

CalculationMatchesRequest ==
  phase = 0 \/ result = Assessment(request)

KnownRequiresCompatibleEvidence ==
  result # NotAssessed /\ result.status = "known" =>
    /\ request.limit.kind = "known"
    /\ request.limit.quantity.coefficient > 0
    /\ Compatible(request)
    /\ result.utilization = ExactRatio(request)

CoverageCarried ==
  result = NotAssessed \/ result.coverage = request.coverage

UnknownHasNoUtilization ==
  result = NotAssessed \/ result.status # "unknown" \/ result.utilization = NoUtilization

MissingEvidenceIsUnknown ==
  phase \in {3, 4} =>
    /\ result.status = "unknown"
    /\ result.utilization = NoUtilization

IncompatibleOrStaleIsUnknown ==
  phase \in {4, 5, 6, 7} =>
    /\ result.status = "unknown"
    /\ result.utilization = NoUtilization

MissingUsageClearsPriorSuccess ==
  phase = 3 =>
    /\ request = MissingUsageInput
    /\ result = MissingUsageResult
    /\ previousResult = RepeatedResult
    /\ previousResult.status = "known"
    /\ result.status = "unknown"
    /\ result.utilization = NoUtilization
    /\ result # previousResult

MissingLimitStaysUnknown ==
  phase = 4 =>
    /\ request = MissingLimitInput
    /\ result = MissingLimitResult
    /\ previousResult = MissingUsageResult
    /\ result.status = "unknown"
    /\ result.utilization = NoUtilization

ZeroLimitIsUndefined ==
  phase = 8 =>
    /\ request = ZeroLimitInput
    /\ request.limit.kind = "known"
    /\ request.limit.quantity.coefficient = 0
    /\ result = ZeroLimitResult
    /\ result.status = "undefined"
    /\ result.utilization = NoUtilization
    /\ previousResult = StaleResult

ZeroLimitCoveragePair ==
  phase = 10 =>
    /\ [request EXCEPT !.coverage = "Fresh"] = ZeroLimitInput
    /\ ZeroLimitResult.status = "undefined"
    /\ ZeroLimitResult.utilization = NoUtilization
    /\ result.coverage = "Partial"
    /\ result.status = "unknown"
    /\ result.utilization = NoUtilization

StageRefinement ==
  \/ /\ phase = 0
     /\ request = NoRequest
     /\ result = NotAssessed
     /\ previousResult = NotAssessed
  \/ /\ phase = 1
     /\ request = AcceptedInput
     /\ result = AcceptedResult
     /\ previousResult = NotAssessed
  \/ /\ phase = 2
     /\ request = RepeatedInput
     /\ result = RepeatedResult
     /\ previousResult = AcceptedResult
  \/ /\ phase = 3
     /\ request = MissingUsageInput
     /\ result = MissingUsageResult
     /\ previousResult = RepeatedResult
  \/ /\ phase = 4
     /\ request = MissingLimitInput
     /\ result = MissingLimitResult
     /\ previousResult = MissingUsageResult
  \/ /\ phase = 5
     /\ request = IdentityMismatchInput
     /\ result = IdentityMismatchResult
     /\ previousResult = MissingLimitResult
  \/ /\ phase = 6
     /\ request = UnitMismatchInput
     /\ result = UnitMismatchResult
     /\ previousResult = IdentityMismatchResult
  \/ /\ phase = 7
     /\ request = StaleInput
     /\ result = StaleResult
     /\ previousResult = UnitMismatchResult
  \/ /\ phase = 8
     /\ request = ZeroLimitInput
     /\ result = ZeroLimitResult
     /\ previousResult = StaleResult
  \/ /\ phase = 9
     /\ request = PartialInput
     /\ result = PartialResult
     /\ previousResult = ZeroLimitResult
  \/ /\ phase = 10
     /\ request = PartialZeroInput
     /\ result = Assessment(PartialZeroInput)
     /\ previousResult = PartialResult

ExactAcceptedRatio ==
  phase \in {1, 2} =>
    /\ result.status = "known"
    /\ result.utilization.numerator = 250
    /\ result.utilization.denominator = 800

PartialCoverageIsPreserved ==
  phase \in {9, 10} =>
    /\ result.status = "unknown"
    /\ result.coverage = "Partial"
    /\ result.coverage = request.coverage
    /\ result.utilization = NoUtilization

FailureWitness ==
  /\ phase = 3
  /\ previousResult = RepeatedResult
  /\ result = MissingUsageResult
  /\ result.status = "unknown"
  /\ result.utilization = NoUtilization

HappyWitness ==
  /\ phase = 2
  /\ result = RepeatedResult
  /\ result.status = "known"
  /\ result.utilization.numerator = 250
  /\ result.utilization.denominator = 800
  /\ previousResult = AcceptedResult
  /\ result = previousResult

EdgeWitness ==
  /\ phase = 8
  /\ result = ZeroLimitResult
  /\ result.status = "undefined"
  /\ result.utilization = NoUtilization

ResourceBounded ==
  /\ phase \in 0..MaxPhase
  /\ Cardinality(InputCases) = 9
  /\ MaxCoefficient = 999
  /\ MaxScale = 6

Safety ==
  /\ TypeOK
  /\ CalculationMatchesRequest
  /\ KnownRequiresCompatibleEvidence
  /\ CoverageCarried
  /\ UnknownHasNoUtilization
  /\ MissingEvidenceIsUnknown
  /\ IncompatibleOrStaleIsUnknown
  /\ MissingUsageClearsPriorSuccess
  /\ MissingLimitStaysUnknown
  /\ ZeroLimitIsUndefined
  /\ ZeroLimitCoveragePair
  /\ StageRefinement
  /\ ExactAcceptedRatio
  /\ PartialCoverageIsPreserved
  /\ ResourceBounded

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

====
