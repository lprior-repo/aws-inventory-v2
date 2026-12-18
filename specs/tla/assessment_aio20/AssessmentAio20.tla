---- MODULE AssessmentAio20 ----
EXTENDS Integers, Sequences

MaxQuantity == 30
MaxTimestamp == 20
MaxSourcePoints == 3
MaxPhase == 13

Quota == [code |-> "L-1",
          account |-> "123456789012",
          region |-> "us-west-2",
          unit |-> "requests/second",
          service |-> "ec2",
          period |-> "2026-01"]

QuotaIdentity == [code |-> Quota.code,
                  account |-> Quota.account,
                  region |-> Quota.region,
                  unit |-> Quota.unit,
                  service |-> Quota.service,
                  period |-> Quota.period]

NoResult == [status |-> "no_result"]

KnownLimit == [variant |-> "Known", quantity |-> 25]
UnknownLimit == [variant |-> "Unknown"]

UsageKnown(quantity) == [variant |-> "Known", quantity |-> quantity]
UsageUnknown == [variant |-> "Unknown"]
UsagePoint(timestamp, usage) == [timestamp |-> timestamp, usage |-> usage]

AcceptedFirst == UsagePoint(10, UsageKnown(10))
AcceptedLast == UsagePoint(12, UsageKnown(20))
AcceptedSource == <<AcceptedFirst, UsagePoint(11, UsageKnown(15)), AcceptedLast>>
IncompleteSource == <<AcceptedFirst, UsagePoint(11, UsageUnknown), AcceptedLast>>
FlatSource == <<UsagePoint(10, UsageKnown(10)), UsagePoint(12, UsageKnown(10))>>
DecreasingSource == <<UsagePoint(10, UsageKnown(20)), UsagePoint(12, UsageKnown(10))>>
SingleSampleSource == <<AcceptedFirst>>
EmptySource == <<>>

AcceptedWindow == [start |-> 10, end |-> 12]
NoLimit == UnknownLimit

SourceFor(inputCase) ==
  IF inputCase = "accepted" THEN AcceptedSource
  ELSE IF inputCase = "flat" THEN FlatSource
  ELSE IF inputCase = "decreasing" THEN DecreasingSource
  ELSE IF inputCase = "unknown_limit" THEN AcceptedSource
  ELSE IF inputCase = "unknown_usage" THEN IncompleteSource
  ELSE IF inputCase = "insufficient_samples" THEN SingleSampleSource
  ELSE IF inputCase \in {"service_mismatch", "period_mismatch", "unit_mismatch",
                          "code_mismatch", "account_mismatch", "region_mismatch"}
       THEN AcceptedSource
       ELSE EmptySource

LimitFor(inputCase) ==
  IF inputCase \in {"accepted", "flat", "decreasing", "insufficient_samples", "unknown_usage",
                    "service_mismatch", "period_mismatch", "unit_mismatch",
                    "code_mismatch", "account_mismatch", "region_mismatch"}
  THEN KnownLimit
  ELSE NoLimit

IdentityFor(inputCase) ==
  IF inputCase = "service_mismatch"
  THEN [QuotaIdentity EXCEPT !.service = "lambda"]
  ELSE IF inputCase = "period_mismatch"
       THEN [QuotaIdentity EXCEPT !.period = "2026-02"]
       ELSE IF inputCase = "unit_mismatch"
            THEN [QuotaIdentity EXCEPT !.unit = "requests"]
            ELSE IF inputCase = "code_mismatch"
                 THEN [QuotaIdentity EXCEPT !.code = "L-2"]
                 ELSE IF inputCase = "account_mismatch"
                      THEN [QuotaIdentity EXCEPT !.account = "210987654321"]
                      ELSE IF inputCase = "region_mismatch"
                           THEN [QuotaIdentity EXCEPT !.region = "us-east-1"]
                           ELSE QuotaIdentity

RECURSIVE Select(_, _, _, _)
Select(points, window, index, count) ==
  IF index > count
  THEN <<>>
  ELSE IF window.start <= points[index].timestamp
            /\ points[index].timestamp <= window.end
       THEN <<points[index]>> \o Select(points, window, index + 1, count)
       ELSE Select(points, window, index + 1, count)

RECURSIVE KnownPoints(_, _)
KnownPoints(points, index) ==
  IF index > Len(points)
  THEN <<>>
  ELSE IF points[index].usage.variant = "Known"
       THEN <<points[index]>> \o KnownPoints(points, index + 1)
       ELSE KnownPoints(points, index + 1)

UnknownResult(reason) ==
  [status |-> "unknown",
   reason |-> reason,
   quotaCode |-> Quota.code,
   account |-> Quota.account,
   region |-> Quota.region,
   unit |-> Quota.unit]

ForecastResult(timestamp) ==
  [status |-> "forecast",
   label |-> "forecast",
   timestamp |-> timestamp,
   quotaCode |-> Quota.code,
   account |-> Quota.account,
   region |-> Quota.region,
   unit |-> Quota.unit]

CeilingDiv(numerator, denominator) ==
  (numerator + denominator - 1) \div denominator

RECURSIVE Calculate(_, _)
Calculate(limit, points) ==
  LET known == KnownPoints(points, 1)
  IN IF limit.variant = "Unknown"
     THEN UnknownResult("unknown_limit")
     ELSE IF Len(known) # Len(points) THEN UnknownResult("unknown_usage")
     ELSE IF Len(known) < 2
          THEN UnknownResult("insufficient_samples")
          ELSE LET first == Head(known)
                   last == known[Len(known)]
                   elapsed == last.timestamp - first.timestamp
                   increase == last.usage.quantity - first.usage.quantity
                   remaining == limit.quantity - last.usage.quantity
               IN IF elapsed <= 0
                  THEN UnknownResult("invalid_time_order")
                  ELSE IF increase <= 0
                       THEN UnknownResult("non_positive_slope")
                       ELSE IF remaining <= 0
                            THEN UnknownResult("no_remaining_capacity")
                            ELSE LET timestamp == last.timestamp +
                                      CeilingDiv(remaining * elapsed, increase)
                                 IN IF timestamp > MaxTimestamp
                                    THEN UnknownResult("utc_out_of_range")
                                    ELSE ForecastResult(timestamp)

AcceptedSelected == Select(AcceptedSource, AcceptedWindow, 1, Len(AcceptedSource))
AcceptedOutcome == Calculate(KnownLimit, AcceptedSelected)
FlatOutcome == Calculate(KnownLimit, FlatSource)
DecreasingOutcome == Calculate(KnownLimit, DecreasingSource)
UnknownLimitOutcome == Calculate(UnknownLimit, AcceptedSelected)
InsufficientSamplesOutcome == Calculate(KnownLimit, SingleSampleSource)

IdentityMismatchReason(identity) ==
  IF identity.account # QuotaIdentity.account THEN "account_mismatch"
  ELSE IF identity.region # QuotaIdentity.region THEN "region_mismatch"
  ELSE IF identity.code # QuotaIdentity.code THEN "code_mismatch"
  ELSE IF identity.unit # QuotaIdentity.unit THEN "unit_mismatch"
  ELSE IF identity.service # QuotaIdentity.service THEN "service_mismatch"
  ELSE IF identity.period # QuotaIdentity.period THEN "period_mismatch"
  ELSE "matched"

PairingCalculate(identity, value, points) ==
  IF identity = QuotaIdentity
  THEN Calculate(value, points)
  ELSE UnknownResult(IdentityMismatchReason(identity))

IdentityMismatchOracle(reason) ==
  [status |-> "unknown",
   reason |-> reason,
   quotaCode |-> Quota.code,
   account |-> Quota.account,
   region |-> Quota.region,
   unit |-> Quota.unit]

MismatchOutcome(inputCase) ==
  PairingCalculate(IdentityFor(inputCase), KnownLimit, AcceptedSelected)

ServiceMismatchOutcome == MismatchOutcome("service_mismatch")
PeriodMismatchOutcome == MismatchOutcome("period_mismatch")
UnitMismatchOutcome == MismatchOutcome("unit_mismatch")
CodeMismatchOutcome == MismatchOutcome("code_mismatch")
AccountMismatchOutcome == MismatchOutcome("account_mismatch")
RegionMismatchOutcome == MismatchOutcome("region_mismatch")

VARIABLES phase, inputCase, window, source, limit, selected, identity,
          result, previousResult, lastSuccess
vars == <<phase, inputCase, window, source, limit, selected, identity,
          result, previousResult, lastSuccess>>

Init ==
  /\ phase = 0
  /\ inputCase = "none"
  /\ window = AcceptedWindow
  /\ source = EmptySource
  /\ limit = NoLimit
  /\ selected = <<>>
  /\ identity = QuotaIdentity
  /\ result = NoResult
  /\ previousResult = NoResult
  /\ lastSuccess = NoResult

Accept ==
  /\ phase = 0
  /\ inputCase' = "accepted"
  /\ window' = AcceptedWindow
  /\ source' = AcceptedSource
  /\ limit' = KnownLimit
  /\ selected' = AcceptedSelected
  /\ identity' = QuotaIdentity
  /\ result' = AcceptedOutcome
  /\ previousResult' = NoResult
  /\ lastSuccess' = AcceptedOutcome
  /\ phase' = 1

RepeatAccepted ==
  /\ phase = 1
  /\ inputCase' = "accepted"
  /\ window' = AcceptedWindow
  /\ source' = AcceptedSource
  /\ limit' = KnownLimit
  /\ selected' = AcceptedSelected
  /\ identity' = QuotaIdentity
  /\ result' = AcceptedOutcome
  /\ previousResult' = result
  /\ lastSuccess' = lastSuccess
  /\ phase' = 2

FlatAfterSuccess ==
  /\ phase = 2
  /\ inputCase' = "flat"
  /\ window' = AcceptedWindow
  /\ source' = FlatSource
  /\ limit' = KnownLimit
  /\ selected' = FlatSource
  /\ identity' = QuotaIdentity
  /\ result' = FlatOutcome
  /\ previousResult' = result
  /\ lastSuccess' = lastSuccess
  /\ phase' = 3

DecreasingAfterFailure ==
  /\ phase = 3
  /\ inputCase' = "decreasing"
  /\ window' = AcceptedWindow
  /\ source' = DecreasingSource
  /\ limit' = KnownLimit
  /\ selected' = DecreasingSource
  /\ identity' = QuotaIdentity
  /\ result' = DecreasingOutcome
  /\ previousResult' = result
  /\ lastSuccess' = lastSuccess
  /\ phase' = 4

UnknownLimitAfterFailure ==
  /\ phase = 4
  /\ inputCase' = "unknown_limit"
  /\ window' = AcceptedWindow
  /\ source' = AcceptedSource
  /\ limit' = UnknownLimit
  /\ selected' = AcceptedSelected
  /\ identity' = QuotaIdentity
  /\ result' = UnknownLimitOutcome
  /\ previousResult' = result
  /\ lastSuccess' = lastSuccess
  /\ phase' = 5

InsufficientSamplesAfterUnknown ==
  /\ phase = 5
  /\ inputCase' = "insufficient_samples"
  /\ window' = AcceptedWindow
  /\ source' = SingleSampleSource
  /\ limit' = KnownLimit
  /\ selected' = SingleSampleSource
  /\ identity' = QuotaIdentity
  /\ result' = InsufficientSamplesOutcome
  /\ previousResult' = result
  /\ lastSuccess' = lastSuccess
  /\ phase' = 6

MismatchStep(currentPhase, nextCase, nextPhase) ==
  /\ phase = currentPhase
  /\ inputCase' = nextCase
  /\ window' = AcceptedWindow
  /\ source' = AcceptedSource
  /\ limit' = KnownLimit
  /\ selected' = AcceptedSelected
  /\ identity' = IdentityFor(nextCase)
  /\ result' = MismatchOutcome(nextCase)
  /\ previousResult' = result
  /\ lastSuccess' = lastSuccess
  /\ phase' = nextPhase

ServiceMismatchAfterSuccess == MismatchStep(6, "service_mismatch", 7)
PeriodMismatchAfterServiceMismatch == MismatchStep(7, "period_mismatch", 8)
UnitMismatchAfterPeriodMismatch == MismatchStep(8, "unit_mismatch", 9)
CodeMismatchAfterUnitMismatch == MismatchStep(9, "code_mismatch", 10)
AccountMismatchAfterCodeMismatch == MismatchStep(10, "account_mismatch", 11)
RegionMismatchAfterAccountMismatch == MismatchStep(11, "region_mismatch", 12)

IncompleteWindowAfterSuccess ==
  /\ phase = 2
  /\ phase' = 13
  /\ inputCase' = "unknown_usage"
  /\ source' = IncompleteSource
  /\ selected' = Select(IncompleteSource, window, 1, Len(IncompleteSource))
  /\ result' = Calculate(limit, selected')
  /\ previousResult' = result
  /\ UNCHANGED <<window, limit, identity, lastSuccess>>

Terminal ==
  /\ phase \in {12, 13}
  /\ UNCHANGED vars

Next == Accept \/ RepeatAccepted \/ FlatAfterSuccess \/ DecreasingAfterFailure
        \/ UnknownLimitAfterFailure \/ InsufficientSamplesAfterUnknown
        \/ ServiceMismatchAfterSuccess \/ PeriodMismatchAfterServiceMismatch
        \/ UnitMismatchAfterPeriodMismatch \/ CodeMismatchAfterUnitMismatch
        \/ AccountMismatchAfterCodeMismatch \/ RegionMismatchAfterAccountMismatch
        \/ IncompleteWindowAfterSuccess \/ Terminal
Spec == Init /\ [][Next]_vars

UsageType(usage) ==
  /\ usage.variant \in {"Known", "Unknown"}
  /\ IF usage.variant = "Known"
     THEN DOMAIN usage = {"variant", "quantity"}
          /\ usage.quantity \in 0..MaxQuantity
     ELSE DOMAIN usage = {"variant"}

PointType(point) ==
  /\ DOMAIN point = {"timestamp", "usage"}
  /\ point.timestamp \in 0..MaxTimestamp
  /\ UsageType(point.usage)

PointSequence(points) ==
  /\ DOMAIN points = 1..Len(points)
  /\ Len(points) <= MaxSourcePoints
  /\ \A index \in 1..Len(points) : PointType(points[index])

IdentityType(value) ==
  /\ DOMAIN value = {"code", "account", "region", "unit", "service", "period"}
  /\ value.code \in {"L-1", "L-2"}
  /\ value.account \in {"123456789012", "210987654321"}
  /\ value.region \in {"us-west-2", "us-east-1"}
  /\ value.unit \in {"requests/second", "requests"}
  /\ value.service \in {"ec2", "lambda"}
  /\ value.period \in {"2026-01", "2026-02"}

WindowType(value) ==
  /\ DOMAIN value = {"start", "end"}
  /\ value.start \in 0..MaxTimestamp
  /\ value.end \in 0..MaxTimestamp
  /\ value.start <= value.end

LimitType(value) ==
  /\ value.variant \in {"Known", "Unknown"}
  /\ IF value.variant = "Known"
     THEN DOMAIN value = {"variant", "quantity"}
          /\ value.quantity \in 0..MaxQuantity
     ELSE DOMAIN value = {"variant"}

ResultType(value) ==
  IF value = NoResult
  THEN TRUE
  ELSE IF value.status = "forecast"
       THEN /\ DOMAIN value = {"status", "label", "timestamp", "quotaCode",
                               "account", "region", "unit"}
            /\ value.label = "forecast"
            /\ value.timestamp \in 0..MaxTimestamp
            /\ value.quotaCode = Quota.code
            /\ value.account = Quota.account
            /\ value.region = Quota.region
            /\ value.unit = Quota.unit
       ELSE /\ value.status = "unknown"
            /\ DOMAIN value = {"status", "reason", "quotaCode", "account",
                               "region", "unit"}
            /\ value.quotaCode = Quota.code
            /\ value.account = Quota.account
            /\ value.region = Quota.region
            /\ value.unit = Quota.unit

TypeOK ==
  /\ phase \in 0..MaxPhase
  /\ inputCase \in {"none", "accepted", "flat", "decreasing", "unknown_usage",
                     "unknown_limit", "insufficient_samples", "service_mismatch",
                     "period_mismatch", "unit_mismatch", "code_mismatch",
                     "account_mismatch", "region_mismatch"}
  /\ WindowType(window)
  /\ PointSequence(source)
  /\ LimitType(limit)
  /\ PointSequence(selected)
  /\ IdentityType(identity)
  /\ ResultType(result)
  /\ ResultType(previousResult)
  /\ ResultType(lastSuccess)

InputRefinement ==
  phase = 0 \/
    /\ source = SourceFor(inputCase)
    /\ limit = LimitFor(inputCase)
    /\ selected = Select(source, window, 1, Len(source))
    /\ identity = IdentityFor(inputCase)

ProjectionContract ==
  phase = 0 \/ selected = Select(source, window, 1, Len(source))

ResultContract ==
  phase = 0 \/ result = PairingCalculate(identity, limit, selected)

ForecastMatches(value, points, output) ==
  IF value.variant = "Known"
  THEN LET known == KnownPoints(points, 1)
       IN IF Len(known) >= 2
          THEN LET first == Head(known)
                   last == known[Len(known)]
                   elapsed == last.timestamp - first.timestamp
                   increase == last.usage.quantity - first.usage.quantity
                   remaining == value.quantity - last.usage.quantity
               IN IF elapsed > 0 /\ increase > 0 /\ remaining > 0
                  THEN /\ output = ForecastResult(
                               last.timestamp + CeilingDiv(remaining * elapsed, increase))
                       /\ output.timestamp > last.timestamp
                  ELSE FALSE
          ELSE FALSE
  ELSE FALSE

ForecastContract ==
  result # NoResult /\ result.status = "forecast" =>
    /\ ForecastMatches(limit, selected, result)
    /\ inputCase = "accepted"

NoUnverifiedForecast ==
  IF result = NoResult \/ result.status # "forecast"
  THEN TRUE
  ELSE /\ limit.variant = "Known"
       /\ Len(KnownPoints(selected, 1)) = Len(selected)
       /\ Len(selected) >= 2
       /\ result.label = "forecast"
       /\ result.timestamp > KnownPoints(selected, 1)[
            Len(KnownPoints(selected, 1))].timestamp

AcceptedObservable ==
  phase \in {1, 2} =>
    /\ inputCase = "accepted"
    /\ selected = <<AcceptedFirst, UsagePoint(11, UsageKnown(15)), AcceptedLast>>
    /\ result = ForecastResult(13)
    /\ result.label = "forecast"
    /\ result.timestamp = 13
    /\ result.quotaCode = Quota.code
    /\ result.account = Quota.account
    /\ result.region = Quota.region
    /\ result.unit = Quota.unit

RepeatStable ==
  phase = 2 =>
    /\ result = previousResult
    /\ result = AcceptedOutcome
    /\ result = lastSuccess

FlatContract ==
  phase = 3 =>
    /\ inputCase = "flat"
    /\ result = FlatOutcome
    /\ result.status = "unknown"
    /\ result.reason = "non_positive_slope"
    /\ previousResult = lastSuccess

DecreasingContract ==
  phase = 4 =>
    /\ inputCase = "decreasing"
    /\ result = DecreasingOutcome
    /\ result.status = "unknown"
    /\ result.reason = "non_positive_slope"
    /\ previousResult = FlatOutcome
    /\ lastSuccess = AcceptedOutcome

UnknownLimitContract ==
  phase = 5 =>
    /\ inputCase = "unknown_limit"
    /\ result = UnknownLimitOutcome
    /\ result.status = "unknown"
    /\ result.reason = "unknown_limit"
    /\ previousResult = DecreasingOutcome

InsufficientSamplesContract ==
  phase = 6 =>
    /\ inputCase = "insufficient_samples"
    /\ result = InsufficientSamplesOutcome
    /\ result.status = "unknown"
    /\ result.reason = "insufficient_samples"
    /\ Len(KnownPoints(selected, 1)) = 1
    /\ previousResult = UnknownLimitOutcome

NoStalePublication ==
  phase \in 3..13 =>
    /\ result # lastSuccess
    /\ result.status # "forecast"
    /\ lastSuccess = AcceptedOutcome

ServiceMismatchContract ==
  phase = 7 =>
    /\ inputCase = "service_mismatch"
    /\ identity.service # QuotaIdentity.service
    /\ result = ServiceMismatchOutcome
    /\ result = IdentityMismatchOracle("service_mismatch")
    /\ previousResult = InsufficientSamplesOutcome
    /\ lastSuccess = AcceptedOutcome

PeriodMismatchContract ==
  phase = 8 =>
    /\ inputCase = "period_mismatch"
    /\ identity.period # QuotaIdentity.period
    /\ result = PeriodMismatchOutcome
    /\ result = IdentityMismatchOracle("period_mismatch")
    /\ previousResult = ServiceMismatchOutcome
    /\ lastSuccess = AcceptedOutcome

UnitMismatchContract ==
  phase = 9 =>
    /\ inputCase = "unit_mismatch"
    /\ identity.unit # QuotaIdentity.unit
    /\ result = UnitMismatchOutcome
    /\ result = IdentityMismatchOracle("unit_mismatch")
    /\ previousResult = PeriodMismatchOutcome
    /\ lastSuccess = AcceptedOutcome

CodeMismatchContract ==
  phase = 10 =>
    /\ inputCase = "code_mismatch"
    /\ identity.code # QuotaIdentity.code
    /\ result = CodeMismatchOutcome
    /\ result = IdentityMismatchOracle("code_mismatch")
    /\ previousResult = UnitMismatchOutcome
    /\ lastSuccess = AcceptedOutcome

AccountMismatchContract ==
  phase = 11 =>
    /\ inputCase = "account_mismatch"
    /\ identity.account # QuotaIdentity.account
    /\ result = AccountMismatchOutcome
    /\ result = IdentityMismatchOracle("account_mismatch")
    /\ previousResult = CodeMismatchOutcome
    /\ lastSuccess = AcceptedOutcome

RegionMismatchContract ==
  phase = 12 =>
    /\ inputCase = "region_mismatch"
    /\ identity.region # QuotaIdentity.region
    /\ result = RegionMismatchOutcome
    /\ result = IdentityMismatchOracle("region_mismatch")
    /\ previousResult = AccountMismatchOutcome
    /\ lastSuccess = AcceptedOutcome

MissingUsageWitness ==
  /\ phase = 13
  /\ selected = <<AcceptedFirst, UsagePoint(11, UsageUnknown), AcceptedLast>>
  /\ previousResult = ForecastResult(13)
  /\ lastSuccess = previousResult
  /\ result = UnknownResult("unknown_usage")

NotReachedMissingUsage == ~MissingUsageWitness

Safety ==
  /\ TypeOK
  /\ InputRefinement
  /\ ProjectionContract
  /\ ResultContract
  /\ ForecastContract
  /\ NoUnverifiedForecast
  /\ AcceptedObservable
  /\ RepeatStable
  /\ FlatContract
  /\ DecreasingContract
  /\ UnknownLimitContract
  /\ InsufficientSamplesContract
  /\ ServiceMismatchContract
  /\ PeriodMismatchContract
  /\ UnitMismatchContract
  /\ CodeMismatchContract
  /\ AccountMismatchContract
  /\ RegionMismatchContract
  /\ (phase = 13 => MissingUsageWitness)
  /\ NoStalePublication

HappyWitness ==
  /\ phase = 2
  /\ result = ForecastResult(13)
  /\ previousResult = result
  /\ lastSuccess = result

FailureWitness ==
  /\ phase = 4
  /\ result = DecreasingOutcome
  /\ previousResult = FlatOutcome
  /\ lastSuccess = AcceptedOutcome
  /\ result.status = "unknown"
  /\ result # lastSuccess

EdgeWitness ==
  /\ phase = 6
  /\ result = InsufficientSamplesOutcome
  /\ result.status = "unknown"
  /\ result.reason = "insufficient_samples"
  /\ previousResult = UnknownLimitOutcome
  /\ UnknownLimitOutcome.status = "unknown"

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

ServiceMismatchWitness ==
  /\ phase = 7
  /\ result = IdentityMismatchOracle("service_mismatch")
  /\ result = ServiceMismatchOutcome
  /\ result # lastSuccess

PeriodMismatchWitness ==
  /\ phase = 8
  /\ result = IdentityMismatchOracle("period_mismatch")
  /\ result = PeriodMismatchOutcome
  /\ result # lastSuccess

UnitMismatchWitness ==
  /\ phase = 9
  /\ result = IdentityMismatchOracle("unit_mismatch")
  /\ result = UnitMismatchOutcome
  /\ result # lastSuccess

CodeMismatchWitness ==
  /\ phase = 10
  /\ result = IdentityMismatchOracle("code_mismatch")
  /\ result = CodeMismatchOutcome
  /\ result # lastSuccess

AccountMismatchWitness ==
  /\ phase = 11
  /\ result = IdentityMismatchOracle("account_mismatch")
  /\ result = AccountMismatchOutcome
  /\ result # lastSuccess

RegionMismatchWitness ==
  /\ phase = 12
  /\ result = IdentityMismatchOracle("region_mismatch")
  /\ result = RegionMismatchOutcome
  /\ result # lastSuccess

NotReachedServiceMismatch == ~ServiceMismatchWitness
NotReachedPeriodMismatch == ~PeriodMismatchWitness
NotReachedUnitMismatch == ~UnitMismatchWitness
NotReachedCodeMismatch == ~CodeMismatchWitness
NotReachedAccountMismatch == ~AccountMismatchWitness
NotReachedRegionMismatch == ~RegionMismatchWitness

====
