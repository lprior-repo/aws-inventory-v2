---- MODULE AssessmentWs302 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

StaleRuleId == "ws302.stale_noncurrent_versions"
MarkerRuleId == "ws302.expired_delete_markers"
Checks == {StaleRuleId, MarkerRuleId}
VersioningStates == {"enabled", "suspended", "unversioned"}
Classifications == {"not-assessed", "not-eligible"}
Missing == -1

LookbackDays == 90
MarkerLifecycleEnabled == TRUE
StaleMinimumBillableQuantity == 1
MarkerMinimumBillableQuantity == 1000
StaleThreshold == "unresolved: no authoritative S3 quote to establish a cost threshold"
MarkerThreshold == "unresolved: no authoritative S3 quote to establish a cost threshold"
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
(* No S3 price-list resolver binds authority, scope, currency, unit and date. *)
S3PriceResolved == FALSE
NoPrice == -1
MaxGib == 600
MaxCount == 20000
StaleRemediation == "lifecycle transition or expire noncurrent versions past the lookback; currently withheld without an authoritative catalog quote"
MarkerRemediation == "remove expired delete markers; currently withheld without an authoritative catalog quote"

StaleInput(gib, age, versioning, protection) ==
    [check |-> StaleRuleId, gib |-> gib, age |-> age,
     count |-> Missing, lifecycle_enabled |-> Missing,
     versioning |-> versioning, protection |-> protection]
MarkerInput(count, lifecycle_enabled, versioning) ==
    [check |-> MarkerRuleId, gib |-> Missing, age |-> Missing,
     count |-> count, lifecycle_enabled |-> lifecycle_enabled,
     versioning |-> versioning, protection |-> "unprotected"]

StaleExample == StaleInput(100, 95, "enabled", "unprotected")
MarkerExample == MarkerInput(2500, TRUE, "enabled")
MissingAge == StaleInput(100, Missing, "enabled", "unprotected")
MissingGibNegativeAge == StaleInput(Missing, -1, "enabled", "unprotected")
NegativeAgeMissingGib == StaleInput(-1, Missing, "enabled", "unprotected")
MissingLifecycle == MarkerInput(2500, Missing, "enabled")
DisabledLifecycle == MarkerInput(2500, FALSE, "enabled")
MissingMarkerCount == MarkerInput(Missing, TRUE, "enabled")
InvalidMarkerCount == MarkerInput(-1, Missing, "enabled")
YoungStale == StaleInput(100, 89, "enabled", "unprotected")
SuspendedExample == StaleInput(100, 95, "suspended", "unprotected")
BelowMinimumStale == StaleInput(0, 95, "enabled", "unprotected")
MinimumStale == StaleInput(1, 95, "enabled", "unprotected")
BelowMinimumMarkers == MarkerInput(999, TRUE, "enabled")
MinimumMarkers == MarkerInput(1000, TRUE, "enabled")
AllInputs == {StaleExample, MarkerExample, MissingAge, MissingGibNegativeAge, NegativeAgeMissingGib, MissingLifecycle,
              MissingMarkerCount, InvalidMarkerCount, DisabledLifecycle, SuspendedExample, BelowMinimumStale,
              MinimumStale, BelowMinimumMarkers, MinimumMarkers}

Eligible(input) == input.versioning = "enabled"
ValidCheck(input) == input.check \in Checks
HasSignal(input) ==
    IF input.check = StaleRuleId
    THEN input.gib # Missing /\ input.age # Missing
    ELSE input.lifecycle_enabled # Missing
SignalIsOld(input) == IF input.check = StaleRuleId
    THEN input.age >= LookbackDays
    ELSE TRUE
PositiveEvidence(input) ==
    IF input.check = StaleRuleId
    THEN input.gib >= 0 /\ input.age >= 0
    ELSE input.count >= 0
StaleQuantityInvalid(input) ==
    input.check = StaleRuleId
        /\ ((input.age # Missing /\ input.age < 0)
            \/ (input.gib # Missing /\ input.gib < 0))
MeetsMinimumBillableQuantity(input) ==
    IF input.check = StaleRuleId
        THEN input.gib >= StaleMinimumBillableQuantity
    ELSE input.count >= MarkerMinimumBillableQuantity
MarkerCountInvalid(input) ==
    input.check = MarkerRuleId /\ input.count # Missing /\ input.count < 0

Classify(input) ==
    IF ~ValidCheck(input) THEN "not-eligible"
    ELSE IF ~Eligible(input) THEN "not-eligible"
    ELSE IF input.check = StaleRuleId /\ input.age = Missing THEN "not-assessed"
    ELSE IF MarkerCountInvalid(input) \/ StaleQuantityInvalid(input) THEN "not-assessed"
    ELSE IF input.check = MarkerRuleId /\ input.lifecycle_enabled = FALSE THEN "not-eligible"
    ELSE IF input.check = MarkerRuleId /\ input.lifecycle_enabled = Missing THEN "not-assessed"
    ELSE IF input.check = MarkerRuleId /\ input.count = Missing THEN "not-assessed"
    ELSE IF ~HasSignal(input) THEN "not-assessed"
    ELSE IF ~PositiveEvidence(input) THEN "not-assessed"
    ELSE IF ~MeetsMinimumBillableQuantity(input) THEN "not-eligible"
    ELSE IF ~SignalIsOld(input) THEN "not-eligible"
    ELSE IF ~S3PriceResolved THEN "not-assessed"
    ELSE "not-assessed"

(* Savings remain absent until an authoritative S3 quote is resolved. *)
Savings(input) == NoPrice
UnpricedReason(input) ==
    IF Classify(input) = "not-eligible" THEN "NotEligible"
    ELSE IF input.check = StaleRuleId /\ input.age = Missing THEN "MissingNoncurrentAge"
    ELSE IF MarkerCountInvalid(input) \/ StaleQuantityInvalid(input) THEN "InvalidQuantity"
    ELSE IF input.check = StaleRuleId /\ input.gib = Missing THEN "MissingNoncurrentGib"
    ELSE IF input.check = MarkerRuleId /\ input.lifecycle_enabled = Missing THEN "MissingMarkerLifecycle"
    ELSE IF input.check = MarkerRuleId /\ input.count = Missing THEN "MissingMarkerCount"
    ELSE IF ~HasSignal(input) THEN "MissingEvidence"
    ELSE IF ~PositiveEvidence(input) THEN "InvalidQuantity"
    ELSE IF input.check = StaleRuleId THEN "MissingStaleRate"
    ELSE "MissingMarkerRate"
Result(input) ==
    [id |-> input.check, classification |-> Classify(input), savings |-> Savings(input),
     unpriced_reason |-> UnpricedReason(input),
     amount_basis |-> IF Savings(input) = NoPrice THEN "absent" ELSE "gross",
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
      [] Scenario = "failure" -> <<MissingLifecycle, MarkerExample>>
      [] Scenario = "edge" -> <<MinimumMarkers, BelowMinimumMarkers, SuspendedExample, DisabledLifecycle>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

TLAInvariants == <<TypeOK, EligibilityIsolatesCheck, AssessmentReasonsAreExplicit, PolicyDimensionsAreDistinct, NoUnverifiedSavings, DistinctPolicyEvidence, IdBoundOutcomes, HistoryMatchesCalls, ConsumerBoundaryMatchesPublic>>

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
    /\ Classify(StaleExample) # "not-eligible"
    /\ Classify(MarkerExample) # "not-eligible"
    /\ Classify(MinimumStale) # "not-eligible"
    /\ Classify(MinimumMarkers) # "not-eligible"
    /\ Classify(BelowMinimumStale) = "not-eligible"
    /\ Classify(BelowMinimumMarkers) = "not-eligible"

AssessmentReasonsAreExplicit ==
    /\ UnpricedReason(StaleExample) = "MissingStaleRate"
    /\ UnpricedReason(MarkerExample) = "MissingMarkerRate"
    /\ UnpricedReason(MissingAge) = "MissingNoncurrentAge"
    /\ UnpricedReason(MissingGibNegativeAge) = "InvalidQuantity"
    /\ Classify(MissingGibNegativeAge) = "not-assessed"
    /\ UnpricedReason(NegativeAgeMissingGib) = "MissingNoncurrentAge"
    /\ Classify(NegativeAgeMissingGib) = "not-assessed"
    /\ UnpricedReason(MissingLifecycle) = "MissingMarkerLifecycle"
    /\ UnpricedReason(MissingMarkerCount) = "MissingMarkerCount"
    /\ UnpricedReason(BelowMinimumMarkers) = "NotEligible"
    /\ UnpricedReason(BelowMinimumStale) = "NotEligible"
    /\ UnpricedReason(MinimumStale) = "MissingStaleRate"
    /\ UnpricedReason(MinimumMarkers) = "MissingMarkerRate"
    /\ Classify(MissingAge) = "not-assessed"
    /\ Classify(MissingLifecycle) = "not-assessed"
    /\ UnpricedReason(MissingMarkerCount) = "MissingMarkerCount"
    /\ Classify(MissingMarkerCount) = "not-assessed"
    /\ UnpricedReason(InvalidMarkerCount) = "InvalidQuantity"
    /\ Classify(InvalidMarkerCount) = "not-assessed"
    /\ Classify(StaleExample) = "not-assessed"
    /\ Classify(MarkerExample) = "not-assessed"
    /\ UnpricedReason(YoungStale) = "NotEligible"
    /\ Classify(YoungStale) = "not-eligible"
    /\ UnpricedReason(DisabledLifecycle) = "NotEligible"
    /\ Classify(DisabledLifecycle) = "not-eligible"
    /\ Classify(BelowMinimumStale) = "not-eligible"
    /\ Classify(MinimumStale) = "not-assessed"
    /\ Classify(BelowMinimumMarkers) = "not-eligible"
    /\ Classify(MinimumMarkers) = "not-assessed"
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
    /\ MarkerLifecycleEnabled = TRUE
    /\ StaleMinimumBillableQuantity = 1
    /\ MarkerMinimumBillableQuantity = 1000
    /\ StaleThreshold = "unresolved: no authoritative S3 quote to establish a cost threshold"
    /\ MarkerThreshold = "unresolved: no authoritative S3 quote to establish a cost threshold"
    /\ StalePriceUnit # MarkerPriceUnit
    /\ StaleAWSSource # MarkerAWSApiSources
    /\ StaleRemediation # MarkerRemediation
    /\ Result(StaleExample).remediation_policy = StaleRemediation
    /\ Result(MarkerExample).remediation_policy = MarkerRemediation

NoUnverifiedSavings ==
    /\ \A input \in AllInputs : Savings(input) = NoPrice
    /\ publication = <<>>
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
    /\ Result(StaleExample).unpriced_reason = "MissingStaleRate"
    /\ Result(StaleExample).evidence.gib = 100
    /\ Result(StaleExample).unit = StalePriceUnit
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
    /\ Result(MarkerExample).unpriced_reason = "MissingMarkerRate"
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
    /\ history[1].id = StaleRuleId
    /\ history[1].classification = "not-assessed"
    /\ history[1].unpriced_reason = "MissingStaleRate"
    /\ history[1].evidence.gib = 100
    /\ history[1].savings = NoPrice
    /\ publication = <<>>
FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(MissingLifecycle)
    /\ history[1].classification = "not-assessed"
    /\ history[1].id = MarkerRuleId
    /\ history[1].unpriced_reason = "MissingMarkerLifecycle"
    /\ history[1].evidence.lifecycle_enabled = Missing
    /\ history[1].savings = NoPrice
    /\ history[2] = Result(MarkerExample)
    /\ history[2].classification = "not-assessed"
    /\ history[2].id = MarkerRuleId
    /\ history[2].unpriced_reason = "MissingMarkerRate"
    /\ history[2].evidence.count = 2500
    /\ history[2].evidence.lifecycle_enabled = TRUE
    /\ history[2].savings = NoPrice
    /\ publication = <<>>
EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1] = Result(MinimumMarkers)
    /\ history[1].classification = "not-assessed"
    /\ history[1].id = MarkerRuleId
    /\ history[1].unpriced_reason = "MissingMarkerRate"
    /\ history[1].evidence.count = 1000
    /\ history[1].savings = NoPrice
    /\ history[2] = Result(BelowMinimumMarkers)
    /\ history[2].classification = "not-eligible"
    /\ history[2].id = MarkerRuleId
    /\ history[2].unpriced_reason = "NotEligible"
    /\ history[2].evidence.count = 999
    /\ history[2].savings = NoPrice
    /\ history[3] = Result(SuspendedExample)
    /\ history[3].classification = "not-eligible"
    /\ history[3].id = StaleRuleId
    /\ history[3].unpriced_reason = "NotEligible"
    /\ history[3].savings = NoPrice
    /\ history[4] = Result(DisabledLifecycle)
    /\ history[4].classification = "not-eligible"
    /\ history[4].id = MarkerRuleId
    /\ history[4].unpriced_reason = "NotEligible"
    /\ history[4].evidence.lifecycle_enabled = FALSE
    /\ history[4].savings = NoPrice
    /\ publication = <<>>

ReachedHappy == HappyWitness
NotReachedHappy == ~ReachedHappy
ReachedFailure == FailureWitness
NotReachedFailure == ~ReachedFailure
ReachedEdge == EdgeWitness
NotReachedEdge == ~ReachedEdge

====
