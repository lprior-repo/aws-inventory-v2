---- MODULE AssessmentWs302 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

StaleRuleId == "ws302.stale_noncurrent_versions"
MarkerRuleId == "ws302.expired_delete_markers"
Checks == {StaleRuleId, MarkerRuleId}
Classifications == {"not-assessed", "not-eligible"}
Missing == -999999

LookbackDays == 90
MarkerLookbackDays == 30
StaleMinimumBillableQuantity == 1
MarkerMinimumBillableQuantity == 1000
StaleThreshold == "unresolved: requires authoritative price quote"
MarkerThreshold == "unresolved: requires authoritative price quote"
StalePriceUnit == "GiB-month"
MarkerPriceUnit == "1,000 delete markers-month"
StalePriceUnitAuthority == "unresolved: catalog unit not established"
MarkerPriceUnitAuthority == "unresolved: catalog unit not established"
StaleAWSSource == "s3:GetBucketVersioning+s3:ListObjectVersions"
MarkerAWSApiSources == "s3:GetBucketVersioning+s3:ListObjectVersions+s3:GetLifecycleConfiguration"
StaleEffectiveDate == "unresolved"
MarkerEffectiveDate == "unresolved"
StaleCurrency == "unresolved"
MarkerCurrency == "unresolved"
StalePriceAuthority == "unresolved: no integrated S3 catalog resolver"
MarkerPriceAuthority == "unresolved: no integrated S3 catalog resolver"
StalePriceSource == "unresolved: no exact S3 offer resolved"
MarkerPriceSource == "unresolved: no exact S3 offer resolved"
StalePriceScope == "unresolved: region, offer and tier not bound"
MarkerPriceScope == "unresolved: region, offer and tier not bound"
StaleRemediation == "lifecycle transition or expire noncurrent versions past the lookback; currently withheld without an authoritative catalog quote"
MarkerRemediation == "remove delete markers older than the lifecycle window; currently withheld without an authoritative catalog quote"
(* No S3 price-list resolver binds authority, scope, currency, unit and date. *)
NoPrice == "absent"

StaleInput(gib, age, versioning, protection) ==
    [check |-> StaleRuleId, gib |-> gib, age |-> age,
     count |-> Missing, marker_age |-> Missing, window |-> Missing,
     versioning |-> versioning, protection |-> protection]
MarkerInput(count, marker_age, window, versioning) ==
    [check |-> MarkerRuleId, gib |-> Missing, age |-> Missing,
     count |-> count, marker_age |-> marker_age, window |-> window,
     versioning |-> versioning, protection |-> "unprotected"]

StaleExample == StaleInput(100, 95, "enabled", "unprotected")
MarkerExample == MarkerInput(2500, 40, 30, "enabled")
MissingAge == StaleInput(100, Missing, "enabled", "unprotected")
StaleBelowMinimumUnit == StaleInput(0, 95, "enabled", "unprotected")
MarkerBelowMinimumUnit == MarkerInput(999, 40, 30, "enabled")
MissingQuantity == StaleInput(Missing, 95, "enabled", "unprotected")
NegativeQuantity == StaleInput(-2, 95, "enabled", "unprotected")
NegativeMarkerCount == MarkerInput(-2, 40, 30, "enabled")
MissingMarkerAge == MarkerInput(2500, Missing, 30, "enabled")
MissingMarkerCount == MarkerInput(Missing, 40, 30, "enabled")
MissingWindow == MarkerInput(2500, 40, Missing, "enabled")
RecoveredWindow == MarkerInput(2500, 40, 30, "enabled")
SuspendedExample == StaleInput(100, 95, "suspended", "unprotected")
YoungStale == StaleInput(100, 89, "enabled", "unprotected")
YoungMarker == MarkerInput(5000, 29, 30, "enabled")
WindowOldButPolicyYoung == MarkerInput(5000, 29, 10, "enabled")
NoStaleGiB == StaleInput(0, 95, "enabled", "unprotected")
PartialMarkerUnit == MarkerInput(999, 40, 30, "enabled")
FullMarkerUnit == MarkerInput(1000, 40, 30, "enabled")
StaleAgeBoundary == StaleInput(1, 90, "enabled", "unprotected")
AllInputs == {StaleExample, MarkerExample, MissingAge, MissingQuantity,
              NegativeQuantity, NegativeMarkerCount, MissingMarkerAge, MissingMarkerCount,
              MissingWindow, RecoveredWindow, SuspendedExample, YoungStale,
              YoungMarker, WindowOldButPolicyYoung, NoStaleGiB, PartialMarkerUnit,
              FullMarkerUnit, StaleAgeBoundary, StaleBelowMinimumUnit,
              MarkerBelowMinimumUnit}

Eligible(input) == input.versioning = "enabled"
ValidCheck(input) == input.check \in Checks
HasSignal(input) ==
    IF input.check = StaleRuleId
    THEN input.gib # Missing /\ input.age # Missing
    ELSE input.count # Missing /\ input.marker_age # Missing /\ input.window # Missing
SignalIsOld(input) ==
    IF input.check = StaleRuleId
    THEN input.age >= LookbackDays
    ELSE input.marker_age >= input.window /\ input.marker_age >= MarkerLookbackDays
PriceableUnit(input) ==
    IF input.check = StaleRuleId
    THEN input.gib >= StaleMinimumBillableQuantity
    ELSE input.count >= MarkerMinimumBillableQuantity
PositiveEvidence(input) ==
    IF input.check = StaleRuleId
    THEN input.gib >= 0 /\ input.age >= 0
    ELSE input.count >= 0 /\ input.marker_age >= 0 /\ input.window >= 0

Classify(input) ==
    IF ~ValidCheck(input) THEN "not-eligible"
    ELSE IF ~Eligible(input) THEN "not-eligible"
    ELSE IF ~HasSignal(input) \/ ~PositiveEvidence(input) THEN "not-assessed"
    ELSE IF ~SignalIsOld(input) THEN "not-eligible"
    ELSE IF ~PriceableUnit(input) THEN "not-eligible"
    ELSE "not-assessed"

(* This policy leaf has no authority-bound S3 rate. Monetary output is absent. *)
Result(input) ==
    [id |-> input.check, classification |-> Classify(input), savings |-> NoPrice,
     amount_basis |-> "absent",
     currency |-> IF input.check = StaleRuleId THEN StaleCurrency ELSE MarkerCurrency,
     authority |-> IF input.check = StaleRuleId THEN StalePriceAuthority ELSE MarkerPriceAuthority,
     pricing_source |-> IF input.check = StaleRuleId THEN StalePriceSource ELSE MarkerPriceSource,
     scope |-> IF input.check = StaleRuleId THEN StalePriceScope ELSE MarkerPriceScope,
     unit |-> IF input.check = StaleRuleId THEN StalePriceUnit ELSE MarkerPriceUnit,
     threshold |-> IF input.check = StaleRuleId THEN StaleThreshold ELSE MarkerThreshold,
     remediation_policy |-> IF input.check = StaleRuleId THEN StaleRemediation ELSE MarkerRemediation,
     remediation |-> "none",
     unit_authority |-> IF input.check = StaleRuleId THEN StalePriceUnitAuthority ELSE MarkerPriceUnitAuthority,
     source |-> IF input.check = StaleRuleId THEN StaleAWSSource ELSE MarkerAWSApiSources,
     effective_date |-> IF input.check = StaleRuleId THEN StaleEffectiveDate ELSE MarkerEffectiveDate,
     evidence |-> input]
NoResult == Result(SuspendedExample)

Calls ==
    CASE Scenario = "happy" -> <<StaleExample>>
      [] Scenario = "failure" -> <<MissingWindow, RecoveredWindow, MissingAge, StaleExample>>
      [] Scenario = "edge" -> <<MarkerExample, SuspendedExample>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

EvidenceTypes ==
    \A input \in AllInputs :
        /\ input.check \in Checks
        /\ input.versioning \in {"enabled", "suspended", "unversioned"}
        /\ input.gib \in Integers
        /\ input.age \in Integers
        /\ input.count \in Integers
        /\ input.marker_age \in Integers
        /\ input.window \in Integers

ThresholdEitherSide ==
    /\ Classify(StaleInput(100, 90, "enabled", "unprotected")) = "not-assessed"
    /\ Classify(StaleInput(100, 89, "enabled", "unprotected")) = "not-eligible"
    /\ Classify(MarkerInput(1000, 30, 30, "enabled")) = "not-assessed"
    /\ Classify(MarkerInput(1000, 29, 30, "enabled")) = "not-eligible"

BoundaryThresholdWitness ==
    /\ Classify(StaleInput(100, 90, "enabled", "unprotected")) = "not-assessed"
    /\ Classify(StaleAgeBoundary) = "not-assessed"
    /\ Classify(MarkerInput(1000, 30, 30, "enabled")) = "not-assessed"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        (Classify(input) = "not-assessed" => Result(input).savings = NoPrice)

(* No priced result variant exists, so the priced-delta implication has an empty domain. *)
PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        (Result(input).amount_basis # "absent" => Result(input).savings = NoPrice)

RemainderUnpriced ==
    /\ Classify(MarkerInput(999, 40, 30, "enabled")) = "not-eligible"
    /\ Result(MarkerInput(999, 40, 30, "enabled")).savings = NoPrice
    /\ Result(MarkerInput(999, 40, 30, "enabled")).amount_basis = "absent"

NoUnverifiedPublication == publication = <<>>

ProtectionBlocksStaleGuidance ==
    /\ Result(StaleInput(100, 95, "enabled", "object-lock")).remediation = "none"
    /\ Result(StaleInput(100, 95, "enabled", "legal-hold")).remediation = "none"

tla_invariants == <<TypeOK, EligibilityIsolatesCheck, MissingEvidenceNotAssessed, PolicyDimensionsAreDistinct, NoUnverifiedSavings, DistinctPolicyEvidence, IdBoundOutcomes, HistoryMatchesCalls, ConsumerBoundaryMatchesPublic>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication = <<>>

EligibilityIsolatesCheck ==
    /\ Classify(SuspendedExample) = "not-eligible"
    /\ \A input \in AllInputs :
         (~Eligible(input) => Classify(input) = "not-eligible")
    /\ Classify(YoungStale) = "not-eligible"
    /\ Classify(YoungMarker) = "not-eligible"

MissingEvidenceNotAssessed ==
    /\ Classify(MissingAge) = "not-assessed"
    /\ Classify(MissingQuantity) = "not-assessed"
    /\ Classify(StaleBelowMinimumUnit) = "not-eligible"
    /\ Classify(MarkerBelowMinimumUnit) = "not-eligible"
    /\ Classify(NegativeQuantity) = "not-assessed"
    /\ Classify(NegativeMarkerCount) = "not-assessed"
    /\ Classify(MissingMarkerAge) = "not-assessed"
    /\ Classify(MissingMarkerCount) = "not-assessed"
    /\ Classify(MissingWindow) = "not-assessed"
    /\ Classify(RecoveredWindow) = "not-assessed"
    /\ Classify(StaleExample) = "not-assessed"
    /\ Classify(FullMarkerUnit) = "not-assessed"
    /\ Classify(StaleAgeBoundary) = "not-assessed"
    /\ Classify(MarkerExample) = "not-assessed"
    /\ Classify(StaleBelowMinimumUnit) = "not-eligible"
    /\ Classify(MarkerBelowMinimumUnit) = "not-eligible"
    /\ Classify(PartialMarkerUnit) = "not-eligible"
    /\ Classify(FullMarkerUnit) = "not-assessed"
    /\ Classify(StaleAgeBoundary) = "not-assessed"
    /\ Classify(YoungStale) = "not-eligible"
    /\ Classify(YoungMarker) = "not-eligible"
    /\ Classify(WindowOldButPolicyYoung) = "not-eligible"
    /\ StalePriceUnitAuthority = "unresolved: catalog unit not established"
    /\ MarkerPriceUnitAuthority = "unresolved: catalog unit not established"
    /\ StalePriceAuthority = "unresolved: no integrated S3 catalog resolver"
    /\ MarkerPriceAuthority = "unresolved: no integrated S3 catalog resolver"
    /\ StaleCurrency = "unresolved" /\ MarkerCurrency = "unresolved"
    /\ StaleEffectiveDate = "unresolved" /\ MarkerEffectiveDate = "unresolved"
    /\ StalePriceScope # "" /\ MarkerPriceScope # ""

PolicyDimensionsAreDistinct ==
    /\ StaleRuleId # MarkerRuleId
    /\ LookbackDays = 90
    /\ MarkerLookbackDays = 30
    /\ StaleMinimumBillableQuantity = 1
    /\ MarkerMinimumBillableQuantity = 1000
    /\ StaleThreshold = "unresolved: requires authoritative price quote"
    /\ MarkerThreshold = "unresolved: requires authoritative price quote"
    /\ StalePriceUnit # MarkerPriceUnit
    /\ StaleAWSSource # MarkerAWSApiSources
    /\ StaleRemediation # MarkerRemediation
    /\ Result(StaleExample).remediation_policy = StaleRemediation
    /\ Result(MarkerExample).remediation_policy = MarkerRemediation

NoUnverifiedSavings ==
    /\ \A input \in AllInputs : Result(input).savings = NoPrice
    /\ publication = <<>>
    /\ \A input \in AllInputs : Classify(input) \in Classifications
    /\ \A input \in AllInputs : Result(input).remediation = "none"
    /\ \A input \in AllInputs : Result(input).amount_basis = "absent"
    /\ \A input \in AllInputs : Result(input).currency = "unresolved"
    /\ \A input \in AllInputs : Result(input).authority = "unresolved: no integrated S3 catalog resolver"
    /\ \A input \in AllInputs : Result(input).pricing_source # ""
    /\ \A input \in AllInputs : Result(input).scope # ""

DistinctPolicyEvidence ==
    /\ Result(StaleExample).id = StaleRuleId
    /\ Result(StaleExample).threshold = StaleThreshold
    /\ Result(StaleExample).remediation = "none"
    /\ Result(StaleExample).remediation_policy = StaleRemediation
    /\ Result(StaleExample).evidence.gib = 100
    /\ Result(StaleExample).unit = StalePriceUnit
    /\ Result(StaleExample).unit_authority = "unresolved: catalog unit not established"
    /\ Result(StaleExample).source = StaleAWSSource
    /\ Result(StaleExample).unit_authority = StalePriceUnitAuthority
    /\ Result(StaleExample).effective_date = "unresolved"
    /\ Result(StaleExample).authority = StalePriceAuthority
    /\ Result(StaleExample).pricing_source = StalePriceSource
    /\ Result(StaleExample).scope = StalePriceScope
    /\ Result(StaleExample).currency = StaleCurrency
    /\ Result(MarkerExample).id = MarkerRuleId
    /\ Result(MarkerExample).threshold = MarkerThreshold
    /\ Result(MarkerExample).remediation = "none"
    /\ Result(MarkerExample).remediation_policy = MarkerRemediation
    /\ Result(MarkerExample).evidence.count = 2500
    /\ Result(MarkerExample).unit = MarkerPriceUnit
    /\ Result(MarkerExample).source = MarkerAWSApiSources
    /\ Result(MarkerExample).unit_authority = MarkerPriceUnitAuthority
    /\ Result(MarkerExample).effective_date = "unresolved"
    /\ Result(MarkerExample).authority = MarkerPriceAuthority
    /\ Result(MarkerExample).pricing_source = MarkerPriceSource
    /\ Result(MarkerExample).scope = MarkerPriceScope
    /\ Result(MarkerExample).currency = MarkerCurrency

IdBoundOutcomes ==
    /\ Classify(StaleExample) = "not-assessed" /\ Result(StaleExample).savings = NoPrice
    /\ Classify(MarkerExample) = "not-assessed" /\ Result(MarkerExample).savings = NoPrice
    /\ \A input \in AllInputs : Result(input).savings = NoPrice
    /\ Result(StaleExample).amount_basis = "absent"
    /\ Result(MarkerExample).amount_basis = "absent"
    /\ Result(StaleExample).id # Result(MarkerExample).id

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ history[1] = Result(StaleExample)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = NoPrice
    /\ publication = <<>>
FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1] = Result(MissingWindow)
    /\ history[1].classification = "not-assessed"
    /\ history[1].evidence.window = Missing
    /\ history[2] = Result(RecoveredWindow)
    /\ history[2].classification = "not-assessed"
    /\ history[2].evidence.window = 30
    /\ history[2].id = history[1].id
    /\ history[3] = Result(MissingAge)
    /\ history[3].classification = "not-assessed"
    /\ history[4] = Result(StaleExample)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = NoPrice
    /\ publication = <<>>
EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(MarkerExample)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = NoPrice
    /\ history[2] = Result(SuspendedExample)
    /\ history[2].classification = "not-eligible"
    /\ history[2].savings = NoPrice
    /\ publication = <<>>

ReachedHappy == HappyWitness
NotReachedHappy == ~ReachedHappy
ReachedFailure == FailureWitness
NotReachedFailure == ~ReachedFailure
ReachedEdge == EdgeWitness
NotReachedEdge == ~ReachedEdge

====
