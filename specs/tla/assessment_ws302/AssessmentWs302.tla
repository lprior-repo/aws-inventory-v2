---- MODULE AssessmentWs302 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

StaleRuleId == "ws302.stale_noncurrent_versions"
MarkerRuleId == "ws302.expired_delete_markers"
Checks == {StaleRuleId, MarkerRuleId}
VersioningStates == {"enabled", "suspended", "unversioned"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1

LookbackDays == 90
MarkerLookbackDays == 30
StaleThresholdCents == 400
MarkerThresholdCents == 50
StalePriceUnit == "whole-GiB-month"
MarkerPriceUnit == "whole-thousand-markers-month"
StalePriceUnitAuthority == "unresolved: catalog unit not established"
MarkerPriceUnitAuthority == "unresolved: catalog unit not established"
StaleAWSSource == "s3:ListObjectVersions"
MarkerAWSApiSources == "s3:ListObjectVersions+s3:GetLifecycleConfiguration"
StaleEffectiveDate == "unavailable"
MarkerEffectiveDate == "unavailable"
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
MissingWindow == MarkerInput(2500, 40, Missing, "enabled")
SuspendedExample == StaleInput(100, 95, "suspended", "unprotected")
YoungStale == StaleInput(100, 89, "enabled", "unprotected")
YoungMarker == MarkerInput(5000, 29, 30, "enabled")
WindowOldButPolicyYoung == MarkerInput(5000, 29, 10, "enabled")
AllInputs == {StaleExample, MarkerExample, MissingAge, MissingWindow,
              SuspendedExample, YoungStale, YoungMarker, WindowOldButPolicyYoung}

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
PositiveEvidence(input) ==
    IF input.check = StaleRuleId
    THEN input.gib >= 0 /\ input.age >= 0
    ELSE input.count >= 0 /\ input.marker_age >= 0 /\ input.window >= 0

Classify(input) ==
    IF ~ValidCheck(input) THEN "not-eligible"
    ELSE IF ~Eligible(input) THEN "not-eligible"
    ELSE IF ~HasSignal(input) \/ ~PositiveEvidence(input) THEN "not-assessed"
    ELSE IF ~SignalIsOld(input) THEN "below-threshold"
    ELSE IF ~S3PriceResolved THEN "not-assessed"
    ELSE "not-assessed"

(* Savings are absent, not a known zero, unless an authoritative complete
   quote supports an explicit unpriced threshold result. Hygiene cannot price. *)
Savings(input) == IF Classify(input) = "priced" THEN input.amount ELSE NoPrice
Result(input) ==
    [id |-> input.check, classification |-> Classify(input), savings |-> Savings(input),
     amount_basis |-> IF Savings(input) = NoPrice THEN "absent" ELSE "gross",
     currency |-> IF input.check = StaleRuleId THEN StaleCurrency ELSE MarkerCurrency,
     authority |-> IF input.check = StaleRuleId THEN StalePriceAuthority ELSE MarkerPriceAuthority,
     pricing_source |-> IF input.check = StaleRuleId THEN StalePriceSource ELSE MarkerPriceSource,
     scope |-> IF input.check = StaleRuleId THEN StalePriceScope ELSE MarkerPriceScope,
     unit |-> IF input.check = StaleRuleId THEN StalePriceUnit ELSE MarkerPriceUnit,
     unit_authority |-> IF input.check = StaleRuleId THEN StalePriceUnitAuthority ELSE MarkerPriceUnitAuthority,
     source |-> IF input.check = StaleRuleId THEN StaleAWSSource ELSE MarkerAWSApiSources,
     effective_date |-> IF input.check = StaleRuleId THEN StaleEffectiveDate ELSE MarkerEffectiveDate,
     evidence |-> input]
NoResult == Result(SuspendedExample)

Calls ==
    CASE Scenario = "happy" -> <<StaleExample>>
      [] Scenario = "failure" -> <<StaleExample, MissingAge, StaleExample>>
      [] Scenario = "edge" -> <<MarkerExample, SuspendedExample>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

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
         (Eligible(input) <=> Classify(input) # "not-eligible")

MissingEvidenceNotAssessed ==
    /\ Classify(MissingAge) = "not-assessed"
    /\ Classify(MissingWindow) = "not-assessed"
    /\ Classify(StaleExample) = "not-assessed"
    /\ Classify(MarkerExample) = "not-assessed"
    /\ Classify(YoungStale) = "below-threshold"
    /\ Classify(YoungMarker) = "below-threshold"
    /\ Classify(WindowOldButPolicyYoung) = "below-threshold"
    /\ StalePriceUnitAuthority = "unresolved: catalog unit not established"
    /\ MarkerPriceUnitAuthority = "unresolved: catalog unit not established"
    /\ StalePriceAuthority = "unresolved: no integrated S3 catalog resolver"
    /\ MarkerPriceAuthority = "unresolved: no integrated S3 catalog resolver"
    /\ StaleCurrency = "unresolved" /\ MarkerCurrency = "unresolved"
    /\ StaleEffectiveDate = "unavailable" /\ MarkerEffectiveDate = "unavailable"
    /\ StalePriceScope # "" /\ MarkerPriceScope # ""

PolicyDimensionsAreDistinct ==
    /\ StaleRuleId # MarkerRuleId
    /\ LookbackDays = 90
    /\ MarkerLookbackDays = 30
    /\ StaleThresholdCents = 400
    /\ MarkerThresholdCents = 50
    /\ StalePriceUnit # MarkerPriceUnit
    /\ StaleAWSSource # MarkerAWSApiSources

NoUnverifiedSavings ==
    /\ \A input \in AllInputs : Savings(input) = NoPrice
    /\ publication = <<>>
    /\ \A input \in AllInputs : Classify(input) # "priced"
    /\ \A input \in AllInputs : Result(input).amount_basis = "absent"
    /\ \A input \in AllInputs : Result(input).currency = "unresolved"
    /\ \A input \in AllInputs : Result(input).authority = "unresolved: no integrated S3 catalog resolver"
    /\ \A input \in AllInputs : Result(input).pricing_source # ""
    /\ \A input \in AllInputs : Result(input).scope # ""

DistinctPolicyEvidence ==
    /\ Result(StaleExample).id = StaleRuleId
    /\ Result(StaleExample).evidence.gib = 100
    /\ Result(StaleExample).unit = StalePriceUnit
    /\ Result(StaleExample).source = StaleAWSSource
    /\ Result(StaleExample).unit_authority = StalePriceUnitAuthority
    /\ Result(StaleExample).effective_date = "unavailable"
    /\ Result(StaleExample).authority = StalePriceAuthority
    /\ Result(StaleExample).pricing_source = StalePriceSource
    /\ Result(StaleExample).scope = StalePriceScope
    /\ Result(StaleExample).currency = StaleCurrency
    /\ Result(MarkerExample).id = MarkerRuleId
    /\ Result(MarkerExample).evidence.count = 2500
    /\ Result(MarkerExample).unit = MarkerPriceUnit
    /\ Result(MarkerExample).source = MarkerAWSApiSources
    /\ Result(MarkerExample).unit_authority = MarkerPriceUnitAuthority
    /\ Result(MarkerExample).effective_date = "unavailable"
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
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = NoPrice
    /\ publication = <<>>
FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result(StaleExample)
    /\ history[1].classification = "not-assessed"
    /\ history[2] = Result(MissingAge)
    /\ history[2].classification = "not-assessed"
    /\ history[3] = Result(StaleExample)
    /\ history[3].classification = "not-assessed"
    /\ history[3] = history[1]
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
