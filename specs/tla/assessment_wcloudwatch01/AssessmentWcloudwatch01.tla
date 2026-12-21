---- MODULE AssessmentWcloudwatch01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "authority", "infinite-recovery"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcloudwatch01"
ConsumerID == "aws-inventory-v2-aitssavings"

Checks == {"wcloudwatch01.infinite_log_retention", "wcloudwatch01.stale_billed_storage"}
ResourceKinds == {"log-group", "log-stream"}
MissingRate == -1
MissingObservation == -1
RateDomain == {MissingRate, 300_000_000, 20_000_000_000, 30_000_000_000, 70_000_000_000}
IndefiniteRetention == -2

StaleAfterDays == 90
RetainFlagThreshold == 100
StaleFlagThreshold == 100
RecommendedRetentionDays == 365

LogGroup(retention, days_ago, gib) ==
    [kind |-> "log-group", retention |-> retention, days_ago |-> days_ago,
     gib |-> gib, period |-> "current", region |-> "us-east-1", locked |-> FALSE]
LockedLogGroup(retention, days_ago, gib) ==
    [LogGroup(retention, days_ago, gib) EXCEPT !.locked = TRUE]
LogStream(gib) ==
    [kind |-> "log-stream", retention |-> IndefiniteRetention, days_ago |-> 0,
     gib |-> gib, period |-> "current", region |-> "us-east-1", locked |-> FALSE]

Rates(rate, period, region) ==
     [storage |-> rate, quoted_rate |-> rate, period |-> period, region |-> region,
     partition |-> "aws", currency |-> "USD", unit |-> "GB-Mo",
     sku |-> "CW-LOG-STORAGE",
     dimension |-> "CW-LOG-STORAGE.ONDEMAND.GBMONTH", indexed |-> TRUE]
FullRates == Rates(20_000_000_000, "current", "us-east-1")
NoRates == Rates(MissingRate, "current", "us-east-1")
OldPeriodRates == Rates(20_000_000_000, "previous", "us-east-1")
WrongRegionRates == Rates(20_000_000_000, "current", "us-west-2")
FractionalRates == Rates(300_000_000, "current", "us-east-1")
WrongPartitionRates == [FullRates EXCEPT !.partition = "aws-us-gov"]
WrongCurrencyRates == [FullRates EXCEPT !.currency = "EUR"]
WrongUnitRates == [FullRates EXCEPT !.unit = "GB"]
WrongSkuRates == [FullRates EXCEPT !.sku = "other-sku"]
WrongDimensionRates == [FullRates EXCEPT !.dimension = "other-dimension"]
UnindexedRates == [FullRates EXCEPT !.indexed = FALSE]
FabricatedRateRates == [FullRates EXCEPT !.storage = 300_000_000]

Policy ==
    [retain_threshold |-> RetainFlagThreshold,
     stale_threshold |-> StaleFlagThreshold,
     stale_after |-> StaleAfterDays,
     recommended |-> RecommendedRetentionDays]

Input(subject, check, ev, rates) ==
    [subject |-> subject, check |-> check, ev |-> ev, rates |-> rates,
     projection_period |-> ev.period, policy |-> Policy]
AuthorityInput(subject, check, ev, rates, projection_period) ==
    [subject |-> subject, check |-> check, ev |-> ev, rates |-> rates,
     projection_period |-> projection_period, policy |-> Policy]

InfPricedInput == Input("log-infinite", "wcloudwatch01.infinite_log_retention", LogGroup(IndefiniteRetention, 5, 100), FullRates)
InfLockedInput == Input("log-infinite-locked", "wcloudwatch01.infinite_log_retention", LockedLogGroup(IndefiniteRetention, 5, 100), FullRates)
StalePricedInput == Input("log-stale", "wcloudwatch01.stale_billed_storage", LogGroup(365, 200, 100), FullRates)
StaleLockedInput == Input("log-stale-locked", "wcloudwatch01.stale_billed_storage", LockedLogGroup(365, 200, 100), FullRates)
FractionalPricedInput == Input("log-fractional-priced", "wcloudwatch01.infinite_log_retention", LogGroup(IndefiniteRetention, 5, 3334), FractionalRates)
FractionalBelowInput == Input("log-fractional-below", "wcloudwatch01.infinite_log_retention", LogGroup(IndefiniteRetention, 5, 3333), FractionalRates)
InfNoRateInput == Input("log-infinite", "wcloudwatch01.infinite_log_retention", LogGroup(IndefiniteRetention, 5, 100), NoRates)
StaleRateInput == Input("log-stale", "wcloudwatch01.stale_billed_storage", LogGroup(365, 200, 100), OldPeriodRates)
WrongRegionInput == Input("log-stale", "wcloudwatch01.stale_billed_storage", LogGroup(365, 200, 100), WrongRegionRates)
WrongProjectionInput ==
    AuthorityInput("log-stale", "wcloudwatch01.stale_billed_storage",
        LogGroup(365, 200, 100), FullRates, "previous")
WrongPartitionInput == Input("log-stale", "wcloudwatch01.stale_billed_storage", LogGroup(365, 200, 100), WrongPartitionRates)
WrongCurrencyInput == Input("log-stale", "wcloudwatch01.stale_billed_storage", LogGroup(365, 200, 100), WrongCurrencyRates)
WrongUnitInput == Input("log-stale", "wcloudwatch01.stale_billed_storage", LogGroup(365, 200, 100), WrongUnitRates)
WrongSkuInput == Input("log-stale", "wcloudwatch01.stale_billed_storage", LogGroup(365, 200, 100), WrongSkuRates)
WrongDimensionInput == Input("log-stale", "wcloudwatch01.stale_billed_storage", LogGroup(365, 200, 100), WrongDimensionRates)
UnindexedInput == Input("log-stale", "wcloudwatch01.stale_billed_storage", LogGroup(365, 200, 100), UnindexedRates)
FabricatedRateInput == Input("log-stale", "wcloudwatch01.stale_billed_storage", LogGroup(365, 200, 100), FabricatedRateRates)
StaleMissingObservationInput == Input("log-missing-ingestion", "wcloudwatch01.stale_billed_storage", LogGroup(365, MissingObservation, 100), FullRates)
ActiveInput == Input("log-active", "wcloudwatch01.stale_billed_storage", LogGroup(365, 90, 100), FullRates)
BoundaryInput == Input("log-boundary", "wcloudwatch01.infinite_log_retention", LogGroup(IndefiniteRetention, 5, 50), FullRates)
BelowBoundaryInput == Input("log-below", "wcloudwatch01.infinite_log_retention", LogGroup(IndefiniteRetention, 5, 49), FullRates)
StreamInput == Input("log-stream", "wcloudwatch01.infinite_log_retention", LogStream(100), FullRates)
AllInputs == {InfPricedInput, InfLockedInput, StalePricedInput, StaleLockedInput, FractionalPricedInput,
               FractionalBelowInput, InfNoRateInput, StaleRateInput,
               WrongRegionInput, WrongProjectionInput, WrongPartitionInput, WrongCurrencyInput, WrongUnitInput,
               WrongSkuInput, WrongDimensionInput, UnindexedInput, FabricatedRateInput,
               StaleMissingObservationInput, ActiveInput, BoundaryInput, BelowBoundaryInput, StreamInput}

MonthlyCost(input) == input.ev.gib * input.rates.storage
Remediation(input) ==
    IF input.ev.locked THEN "none"
    ELSE IF input.check = "wcloudwatch01.infinite_log_retention" THEN "set-retention"
    ELSE "delete-stale-group"

InfiniteSignal(input) == input.ev.retention = IndefiniteRetention
StaleSignal(input) == input.ev.days_ago > Policy.stale_after
RatesPresent(input) == input.rates.storage # MissingRate
QuoteIsTypedCloudWatchStorage(input) ==
    /\ input.rates.partition = "aws"
    /\ input.rates.currency = "USD"
    /\ input.rates.unit = "GB-Mo"
    /\ input.rates.sku = "CW-LOG-STORAGE"
    /\ input.rates.dimension = "CW-LOG-STORAGE.ONDEMAND.GBMONTH"
    /\ input.rates.indexed
    /\ input.rates.quoted_rate = input.rates.storage
    /\ input.rates.quoted_rate >= 0

RateAuthorityMatches(input) ==
    /\ RatesPresent(input)
    /\ input.rates.period = input.ev.period
    /\ input.rates.region = input.ev.region
    /\ QuoteIsTypedCloudWatchStorage(input)

InputAuthorityRejected(input) == ~RateAuthorityMatches(input)

ThresholdAmount(check) ==
    IF check = "wcloudwatch01.infinite_log_retention"
    THEN RetainFlagThreshold
    ELSE StaleFlagThreshold

Classify(input) ==
    IF input.ev.kind # "log-group" \/ input.check \notin Checks
    THEN "not-eligible"
    ELSE IF input.check = "wcloudwatch01.infinite_log_retention"
         THEN IF ~InfiniteSignal(input)
              THEN "not-eligible"
              ELSE IF ~RatesPresent(input)
                   THEN "not-assessed"
                   ELSE IF input.rates.period # input.ev.period
                        THEN "not-assessed"
                        ELSE IF ~RateAuthorityMatches(input)
                             THEN "not-assessed"
                        ELSE IF input.ev.gib * input.rates.storage >= ThresholdAmount(input.check) * 10_000_000_000
                        THEN "priced"
                        ELSE "below-threshold"
         ELSE IF input.ev.days_ago = MissingObservation
              THEN "not-assessed"
              ELSE IF ~StaleSignal(input)
              THEN "not-eligible"
              ELSE IF ~RatesPresent(input)
                   THEN "not-assessed"
                   ELSE IF input.rates.period # input.ev.period
                        THEN "not-assessed"
                        ELSE IF ~RateAuthorityMatches(input)
                             THEN "not-assessed"
                        ELSE IF input.ev.gib * input.rates.storage >= ThresholdAmount(input.check) * 10_000_000_000
                        THEN "priced"
                        ELSE "below-threshold"

PricedSavings(input) ==
    IF Classify(input) = "priced" THEN input.ev.gib * input.rates.storage ELSE 0

Projection(input, requestedPeriod) ==
    [subject |-> input.subject,
     check |-> input.check,
     evidencePeriod |-> input.ev.period,
     evidence |-> input.ev,
     policy |-> input.policy,
     classification |-> Classify(input),
     remediation |-> IF input.ev.period = requestedPeriod /\ Classify(input) = "priced"
                      THEN Remediation(input) ELSE "none",
     outcome |-> IF input.ev.period # requestedPeriod
                  THEN "out-of-projection-period"
                  ELSE IF Classify(input) = "priced"
                       THEN "priced"
                       ELSE "unpriced",
     savings |-> IF input.ev.period = requestedPeriod
                    THEN PricedSavings(input) ELSE 0]

Result(input) ==
     [subject |-> input.subject,
      classification |-> Classify(input),
      savings |-> Projection(input, input.projection_period).savings,
      input |-> input,
      assessment |-> Projection(input, input.projection_period)]

ConsumerAssessment(input) ==
    LET classification == Classify(input)
        outcome == IF input.ev.period # input.projection_period
                   THEN "out-of-projection-period"
                   ELSE IF classification = "priced" THEN "priced" ELSE "unpriced"
    IN [subject |-> input.subject,
        check |-> input.check,
        evidencePeriod |-> input.ev.period,
        evidence |-> input.ev,
        policy |-> input.policy,
        classification |-> classification,
        remediation |-> IF input.ev.period = input.projection_period /\ classification = "priced"
                         THEN Remediation(input) ELSE "none",
        outcome |-> outcome,
        savings |-> IF outcome = "priced" THEN MonthlyCost(input) ELSE 0]
ConsumerResult(result) ==
    LET assessment == ConsumerAssessment(result.input)
    IN [subject |-> assessment.subject,
        classification |-> assessment.classification,
        savings |-> assessment.savings,
        input |-> result.input,
        assessment |-> assessment]

NoResultInput == Input("", "", LogStream(0), NoRates)
NoResult ==
    [subject |-> "",
     classification |-> "not-eligible",
     savings |-> 0,
     input |-> NoResultInput,
     assessment |-> Projection(NoResultInput, "current")]

Calls ==
    CASE Scenario = "happy" -> <<InfPricedInput, StalePricedInput>>
      [] Scenario = "failure" -> <<InfPricedInput, StaleRateInput, StalePricedInput>>
      [] Scenario = "edge" -> <<BoundaryInput, BelowBoundaryInput>>
      [] Scenario = "authority" -> <<InfNoRateInput, StaleRateInput, WrongRegionInput,
          WrongProjectionInput, WrongPartitionInput, WrongCurrencyInput, WrongUnitInput, WrongSkuInput,
          WrongDimensionInput, UnindexedInput, FabricatedRateInput, WrongProjectionInput, StalePricedInput>>
      [] Scenario = "infinite-recovery" -> <<InfPricedInput, InfNoRateInput, InfPricedInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, consumer_history, publication, publication_history
vars == <<phase, call, public_result, consumer_result, history, consumer_history, publication, publication_history>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ consumer_history = <<>>
    /\ publication = <<>>
    /\ publication_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ history' = Append(history, result)
          /\ publication' = <<>>
    /\ phase' = "consume"
    /\ call' = call
    /\ UNCHANGED <<consumer_result, consumer_history>>

Consume ==
    /\ phase = "consume"
    /\ call \in 1..CallLimit
    /\ consumer_result' = ConsumerResult(public_result)
    /\ consumer_history' = Append(consumer_history, consumer_result')
    /\ publication' = IF consumer_result'.assessment.outcome = "priced"
                          THEN <<consumer_result'.savings>> ELSE <<>>
    /\ publication_history' = Append(publication_history, publication')
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call
    /\ UNCHANGED <<public_result, history>>

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Consume \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "consume", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ consumer_history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ Len(consumer_history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..100_000_000_000_000} \cup {<<>>}
    /\ publication_history \in Seq({<<n>> : n \in 0..100_000_000_000_000} \cup {<<>>})
    /\ Len(publication_history) <= CallLimit

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.ev.kind \in ResourceKinds
         /\ input.ev.retention \in {IndefiniteRetention} \cup 0..1000
         /\ input.ev.days_ago \in {MissingObservation} \cup 0..1000
         /\ input.ev.gib \in 0..1000
         /\ input.ev.region = "us-east-1"
         /\ input.ev.locked \in BOOLEAN
         /\ input.rates.storage \in RateDomain
         /\ input.projection_period \in {"current", "previous"}
         /\ input.rates.quoted_rate \in RateDomain
         /\ input.rates.period \in {"current", "previous"}
         /\ (input.rates.quoted_rate = MissingRate \/ input.rates.quoted_rate >= 0)
         /\ input.rates.region \in {"us-east-1", "us-west-2"}
         /\ input.rates.partition \in {"aws", "aws-us-gov"}
         /\ input.rates.currency \in {"USD", "EUR"}
         /\ input.rates.unit \in {"GB-Mo", "GB"}
         /\ input.rates.sku \in {"CW-LOG-STORAGE", "other-sku"}
         /\ input.rates.dimension \in {"CW-LOG-STORAGE.ONDEMAND.GBMONTH", "other-dimension"}
         /\ input.rates.indexed \in BOOLEAN
         /\ input.policy = Policy
    /\ \A ev \in {LogGroup(IndefiniteRetention, 5, 100), LogGroup(365, 200, 100),
                  LogGroup(365, 90, 100), LogGroup(IndefiniteRetention, 5, 50),
                  LogGroup(IndefiniteRetention, 5, 49),
                  LogGroup(365, MissingObservation, 100), LockedLogGroup(IndefiniteRetention, 5, 100),
                  LockedLogGroup(365, 200, 100), LogStream(100)} :
         /\ ev.gib \in 0..1000

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Classify(input) # "not-eligible" => input.ev.kind = "log-group")
    /\ Classify(StreamInput) = "not-eligible"
    /\ Classify(ActiveInput) = "not-eligible"
    /\ Classify(Input("invalid-check-subject", "unknown-check", LogGroup(365, 200, 100), FullRates))
       = "not-eligible"
    /\ Classify(InfPricedInput) = "priced"
    /\ Classify(StalePricedInput) = "priced"

ThresholdEitherSide ==
    \A input \in AllInputs :
         (input.ev.kind = "log-group"
         /\ ((input.check = "wcloudwatch01.infinite_log_retention" => InfiniteSignal(input))
             /\ (input.check = "wcloudwatch01.stale_billed_storage" => StaleSignal(input)))
         /\ RatesPresent(input)
         /\ input.rates.period = input.ev.period
         /\ input.projection_period = input.ev.period
         /\ RateAuthorityMatches(input)) =>
            (Classify(input) = "priced" <=> input.ev.gib * input.rates.storage >=
                (IF input.check = "wcloudwatch01.infinite_log_retention"
                 THEN RetainFlagThreshold ELSE StaleFlagThreshold) * 10_000_000_000)
            /\ (Classify(input) = "below-threshold" <=> input.ev.gib * input.rates.storage <
                (IF input.check = "wcloudwatch01.infinite_log_retention"
                 THEN RetainFlagThreshold ELSE StaleFlagThreshold) * 10_000_000_000)
    /\ MonthlyCost(InfPricedInput) = 2_000_000_000_000
    /\ MonthlyCost(BoundaryInput) = 1_000_000_000_000
    /\ Classify(BoundaryInput) = "priced"
    /\ Classify(BelowBoundaryInput) = "below-threshold"

NoUnverifiedAuthoritySavings ==
    /\ \A input \in AllInputs :
         (InputAuthorityRejected(input)
          => Classify(input) = "not-assessed" /\ PricedSavings(input) = 0)
    /\ \A input \in AllInputs :
         input.projection_period # input.ev.period
         => Projection(input, input.projection_period).savings = 0

InfLockedInputGuidanceSuppressed ==
    /\ Classify(InfLockedInput) = "priced"
    /\ Result(InfLockedInput).assessment.savings = MonthlyCost(InfLockedInput)
    /\ Result(InfLockedInput).assessment.remediation = "none"

StaleLockedInputGuidanceSuppressed ==
    /\ Classify(StaleLockedInput) = "priced"
    /\ Result(StaleLockedInput).assessment.savings = MonthlyCost(StaleLockedInput)
    /\ Result(StaleLockedInput).assessment.remediation = "none"

LockedGuidanceSuppressed ==
    /\ Classify(InfLockedInput) = "priced"
    /\ Projection(InfLockedInput, "current").savings = MonthlyCost(InfLockedInput)
    /\ Projection(InfLockedInput, "current").remediation = "none"
    /\ Remediation(InfPricedInput) = "set-retention"
    /\ Projection(InfPricedInput, "current").remediation = "set-retention"
    /\ Classify(StaleLockedInput) = "priced"
    /\ Projection(StaleLockedInput, "current").savings = MonthlyCost(StaleLockedInput)
    /\ Projection(StaleLockedInput, "current").remediation = "none"
    /\ Classify(FractionalPricedInput) = "priced"
    /\ MonthlyCost(FractionalPricedInput) = 1_000_200_000_000
    /\ PricedSavings(FractionalPricedInput) = 1_000_200_000_000
    /\ Projection(FractionalPricedInput, "current").savings = 1_000_200_000_000
    /\ Projection(FractionalBelowInput, "current").savings = 0
    /\ Classify(FractionalBelowInput) = "below-threshold"
    /\ MonthlyCost(FractionalBelowInput) = 999_900_000_000
    /\ Projection(StalePricedInput, "current").remediation = "delete-stale-group"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(InfNoRateInput) = "not-assessed"
    /\ PricedSavings(InfNoRateInput) = 0
    /\ Classify(StaleRateInput) = "not-assessed"
    /\ PricedSavings(StaleRateInput) = 0
    /\ Classify(StaleMissingObservationInput) = "not-assessed"
    /\ PricedSavings(StaleMissingObservationInput) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = MonthlyCost(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "consume" => Len(history) = call)
    /\ (phase = "done" => Len(history) = call)
    /\ Len(consumer_history) = IF phase = "done" THEN call ELSE call - 1
    /\ Len(publication_history) = Len(consumer_history)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

SubjectBinding ==
    /\ \A result \in ResultDomain :
         result.assessment.subject = result.subject
    /\ \A left, right \in ResultDomain :
         (left.input.subject = right.input.subject
          /\ left.input.check = right.input.check
          /\ left.input.ev = right.input.ev
          /\ left.input.policy = right.input.policy)
         => (left.subject = right.subject
             /\ left.assessment.subject = right.assessment.subject
             /\ left.assessment.check = right.assessment.check
             /\ left.assessment.evidence = right.assessment.evidence
             /\ left.assessment.evidencePeriod = right.assessment.evidencePeriod
             /\ left.assessment.policy = right.assessment.policy)
    /\ \A input \in AllInputs :
         Result(input).subject = input.subject
         /\ Result(input).assessment.evidence = input.ev
         /\ Result(input).assessment.check = input.check
         /\ Result(input).assessment.evidencePeriod = input.ev.period
         /\ Result(input).assessment.classification = Classify(input)

ConsumerBoundaryMatchesPublic ==
    /\ (phase = "consume" /\ Len(consumer_history) > 0 => consumer_result = consumer_history[Len(consumer_history)])
    /\ (phase # "consume" /\ Len(consumer_history) = 0 => consumer_result = NoResult)
    /\ (phase # "consume" /\ Len(consumer_history) > 0 => consumer_result = consumer_history[Len(consumer_history)])
    /\ (phase = "consume" /\ Len(consumer_history) > 0 => consumer_result = consumer_history[Len(consumer_history)])
    /\ (phase # "consume" => consumer_result = ConsumerResult(public_result))
    /\ (phase # "consume" => consumer_result.subject = public_result.subject)
    /\ (phase # "consume" => consumer_result.assessment.check = public_result.assessment.check)
    /\ (phase # "consume" => consumer_result.assessment.evidence = public_result.assessment.evidence)
    /\ (phase # "consume" => consumer_result.assessment.evidencePeriod = public_result.assessment.evidencePeriod)
    /\ (phase # "consume" => consumer_result.classification = public_result.classification)
    /\ (phase # "consume" => consumer_result.savings = IF public_result.assessment.outcome = "priced"
                                      THEN public_result.assessment.savings ELSE 0)
    /\ (phase # "consume" => consumer_result.assessment.remediation =
          ConsumerAssessment(public_result.input).remediation)
    /\ (phase # "consume" => consumer_result.assessment.savings =
          IF ConsumerAssessment(public_result.input).outcome = "priced"
          THEN MonthlyCost(public_result.input) ELSE 0)
    /\ (phase # "consume" => consumer_result.classification =
          ConsumerAssessment(public_result.input).classification)
    /\ (phase # "consume" => consumer_result.assessment.evidence = public_result.input.ev)
    /\ (phase # "consume" => consumer_result.assessment.check = public_result.input.check)
    /\ (phase # "consume" => consumer_result.assessment.policy = public_result.input.policy)
    /\ (phase # "consume" => consumer_result.assessment.outcome =
          IF public_result.input.projection_period # public_result.input.ev.period
          THEN "out-of-projection-period"
          ELSE IF ConsumerAssessment(public_result.input).classification = "priced"
               THEN "priced" ELSE "unpriced")
    /\ (phase = "consume" => publication = <<>>)
    /\ (phase = "consume" => consumer_result.savings =
          IF ConsumerAssessment(public_result.input).outcome = "priced"
          THEN MonthlyCost(public_result.input) ELSE 0)
    /\ \A i \in 1..Len(consumer_history) :
         /\ consumer_history[i] = ConsumerResult(history[i])
         /\ consumer_history[i].subject = history[i].subject
         /\ consumer_history[i].assessment.subject = history[i].subject
         /\ consumer_history[i].assessment.check = history[i].assessment.check
         /\ consumer_history[i].assessment.evidence = history[i].assessment.evidence
         /\ consumer_history[i].assessment.evidencePeriod = history[i].assessment.evidencePeriod
         /\ consumer_history[i].assessment.remediation = history[i].assessment.remediation
         /\ consumer_history[i].classification = history[i].classification
         /\ consumer_history[i].assessment.classification = history[i].assessment.classification
         /\ consumer_history[i].savings = IF history[i].assessment.outcome = "priced"
                                             THEN history[i].assessment.savings ELSE 0
    /\ SubjectBinding

NoUnverifiedPublication ==
    /\ (phase = "consume" => publication = <<>>)
    /\ \A i \in 1..Len(publication_history) :
         publication_history[i] = IF consumer_history[i].assessment.outcome = "priced"
                                   THEN <<consumer_history[i].savings>> ELSE <<>>
    /\ (phase # "consume" => publication = IF consumer_result.assessment.outcome = "priced"
                                      THEN <<consumer_result.savings>> ELSE <<>>)
    /\ (phase # "consume" /\ public_result.assessment.outcome # "priced" => publication = <<>>)
    /\ (phase # "consume" /\ public_result.assessment.outcome = "priced"
        => publication = <<public_result.assessment.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(InfPricedInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 2_000_000_000_000
    /\ history[1].assessment.check = "wcloudwatch01.infinite_log_retention"
    /\ history[1].assessment.evidence.retention = IndefiniteRetention
    /\ history[1].assessment.evidence.gib = 100
    /\ history[1].assessment.evidencePeriod = history[1].input.ev.period
    /\ history[1].assessment.subject = history[1].subject
    /\ history[1].assessment.savings = 2_000_000_000_000
    /\ history[2].classification = "priced"
    /\ history[2].savings = 2_000_000_000_000
    /\ history[2].assessment.check = "wcloudwatch01.stale_billed_storage"
    /\ history[2].assessment.evidence.days_ago > StaleAfterDays
    /\ history[2].assessment.evidence.gib = 100
    /\ history[2].assessment.evidencePeriod = history[2].input.ev.period
    /\ history[2].assessment.subject = history[2].subject
    /\ history[2].assessment.savings = 2_000_000_000_000
    /\ Projection(InfPricedInput, "current").outcome = "priced"
    /\ Projection(InfPricedInput, "current").savings = 2_000_000_000_000
    /\ Projection(StalePricedInput, "current").outcome = "priced"
    /\ Projection(StalePricedInput, "current").savings = 2_000_000_000_000
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<2_000_000_000_000>>

RecoverySubjectBindingChecks ==
    /\ history[2].input.subject = history[3].input.subject
    /\ history[2].input.check = history[3].input.check
    /\ history[2].input.ev = history[3].input.ev
    /\ history[2].input.policy = history[3].input.policy
    /\ history[2].assessment.subject = history[3].assessment.subject
    /\ history[2].assessment.check = history[3].assessment.check
    /\ history[2].assessment.evidence = history[3].assessment.evidence
    /\ history[2].assessment.evidencePeriod = history[3].assessment.evidencePeriod
    /\ history[2].assessment.policy = history[3].assessment.policy
    /\ history[2].classification = "not-assessed"
    /\ history[2].assessment.classification = "not-assessed"
    /\ history[2].assessment.outcome = "unpriced"
    /\ history[2].assessment.savings = 0
    /\ history[3].classification = "priced"
    /\ history[3].assessment.classification = "priced"
    /\ history[3].assessment.outcome = "priced"
    /\ history[3].assessment.savings = 2_000_000_000_000
    /\ consumer_history[2].input.subject = consumer_history[3].input.subject
    /\ consumer_history[2].input.check = consumer_history[3].input.check
    /\ consumer_history[2].input.ev = consumer_history[3].input.ev
    /\ consumer_history[2].input.policy = consumer_history[3].input.policy
    /\ consumer_history[2].assessment.subject = consumer_history[3].assessment.subject
    /\ consumer_history[2].assessment.check = consumer_history[3].assessment.check
    /\ consumer_history[2].assessment.evidence = consumer_history[3].assessment.evidence
    /\ consumer_history[2].assessment.evidencePeriod = consumer_history[3].assessment.evidencePeriod
    /\ consumer_history[2].assessment.policy = consumer_history[3].assessment.policy
    /\ consumer_history[2].subject = consumer_history[3].subject
    /\ consumer_history[2].assessment.subject = consumer_history[3].assessment.subject
    /\ consumer_history[2].assessment.check = consumer_history[3].assessment.check
    /\ consumer_history[2].assessment.evidence = consumer_history[3].assessment.evidence
    /\ consumer_history[2].assessment.evidencePeriod = consumer_history[3].assessment.evidencePeriod
    /\ consumer_history[2].classification = "not-assessed"
    /\ consumer_history[2].savings = 0
    /\ consumer_history[2].assessment.outcome = "unpriced"
    /\ consumer_history[2].assessment.savings = 0
    /\ consumer_history[2].assessment.classification = "not-assessed"
    /\ consumer_history[3].classification = "priced"
    /\ consumer_history[3].assessment.classification = "priced"
    /\ consumer_history[3].savings = 2_000_000_000_000
    /\ consumer_history[3].assessment.outcome = "priced"
    /\ consumer_history[3].assessment.savings = 2_000_000_000_000
    )

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(InfPricedInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 2_000_000_000_000
    /\ history[1].assessment.check = "wcloudwatch01.infinite_log_retention"
    /\ history[1].assessment.evidence.retention = IndefiniteRetention
    /\ history[1].assessment.evidence.gib = 100
    /\ history[1].assessment.outcome = "priced"
    /\ history[1].assessment.savings = 2_000_000_000_000
    /\ history[2] = Result(StaleRateInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].assessment.classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[2].assessment.check = "wcloudwatch01.stale_billed_storage"
    /\ history[2].assessment.evidence.days_ago > StaleAfterDays
    /\ history[2].assessment.evidence.gib = 100
    /\ history[2].assessment.outcome = "unpriced"
    /\ history[2].assessment.savings = 0
    /\ history[2].subject = history[3].subject
    /\ history[2].assessment.subject = history[3].assessment.subject
    /\ history[2].input.ev = history[3].input.ev
    /\ history[2].assessment.evidence = history[3].assessment.evidence
    /\ history[2].assessment.evidencePeriod = history[3].assessment.evidencePeriod
    /\ history[2].assessment.check = history[3].assessment.check
    /\ history[2].input.check = history[3].input.check
    /\ history[2].input.policy = history[3].input.policy
    /\ history[3] = Result(StalePricedInput)
    /\ history[3].subject = "log-stale"
    /\ history[3].classification = "priced"
    /\ history[3].assessment.classification = "priced"
    /\ history[3].savings = 2_000_000_000_000
    /\ history[3].assessment.subject = "log-stale"
    /\ history[3].assessment.check = "wcloudwatch01.stale_billed_storage"
    /\ history[3].assessment.evidence.days_ago > StaleAfterDays
    /\ history[3].assessment.evidence.gib = 100
    /\ history[3].assessment.evidencePeriod = history[3].input.ev.period
    /\ history[3].assessment.evidence = history[3].input.ev
    /\ history[3].assessment.subject = history[3].subject
    /\ history[3].assessment.outcome = "priced"
    /\ history[3].assessment.savings = 2_000_000_000_000
    /\ Projection(StaleRateInput, "current").outcome = "unpriced"
    /\ Projection(StaleRateInput, "current").savings = 0
    /\ Projection(StalePricedInput, "current").outcome = "priced"
    /\ Projection(StalePricedInput, "current").savings = 2_000_000_000_000
    /\ Classify(InfNoRateInput) = "not-assessed"
    /\ PricedSavings(InfNoRateInput) = 0
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<2_000_000_000_000>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(BoundaryInput)
    /\ history[1].assessment.check = "wcloudwatch01.infinite_log_retention"
    /\ history[1].assessment.evidence.retention = IndefiniteRetention
    /\ history[1].assessment.evidence.gib = 50
    /\ history[1].assessment.savings = 1_000_000_000_000
    /\ history[1].classification = "priced"
    /\ history[1].savings = 1_000_000_000_000
    /\ MonthlyCost(BoundaryInput) = 1_000_000_000_000
    /\ history[2] = Result(BelowBoundaryInput)
    /\ history[2].assessment.check = "wcloudwatch01.infinite_log_retention"
    /\ history[2].assessment.evidence.retention = IndefiniteRetention
    /\ history[2].assessment.evidence.gib = 49
    /\ history[2].assessment.savings = 0
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

RecoverySubjectBinding ==
    Scenario # "failure" \/ Len(history) # Len(consumer_history) \/
    Len(history) < 3 \/ Len(consumer_history) < 3 \/ RecoverySubjectBindingChecks
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

AuthorityWitness ==
    /\ Scenario = "authority"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 13
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4].classification = "priced"
    /\ history[4].assessment.outcome = "out-of-projection-period"
    /\ history[4].assessment.savings = 0
    /\ \A i \in 5..11 : history[i].classification = "not-assessed" /\ history[i].savings = 0
    /\ history[12].classification = "priced"
    /\ history[12].assessment.outcome = "out-of-projection-period"
    /\ history[12].assessment.savings = 0
    /\ history[13].classification = "priced"
    /\ history[13].savings = 2_000_000_000_000
    /\ history[2].input.subject = history[13].input.subject
    /\ history[2].input.ev = history[13].input.ev
    /\ history[2].assessment.evidence = history[13].assessment.evidence
    /\ history[2].assessment.evidencePeriod = history[13].assessment.evidencePeriod
    /\ history[13].assessment.savings = 2_000_000_000_000
    /\ publication = <<2_000_000_000_000>>

AuthorityWitnessOrPending == Scenario # "authority" \/ phase # "done" \/ AuthorityWitness
NotReachedAuthority == ~AuthorityWitness

InfiniteRecoveryWitness ==
    /\ Scenario = "infinite-recovery"
    /\ publication_history = << <<2_000_000_000_000>>, <<>>, <<2_000_000_000_000>> >>
    /\ publication = <<2_000_000_000_000>>
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ Len(consumer_history) = 3
    /\ history[1].subject = "log-infinite"
    /\ history[1].assessment.check = "wcloudwatch01.infinite_log_retention"
    /\ history[1].assessment.evidence.retention = IndefiniteRetention
    /\ history[1].classification = "priced"
    /\ history[1].assessment.savings = 2_000_000_000_000
    /\ history[2].subject = history[1].subject
    /\ history[2].assessment.check = history[1].assessment.check
    /\ history[2].assessment.evidence = history[1].assessment.evidence
    /\ history[2].classification = "not-assessed"
    /\ history[2].assessment.savings = 0
    /\ history[3].subject = history[1].subject
    /\ history[3].assessment.check = history[1].assessment.check
    /\ history[3].assessment.evidence = history[1].assessment.evidence
    /\ history[3].classification = "priced"
    /\ history[3].assessment.savings = 2_000_000_000_000
    /\ consumer_history[1].subject = history[1].subject
    /\ consumer_history[1].assessment.check = history[1].assessment.check
    /\ consumer_history[1].assessment.evidence = history[1].assessment.evidence
    /\ consumer_history[1].savings = 2_000_000_000_000
    /\ consumer_history[2].subject = history[1].subject
    /\ consumer_history[2].assessment.check = history[1].assessment.check
    /\ consumer_history[2].assessment.evidence = history[1].assessment.evidence
    /\ consumer_history[2].classification = "not-assessed"
    /\ consumer_history[2].assessment.savings = 0
    /\ consumer_history[2].savings = 0
    /\ consumer_history[3].subject = history[1].subject
    /\ consumer_history[3].assessment.check = history[1].assessment.check
    /\ consumer_history[3].assessment.evidence = history[1].assessment.evidence
    /\ consumer_history[3].savings = 2_000_000_000_000
    /\ publication_history = << <<2_000_000_000_000>>, <<>>, <<2_000_000_000_000>> >>
    /\ publication = <<2_000_000_000_000>>

InfiniteRecoveryWitnessOrPending == Scenario # "infinite-recovery" \/ phase # "done" \/ InfiniteRecoveryWitness
NotReachedInfiniteRecovery == ~InfiniteRecoveryWitness

====