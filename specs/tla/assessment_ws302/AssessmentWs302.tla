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
Missing == -999999
LifecycleEnabled == "enabled"
LifecycleDisabled == "disabled"
LifecycleMissing == "missing"

LookbackDays == 91
MarkerLifecycleEnabled == LifecycleEnabled
StaleMinimumBillableQuantity == 1
MarkerMinimumBillableQuantity == 1
StaleThreshold == "unresolved: no authoritative S3 quote to establish a cost threshold"
MarkerThreshold == "unresolved: no authoritative S3 quote to establish a cost threshold"
StalePriceUnit == "GiB-month"
MarkerPriceUnit == "delete-marker-month"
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
S3PriceResolved == FALSE
NoPrice == -1
MaxGib == 600
MaxCount == 20000
StaleRemediation == "lifecycle transition or expire noncurrent versions past the lookback; currently withheld without an authoritative catalog quote"
MarkerRemediation == "remove expired delete markers; currently withheld without an authoritative catalog quote"

StaleInput(gib, qualified_gib, age, versioning, protection) ==
    [check |-> StaleRuleId, gib |-> gib,   qualified_gib |-> qualified_gib, age |-> age,
     version_listing_complete |-> TRUE,
     count |-> Missing, qualified_count |-> Missing, lifecycle_enabled |-> LifecycleMissing,
     cleanup_action_enabled |-> LifecycleMissing,
     markers_current |-> LifecycleMissing, no_remaining_versions |-> LifecycleMissing,
     versioning |-> versioning, protection |-> protection]
MarkerInput(count, qualified_count, lifecycle_state, current_state, remaining_state, versioning) ==
    [check |-> MarkerRuleId, gib |-> Missing, qualified_gib |-> Missing, age |-> Missing,
     version_listing_complete |-> TRUE,
     count |-> count, qualified_count |-> qualified_count, lifecycle_enabled |-> lifecycle_state,
     cleanup_action_enabled |-> lifecycle_state,
     markers_current |-> current_state, no_remaining_versions |-> remaining_state,
     versioning |-> versioning, protection |-> "unprotected"]

StaleExample == StaleInput(100, 100, 95, "enabled", "unprotected")
MixedAgeStale == StaleInput(100, Missing, 95, "enabled", "unprotected")
MixedAgeBelowMinimumStale == StaleInput(100, 0, 95, "enabled", "unprotected")
MixedAgeQualifyingStale == StaleInput(100, 1, 95, "enabled", "unprotected")
MixedQualifiedMarkers == MarkerInput(2500, 1, LifecycleEnabled, "true", "true", "enabled")
InsufficientQualifiedMarkers == MarkerInput(2500, 0, LifecycleEnabled, "true", "true", "enabled")
MarkerExample == MarkerInput(1, 1, LifecycleEnabled, "true", "true", "enabled")
IncompleteStaleListing == [StaleExample EXCEPT !.version_listing_complete = FALSE]
IncompleteMarkerListing == [MarkerExample EXCEPT !.version_listing_complete = FALSE]
ObjectLockMarker == [MarkerExample EXCEPT !.protection = "object-lock-enabled"]
LegalHoldMarker == [MarkerExample EXCEPT !.protection = "legal-hold-active"]
RestoreMarker == [MarkerExample EXCEPT !.protection = "restore-in-progress"]
MissingQualifiedMarkerCount == MarkerInput(2500, Missing, LifecycleEnabled, "true", "true", "enabled")
NoQualifiedMarkers == MarkerInput(2500, 0, LifecycleEnabled, "true", "true", "enabled")
MissingMarkerCounts == MarkerInput(Missing, Missing, LifecycleEnabled, "true", "true", "enabled")
MissingCurrentStatus == MarkerInput(2500, 2500, LifecycleEnabled, LifecycleMissing, "true", "enabled")
MissingRemainingVersions == MarkerInput(2500, 2500, LifecycleEnabled, "true", LifecycleMissing, "enabled")
UnknownCurrentWithRemainingVersions == MarkerInput(2500, 2500, LifecycleEnabled, LifecycleMissing, "false", "enabled")
NotCurrentMarker == MarkerInput(2500, 2500, LifecycleEnabled, "false", "true", "enabled")
RemainingVersionsExist == MarkerInput(2500, 2500, LifecycleEnabled, "true", "false", "enabled")
MissingAge == StaleInput(100, 100, Missing, "enabled", "unprotected")
MissingGibNegativeAge == StaleInput(Missing, Missing, -1, "enabled", "unprotected")
NegativeAgeWithGib == StaleInput(100, 100, -1, "enabled", "unprotected")
MissingLifecycle == MarkerInput(2500, 2500, LifecycleMissing, "true", "true", "enabled")
DisabledLifecycle == MarkerInput(2500, 2500, LifecycleDisabled, "true", "true", "enabled")
MissingCleanupAction == [MarkerExample EXCEPT !.cleanup_action_enabled = LifecycleMissing]
DisabledCleanupAction == [MarkerExample EXCEPT !.cleanup_action_enabled = LifecycleDisabled]
SuspendedMarker == MarkerInput(2500, 2500, LifecycleEnabled, "true", "true", "suspended")
MissingMarkerCount == MarkerInput(Missing, Missing, LifecycleEnabled, "true", "true", "enabled")
InvalidMarkerCount == MarkerInput(-1, 0, LifecycleMissing, "true", "true", "enabled")
YoungStale == StaleInput(100, 100, 90, "enabled", "unprotected")
SuspendedExample == StaleInput(100, 100, 95, "suspended", "unprotected")
RestoreInProgress == StaleInput(100, 100, 95, "enabled", "restore-in-progress")
ObjectLockEnabled == StaleInput(100, 100, 95, "enabled", "object-lock-enabled")
LegalHoldActive == StaleInput(100, 100, 95, "enabled", "legal-hold-active")
BelowMinimumStale == StaleInput(100, 0, 95, "enabled", "unprotected")
MinimumStale == StaleInput(100, 1, 95, "enabled", "unprotected")
BelowMinimumQualifiedStale == StaleInput(100, 0, 95, "enabled", "unprotected")
BelowMinimumMarkers == MarkerInput(1, 0, LifecycleEnabled, "true", "true", "enabled")
MinimumMarkers == MarkerInput(1, 1, LifecycleEnabled, "true", "true", "enabled")
NoCurrentMarker == MarkerInput(2500, 2500, LifecycleEnabled, "false", "true", "enabled")
NoRemainingMarkerVersion == MarkerInput(2500, 2500, LifecycleEnabled, "true", "false", "enabled")
AllInputs == {StaleExample, MixedAgeStale, MarkerExample, MissingAge, MissingGibNegativeAge, NegativeAgeWithGib, MissingLifecycle,
              MissingMarkerCount, InvalidMarkerCount, DisabledLifecycle, SuspendedExample, BelowMinimumStale,
              MinimumStale, BelowMinimumMarkers, MinimumMarkers, SuspendedMarker,
              NoQualifiedMarkers, MissingQualifiedMarkerCount, MissingMarkerCounts,
              MissingCurrentStatus, MissingRemainingVersions, UnknownCurrentWithRemainingVersions,
              NotCurrentMarker, RemainingVersionsExist,
              NoCurrentMarker, NoRemainingMarkerVersion,
              IncompleteStaleListing, IncompleteMarkerListing,
              RestoreInProgress, ObjectLockEnabled, LegalHoldActive,
              ObjectLockMarker, LegalHoldMarker, RestoreMarker,
              MixedAgeBelowMinimumStale, MixedAgeQualifyingStale, MixedQualifiedMarkers,
              InsufficientQualifiedMarkers, BelowMinimumQualifiedStale,
              MissingCleanupAction, MissingLifecycle, DisabledCleanupAction}

Eligible(input) == input.versioning = "enabled" /\ input.protection = "unprotected"
ValidCheck(input) == input.check \in Checks
HasSignal(input) ==
    IF input.check = StaleRuleId
    THEN input.gib # Missing /\ input.age # Missing
    ELSE input.lifecycle_enabled = LifecycleEnabled \/ input.lifecycle_enabled = LifecycleDisabled
SignalIsOld(input) == IF input.check = StaleRuleId
    THEN input.age >= LookbackDays
    ELSE TRUE
PositiveEvidence(input) ==
    IF input.check = StaleRuleId
    THEN input.gib >= 0
        /\ input.qualified_gib >= 0
        /\ input.qualified_gib <= input.gib
        /\ input.age >= 0
    ELSE input.count >= 0
NegativeQuantity(value) == IF value = Missing THEN FALSE ELSE value < 0
MarkerQuantityInvalid(input) ==
    input.check = MarkerRuleId
        /\ (NegativeQuantity(input.count)
            \/ NegativeQuantity(input.qualified_count)
            \/ (input.qualified_count # Missing
                /\ input.count # Missing
                /\ input.qualified_count > input.count))
QualifiedExceedsTotal(input) ==
    IF input.gib = Missing \/ input.qualified_gib = Missing
    THEN FALSE
    ELSE input.qualified_gib > input.gib
StaleQuantityInvalid(input) ==
    input.check = StaleRuleId
        /\ (NegativeQuantity(input.age)
            \/ NegativeQuantity(input.gib)
            \/ NegativeQuantity(input.qualified_gib)
            \/ QualifiedExceedsTotal(input))
MeetsMinimumBillableQuantity(input) ==
    IF input.check = StaleRuleId
        THEN input.qualified_gib >= StaleMinimumBillableQuantity
    ELSE input.qualified_count >= MarkerMinimumBillableQuantity
MarkerCountInvalid(input) ==
    MarkerQuantityInvalid(input)
MarkerCleanupMissing(input) ==
    input.check = MarkerRuleId /\ input.cleanup_action_enabled = LifecycleMissing
MarkerCleanupRejected(input) ==
    input.check = MarkerRuleId /\ input.cleanup_action_enabled = LifecycleDisabled
MarkerCurrentMissing(input) ==
    input.check = MarkerRuleId /\ input.markers_current = LifecycleMissing
MarkerCurrentRejected(input) ==
    input.check = MarkerRuleId /\ input.markers_current = "false"
MarkerRemainingMissing(input) ==
    input.check = MarkerRuleId /\ input.no_remaining_versions = LifecycleMissing
MarkerRemainingRejected(input) ==
    input.check = MarkerRuleId /\ input.no_remaining_versions = "false"
MarkerStatusMissing(input) ==
    MarkerCurrentMissing(input) \/ MarkerRemainingMissing(input)

Classify(input) ==
    LET lifecycle_enabled == input.lifecycle_enabled
    IN IF ~ValidCheck(input) THEN "not-eligible"
    ELSE IF ~Eligible(input) THEN "not-eligible"
    ELSE IF input.version_listing_complete = FALSE THEN "not-assessed"
    ELSE IF input.check = StaleRuleId /\ StaleQuantityInvalid(input) THEN "not-assessed"
    ELSE IF input.check = StaleRuleId /\ input.age = Missing THEN "not-assessed"
    ELSE IF input.check = StaleRuleId /\ input.gib = Missing THEN "not-assessed"
    ELSE IF input.check = MarkerRuleId /\ MarkerCountInvalid(input) THEN "not-assessed"
    ELSE IF input.check = MarkerRuleId /\ (input.count = Missing \/ input.qualified_count = Missing) THEN "not-assessed"
    ELSE IF input.check = MarkerRuleId /\ lifecycle_enabled = LifecycleMissing THEN "not-assessed"
    ELSE IF input.check = MarkerRuleId /\ lifecycle_enabled = LifecycleDisabled THEN "not-eligible"
    ELSE IF MarkerCleanupMissing(input) THEN "not-assessed"
    ELSE IF MarkerCleanupRejected(input) THEN "not-eligible"
    ELSE IF input.check = MarkerRuleId /\ (input.count = 0 \/ input.qualified_count < MarkerMinimumBillableQuantity) THEN "not-eligible"
    ELSE IF MarkerCurrentMissing(input) THEN "not-assessed"
    ELSE IF MarkerCurrentRejected(input) THEN "not-eligible"
    ELSE IF MarkerRemainingMissing(input) THEN "not-assessed"
    ELSE IF MarkerRemainingRejected(input) THEN "not-eligible"
    ELSE IF ~HasSignal(input) THEN "not-assessed"
    ELSE IF input.check = StaleRuleId /\ input.gib = Missing THEN "not-assessed"
    ELSE IF input.check = StaleRuleId /\ input.qualified_gib = Missing THEN "not-assessed"
    ELSE IF ~PositiveEvidence(input) THEN "not-assessed"
    ELSE IF input.check = StaleRuleId /\ input.qualified_gib < StaleMinimumBillableQuantity THEN "not-eligible"
    ELSE IF input.check = MarkerRuleId /\ input.qualified_count < MarkerMinimumBillableQuantity THEN "not-eligible"
    ELSE IF ~MeetsMinimumBillableQuantity(input) THEN "not-eligible"
    ELSE IF ~SignalIsOld(input) THEN "not-eligible"
    ELSE IF ~S3PriceResolved THEN "not-assessed"
    ELSE "not-assessed"

Savings(input) == NoPrice
UnpricedReason(input) ==
    IF Classify(input) = "not-eligible" THEN "NotEligible"
    ELSE IF input.version_listing_complete = FALSE THEN "IncompleteVersionListing"
    ELSE IF input.check = StaleRuleId /\ StaleQuantityInvalid(input) THEN "InvalidQuantity"
    ELSE IF input.check = StaleRuleId /\ input.age = Missing THEN "MissingNoncurrentAge"
    ELSE IF input.check = StaleRuleId /\ input.gib = Missing
        THEN "MissingNoncurrentGib"
    ELSE IF input.check = MarkerRuleId /\ MarkerCountInvalid(input) THEN "InvalidQuantity"
    ELSE IF input.check = MarkerRuleId /\ (input.count = Missing \/ input.qualified_count = Missing) THEN "MissingMarkerCount"
    ELSE IF input.check = MarkerRuleId /\ input.lifecycle_enabled = LifecycleMissing THEN "MissingMarkerLifecycle"
    ELSE IF MarkerCleanupMissing(input) THEN "MissingMarkerCleanupAction"
    ELSE IF MarkerCurrentMissing(input) THEN "MissingMarkerCurrentStatus"
    ELSE IF MarkerCurrentRejected(input) THEN "NotEligible"
    ELSE IF MarkerRemainingMissing(input) THEN "MissingRemainingObjectVersions"
    ELSE IF MarkerRemainingRejected(input) THEN "NotEligible"
    ELSE IF ~HasSignal(input) THEN "MissingEvidence"
    ELSE IF input.check = StaleRuleId /\ input.qualified_gib = Missing
        THEN "MissingAgeQualifiedNoncurrentGib"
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
NoResult ==
    [id |-> "none", classification |-> "none", savings |-> NoPrice,
     unpriced_reason |-> "none", amount_basis |-> "absent",
     currency |-> "unresolved", authority |-> "unresolved",
     pricing_source |-> "unresolved", scope |-> "unresolved",
     unit |-> "unresolved", threshold |-> "unresolved",
     remediation_policy |-> "none", remediation |-> "none",
     unit_authority |-> "unresolved", source |-> "none",
     effective_date |-> "unresolved", evidence |-> "none"]

Calls ==
    CASE Scenario = "happy" -> <<StaleExample>>
      [] Scenario = "failure" -> <<MarkerExample, MissingCurrentStatus, MarkerExample, MissingRemainingVersions, MarkerExample, MissingCurrentStatus>>
      [] Scenario = "edge" -> <<MinimumMarkers, BelowMinimumMarkers, MissingLifecycle, MissingCleanupAction, DisabledCleanupAction, MarkerExample, NotCurrentMarker, RemainingVersionsExist>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, consumer_status, history, publication
vars == <<phase, call, public_result, consumer_result, consumer_status, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ consumer_status = "none"
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
            /\ consumer_result' = (IF result.classification = "not-eligible"
                THEN NoResult
                ELSE result)
            /\ consumer_status' = (IF result.classification = "not-eligible"
                THEN "rejected"
                    ELSE IF (Calls[call].check = MarkerRuleId
                          /\ (MarkerStatusMissing(Calls[call])
                              \/ Calls[call].count = Missing
                              \/ Calls[call].qualified_count = Missing
                              \/ Calls[call].lifecycle_enabled = LifecycleMissing
                              \/ Calls[call].cleanup_action_enabled = LifecycleMissing))
                    THEN "unknown"
                    ELSE "matched")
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
    /\ consumer_status \in {"none", "matched", "rejected", "unknown"}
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
    /\ Classify(RestoreInProgress) = "not-eligible"
    /\ Classify(ObjectLockEnabled) = "not-eligible"
    /\ Classify(LegalHoldActive) = "not-eligible"
    /\ Classify(ObjectLockMarker) = "not-eligible"
    /\ Classify(LegalHoldMarker) = "not-eligible"
    /\ Classify(RestoreMarker) = "not-eligible"
    /\ Classify(StaleExample) # "not-eligible"
    /\ Classify(MarkerExample) # "not-eligible"
    /\ Classify(IncompleteStaleListing) = "not-assessed"
    /\ Classify(IncompleteMarkerListing) = "not-assessed"
    /\ UnpricedReason(IncompleteStaleListing) = "IncompleteVersionListing"
    /\ UnpricedReason(IncompleteMarkerListing) = "IncompleteVersionListing"
    /\ Classify(MinimumStale) # "not-eligible"
    /\ Classify(MinimumMarkers) # "not-eligible"
    /\ Classify(BelowMinimumStale) = "not-eligible"
    /\ Classify(BelowMinimumMarkers) = "not-eligible"

AssessmentReasonsAreExplicit ==
    /\ UnpricedReason(StaleExample) = "MissingStaleRate"
    /\ UnpricedReason(MarkerExample) = "MissingMarkerRate"
    /\ Classify(MixedQualifiedMarkers) = "not-assessed"
    /\ UnpricedReason(MixedQualifiedMarkers) = "MissingMarkerRate"
    /\ MixedQualifiedMarkers.qualified_count = 1
    /\ Classify(InsufficientQualifiedMarkers) = "not-eligible"
    /\ UnpricedReason(InsufficientQualifiedMarkers) = "NotEligible"
    /\ InsufficientQualifiedMarkers.count = 2500
    /\ InsufficientQualifiedMarkers.qualified_count = 0
    /\ Classify(MinimumMarkers) = "not-assessed"
    /\ UnpricedReason(MinimumMarkers) = "MissingMarkerRate"
    /\ MinimumMarkers.count = 1
    /\ MinimumMarkers.qualified_count = 1
    /\ Classify(MissingQualifiedMarkerCount) = "not-assessed"
    /\ Classify(MissingLifecycle) = "not-assessed"
    /\ Classify(DisabledLifecycle) = "not-eligible"
    /\ Classify(MissingCleanupAction) = "not-assessed"
    /\ UnpricedReason(MissingCleanupAction) = "MissingMarkerCleanupAction"
    /\ Classify(DisabledCleanupAction) = "not-eligible"
    /\ UnpricedReason(DisabledCleanupAction) = "NotEligible"
    /\ UnpricedReason(MissingQualifiedMarkerCount) = "MissingMarkerCount"
    /\ Classify(NoQualifiedMarkers) = "not-eligible"
    /\ UnpricedReason(NoQualifiedMarkers) = "NotEligible"
    /\ Classify(MissingMarkerCounts) = "not-assessed"
    /\ UnpricedReason(MissingMarkerCounts) = "MissingMarkerCount"
    /\ UnpricedReason(MissingAge) = "MissingNoncurrentAge"
    /\ UnpricedReason(MissingGibNegativeAge) = "InvalidQuantity"
    /\ Classify(MissingGibNegativeAge) = "not-assessed"
    /\ UnpricedReason(NegativeAgeWithGib) = "InvalidQuantity"
    /\ Classify(NegativeAgeWithGib) = "not-assessed"
    /\ UnpricedReason(MissingLifecycle) = "MissingMarkerLifecycle"
    /\ Classify(MissingCurrentStatus) = "not-assessed"
    /\ UnpricedReason(MissingCurrentStatus) = "MissingMarkerCurrentStatus"
    /\ Classify(NoCurrentMarker) = "not-eligible"
    /\ Result(NoCurrentMarker).id = MarkerRuleId
    /\ Result(NoCurrentMarker).evidence.markers_current = "false"
    /\ Classify(NoRemainingMarkerVersion) = "not-eligible"
    /\ Result(NoRemainingMarkerVersion).id = MarkerRuleId
    /\ Classify(UnknownCurrentWithRemainingVersions) = "not-assessed"
    /\ UnpricedReason(UnknownCurrentWithRemainingVersions) = "MissingMarkerCurrentStatus"
    /\ Result(NoRemainingMarkerVersion).evidence.no_remaining_versions = "false"

    /\ Classify(MissingRemainingVersions) = "not-assessed"
    /\ UnpricedReason(MissingRemainingVersions) = "MissingRemainingObjectVersions"
    /\ Classify(NotCurrentMarker) = "not-eligible"
    /\ Classify(RemainingVersionsExist) = "not-eligible"
    /\ Classify(NoCurrentMarker) = "not-eligible"
    /\ Classify(NoRemainingMarkerVersion) = "not-eligible"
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
    /\ UnpricedReason(MinimumStale) = "MissingStaleRate"
    /\ Classify(MixedAgeStale) = "not-assessed"
    /\ UnpricedReason(MixedAgeStale) = "MissingAgeQualifiedNoncurrentGib"
    /\ Classify(MixedAgeBelowMinimumStale) = "not-eligible"
    /\ Classify(BelowMinimumQualifiedStale) = "not-eligible"
    /\ Classify(MixedAgeQualifyingStale) = "not-assessed"
    /\ UnpricedReason(MixedAgeQualifyingStale) = "MissingStaleRate"
    /\ UnpricedReason(BelowMinimumQualifiedStale) = "NotEligible"
    /\ Classify(BelowMinimumMarkers) = "not-eligible"
    /\ Classify(MinimumMarkers) = "not-assessed"
    /\ Classify(RestoreInProgress) = "not-eligible"
    /\ Classify(InsufficientQualifiedMarkers) = "not-eligible"
    /\ Classify(MixedQualifiedMarkers) = "not-assessed"
    /\ StalePriceUnitAuthority = "unresolved: catalog unit not established"
    /\ MarkerPriceUnitAuthority = "unresolved: catalog unit not established"
    /\ StalePriceAuthority = "unresolved: no integrated S3 catalog resolver"
    /\ MarkerPriceAuthority = "unresolved: no integrated S3 catalog resolver"
    /\ StaleCurrency = "unresolved" /\ MarkerCurrency = "unresolved"
    /\ StaleEffectiveDate = "unresolved" /\ MarkerEffectiveDate = "unresolved"
    /\ StalePriceScope # "" /\ MarkerPriceScope # ""

PolicyDimensionsAreDistinct ==
    /\ StaleRuleId # MarkerRuleId
    /\ LookbackDays = 91
    /\ MarkerLifecycleEnabled = LifecycleEnabled
    /\ StaleMinimumBillableQuantity = 1
    /\ MarkerMinimumBillableQuantity = 1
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
    /\ Result(MarkerExample).evidence.count = 1
    /\ Result(MarkerExample).unit = MarkerPriceUnit
    /\ Result(MarkerExample).source = MarkerAWSApiSources
    /\ Result(MarkerExample).unit_authority = MarkerPriceUnitAuthority
    /\ Result(MarkerExample).effective_date = "unresolved"
    /\ Result(MarkerExample).authority = MarkerPriceAuthority
    /\ Result(MarkerExample).pricing_source = MarkerPriceSource
    /\ Result(MarkerExample).scope = MarkerPriceScope
    /\ Result(MarkerExample).currency = MarkerCurrency
    /\ Result(MixedAgeStale).evidence.gib = 100
    /\ Result(MixedAgeStale).evidence.qualified_gib = Missing
    /\ Result(MixedAgeStale).evidence.age = 95
    /\ Classify(MixedAgeQualifyingStale) = "not-assessed"
    /\ UnpricedReason(MixedAgeQualifyingStale) = "MissingStaleRate"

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
    /\ IF public_result = NoResult
          THEN /\ consumer_result = NoResult
               /\ consumer_status = "none"
          ELSE IF public_result.classification = "not-eligible"
              THEN /\ consumer_result = NoResult
                   /\ consumer_status = "rejected"
          ELSE IF (public_result.evidence.check = MarkerRuleId
                   /\ (MarkerStatusMissing(public_result.evidence)
                       \/ public_result.evidence.count = Missing
                       \/ public_result.evidence.qualified_count = Missing
                        \/ public_result.evidence.lifecycle_enabled = LifecycleMissing
                        \/ public_result.evidence.cleanup_action_enabled = LifecycleMissing))
              THEN /\ consumer_result = public_result
                   /\ consumer_status = "unknown"
              ELSE /\ consumer_result = public_result
                   /\ consumer_status = "matched"
    /\ publication = <<>>
    /\ (consumer_status = "rejected" => consumer_result = NoResult)
    /\ (consumer_status = "rejected" => publication = <<>>)
    /\ (consumer_status = "unknown" => consumer_result = public_result)
    /\ (consumer_status = "unknown" => publication = <<>>)
    /\ (Scenario = "edge" /\ phase = "done" => consumer_status = "rejected")
    /\ (Scenario = "failure" /\ phase = "done" => consumer_status = "unknown")

ConsumerUnknownPreservesCurrentFinding ==
    /\ (consumer_status = "unknown" => Len(history) >= 2)
    /\ (consumer_status = "unknown" => consumer_result = public_result)
    /\ (consumer_status = "unknown" => consumer_result = history[Len(history)])
    /\ (consumer_status = "unknown" => consumer_result.classification = "not-assessed")
    /\ (consumer_status = "unknown" => consumer_result.savings = NoPrice)
    /\ (consumer_status = "unknown" => publication = <<>>)
    /\ (IF consumer_status = "unknown" /\ Scenario = "failure"
        THEN history[Len(history)].classification = "not-assessed"
             /\ history[Len(history)].unpriced_reason \in {
                 "MissingMarkerCurrentStatus", "MissingRemainingObjectVersions"}
             /\ history[Len(history) - 1].classification = "not-assessed"
             /\ history[Len(history) - 1].unpriced_reason = "MissingMarkerRate"
        ELSE TRUE)

ConsumerRejectReflectsLatestEvidence ==
    /\ (consumer_status = "rejected" => Len(history) > 0)
    /\ (consumer_status = "rejected" => history[Len(history)].classification = "not-eligible")
    /\ (IF consumer_status = "rejected" /\ Scenario = "edge" /\ phase = "done"
        THEN history[Len(history) - 1].classification = "not-eligible"
             /\ history[Len(history) - 2].classification = "not-assessed"
             /\ history[Len(history) - 2].unpriced_reason = "MissingMarkerRate"
             /\ history[Len(history) - 3].classification = "not-eligible"
        ELSE TRUE)
    /\ (consumer_status = "rejected" => consumer_result = NoResult)
    /\ (consumer_status = "rejected" => publication = <<>>)
    /\ (IF consumer_status = "rejected" /\ Scenario = "failure" /\ phase = "done"
        THEN history[Len(history) - 1].classification = "not-assessed"
        ELSE TRUE)

ConsumerRejectClearsPrior ==
    /\ (consumer_status = "rejected" => consumer_result = NoResult)

HappyWitness ==
    IF phase = "done" THEN
        /\ Scenario = "happy"
        /\ Len(history) = 1
        /\ history[1] = Result(StaleExample)
        /\ history[1].id = StaleRuleId
        /\ history[1].classification = "not-assessed"
        /\ history[1].unpriced_reason = "MissingStaleRate"
        /\ history[1].evidence.gib = 100
        /\ history[1].savings = NoPrice
        /\ publication = <<>>
    ELSE TRUE
FailureWitness ==
    IF phase = "done" THEN
        /\ Scenario = "failure"
        /\ Len(history) = 6
        /\ history[1] = Result(MarkerExample)
        /\ history[1].classification = "not-assessed"
        /\ history[1].id = MarkerRuleId
        /\ history[1].unpriced_reason = "MissingMarkerRate"
        /\ history[1].evidence.count = 1
        /\ history[1].evidence.qualified_count = 1
        /\ history[1].evidence.lifecycle_enabled = LifecycleEnabled
        /\ history[1].evidence.markers_current = "true"
        /\ history[1].evidence.no_remaining_versions = "true"
        /\ history[1].savings = NoPrice
        /\ history[2] = Result(MissingCurrentStatus)
        /\ history[2].classification = "not-assessed"
        /\ history[2].id = MarkerRuleId
        /\ history[2].unpriced_reason = "MissingMarkerCurrentStatus"
        /\ history[3] = Result(MarkerExample)
        /\ history[3].classification = "not-assessed"
        /\ history[3].id = MarkerRuleId
        /\ history[3].unpriced_reason = "MissingMarkerRate"
        /\ history[3].evidence.count = 1
        /\ history[3].evidence.qualified_count = 1
        /\ history[3].evidence.lifecycle_enabled = LifecycleEnabled
        /\ history[3].evidence.markers_current = "true"
        /\ history[3].evidence.no_remaining_versions = "true"
        /\ history[3].savings = NoPrice
        /\ history[4] = Result(MissingRemainingVersions)
        /\ history[4].classification = "not-assessed"
        /\ history[4].id = MarkerRuleId
        /\ history[4].unpriced_reason = "MissingRemainingObjectVersions"
        /\ history[5] = Result(MarkerExample)
        /\ history[5].classification = "not-assessed"
        /\ history[5].id = MarkerRuleId
        /\ history[5].unpriced_reason = "MissingMarkerRate"
        /\ history[5].evidence.count = 1
        /\ history[5].evidence.qualified_count = 1
        /\ history[5].evidence.lifecycle_enabled = LifecycleEnabled
        /\ history[5].evidence.markers_current = "true"
        /\ history[5].evidence.no_remaining_versions = "true"
        /\ history[5].savings = NoPrice
        /\ history[6] = Result(MissingCurrentStatus)
        /\ history[6].classification = "not-assessed"
        /\ history[6].id = MarkerRuleId
        /\ history[6].unpriced_reason = "MissingMarkerCurrentStatus"
        /\ history[6].evidence.markers_current = LifecycleMissing
        /\ history[6].evidence.no_remaining_versions = "true"
        /\ history[6].savings = NoPrice
        /\ consumer_result = Result(MissingCurrentStatus)
        /\ consumer_status = "unknown"
        /\ publication = <<>>
    ELSE TRUE
EdgeWitness ==
    IF phase = "done" THEN
        /\ Scenario = "edge"
        /\ Len(history) = 8
        /\ history[1] = Result(MinimumMarkers)
        /\ history[1].classification = "not-assessed"
        /\ history[1].id = MarkerRuleId
        /\ history[1].unpriced_reason = "MissingMarkerRate"
        /\ history[1].evidence.count = 1
        /\ history[1].evidence.qualified_count = 1
        /\ history[1].savings = NoPrice
        /\ history[2] = Result(BelowMinimumMarkers)
        /\ history[2].classification = "not-eligible"
        /\ history[2].id = MarkerRuleId
        /\ history[2].unpriced_reason = "NotEligible"
        /\ history[2].evidence.count = 1
        /\ history[2].evidence.qualified_count = 0
        /\ history[2].savings = NoPrice
        /\ history[3] = Result(MissingLifecycle)
        /\ history[3].classification = "not-assessed"
        /\ history[3].id = MarkerRuleId
        /\ history[3].unpriced_reason = "MissingMarkerLifecycle"
        /\ history[3].evidence.lifecycle_enabled = LifecycleMissing
        /\ history[3].savings = NoPrice
        /\ history[4] = Result(MissingCleanupAction)
        /\ history[4].classification = "not-assessed"
        /\ history[4].id = MarkerRuleId
        /\ history[4].unpriced_reason = "MissingMarkerCleanupAction"
        /\ history[4].evidence.cleanup_action_enabled = LifecycleMissing
        /\ history[4].savings = NoPrice
        /\ history[5] = Result(DisabledCleanupAction)
        /\ history[5].classification = "not-eligible"
        /\ history[5].id = MarkerRuleId
        /\ history[5].unpriced_reason = "NotEligible"
        /\ history[5].evidence.cleanup_action_enabled = LifecycleDisabled
        /\ history[5].savings = NoPrice
        /\ history[6] = Result(MarkerExample)
        /\ history[6].classification = "not-assessed"
        /\ history[6].id = MarkerRuleId
        /\ history[6].unpriced_reason = "MissingMarkerRate"
        /\ history[6].savings = NoPrice
        /\ history[7] = Result(NotCurrentMarker)
        /\ history[7].classification = "not-eligible"
        /\ history[7].id = MarkerRuleId
        /\ history[7].unpriced_reason = "NotEligible"
        /\ history[7].evidence.markers_current = "false"
        /\ history[7].evidence.no_remaining_versions = "true"
        /\ history[7].savings = NoPrice
        /\ history[8] = Result(RemainingVersionsExist)
        /\ history[8].classification = "not-eligible"
        /\ history[8].id = MarkerRuleId
        /\ history[8].unpriced_reason = "NotEligible"
        /\ history[8].evidence.no_remaining_versions = "false"
        /\ history[8].savings = NoPrice
        /\ consumer_result = NoResult
        /\ consumer_status = "rejected"
        /\ publication = <<>>
    ELSE TRUE

EdgeRecoveryWitness == EdgeWitness

ReachedHappy == HappyWitness
NotReachedHappy == IF phase = "done" THEN ~HappyWitness ELSE TRUE
ReachedFailure == FailureWitness
NotReachedFailure == IF phase = "done" THEN ~FailureWitness ELSE TRUE
ReachedEdge == EdgeWitness
NotReachedEdge == IF phase = "done" THEN ~EdgeWitness ELSE TRUE

====
