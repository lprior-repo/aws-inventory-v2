---- MODULE AssessmentWcontainers02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "reservation", "reservation-duplicate", "reservation-failure", "reservation-edge",
    "reservation-missing-rate", "reservation-no-stale", "reservation-missing-history",
    "reservation-safety", "reservation-safety-recovery", "reservation-short-window", "reservation-mismatched-window", "memory-projection-recovery",
     "memory-missing-observation-recovery", "memory-batch-duplicate",
     "memory-family-mismatch", "memory-sparse-coverage", "memory-sparse-p95",
     "memory-clustered-coverage", "memory-missing-coverage-recovery", "memory-partial-coverage-recovery", "memory-p95-window-mismatch"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers02"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"containers.low_requested_memory", "containers.unscheduled_reserved_capacity"}
ResourceKinds == {"ecs-task-definition", "ecs-service"}
Classifications == {"priced", "below-threshold", "excluded", "not-assessed", "not-eligible"}

MissingRate == -1
MissingP95 == -1
MissingRevision == -2
MissingUnits == -3
MissingAssigned == -4
RateDomain == {MissingRate} \cup 0..100
QuantityDomain == {MissingP95, MissingRevision, MissingUnits, MissingAssigned} \cup 0..4096
UnitDomain == {MissingUnits, MissingAssigned} \cup 0..1000

MemoryThresholdNumerator == 1
MemoryThresholdDenominator == 4

ScaledRate(rate) == <<rate, 1024, 100, 100000000>>
ScaledAmount(amount) == <<amount, 100, 100000000>>

Input(check, kind, requested_mib, p95_mib, revision, memory_window_complete,
      units, assigned, schedule_complete, history_complete, standby,
      protection_enabled, retention_active, cleanup_safety_known,
      rate_in_offer, mem_rate, unit_rate) ==
    [check |-> check, kind |-> kind,
     requested_mib |-> requested_mib, p95_mib |-> p95_mib,
     revision |-> revision, active_revision |-> revision, metric_revision |-> revision,
     family |-> "family-a",
     active_family |-> "family-a",
     metric_family |-> "family-a",
     memory_window_family |-> "family-a",
     memory_window_revision |-> revision,
     memory_window_start_day |-> 0,
     memory_window_end_day |-> IF memory_window_complete THEN 30 ELSE 0,
     memory_window_sample_count |-> IF memory_window_complete THEN 30 ELSE 0,
     memory_window_required_sample_count |-> IF memory_window_complete THEN 30 ELSE 0,
     memory_window_covered_day_count |-> IF memory_window_complete THEN 30 ELSE 0,
     p95_sample_count |-> IF memory_window_complete THEN 30 ELSE 0,
     p95_required_sample_count |-> IF memory_window_complete THEN 30 ELSE 0,
     p95_covered_day_count |-> IF memory_window_complete THEN 30 ELSE 0,
     p95_start_day |-> 0,
     p95_end_day |-> IF memory_window_complete THEN 30 ELSE 0,
     memory_window_complete |-> memory_window_complete,
    units |-> units, assigned |-> assigned,
    schedule_complete |-> schedule_complete, history_complete |-> history_complete,
    schedule_start_day |-> 0,
    schedule_end_day |-> IF schedule_complete THEN 30 ELSE 0,
     schedule_covered_day_count |-> IF schedule_complete THEN 30 ELSE 0,
     history_start_day |-> 0,
     history_end_day |-> IF history_complete THEN 30 ELSE 0,
     history_covered_day_count |-> IF history_complete THEN 30 ELSE 0,
     standby |-> standby, protection_enabled |-> protection_enabled,
     retention_active |-> retention_active,
     cleanup_safety_known |-> cleanup_safety_known,
     rate_in_offer |-> rate_in_offer,
     mem_rate |-> mem_rate, unit_rate |-> unit_rate,
     price |-> [partition |-> "aws",
                 source_region |-> "us-east-1",
                 finding_region |-> "us-east-1",
                 source_date |-> 20000,
                 observed_date |-> 20500,
                 effective_start |-> 20000,
                 effective_end |-> 21000,
                 service_code |-> "AmazonECS",
                 offer_service_code |-> "AmazonECS",
                 offer_region |-> "us-east-1",
                 rate_in_offer |-> rate_in_offer,
                 rate_unit |-> "GB-Mo",
                 priced_unit |-> "GBMonth",
                 rate_currency |-> "USD",
                 priced_currency |-> "USD",
                 rate_amount |-> ScaledRate(mem_rate),
                 rate_date |-> 20000,
                 priced_amount |-> ScaledAmount(0)]]


MemPriced == [Input("containers.low_requested_memory", "ecs-task-definition",
    1024, 256, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, 1, MissingRate)
    EXCEPT !.price.priced_amount = ScaledAmount(768)]
MemStaleActiveRevision == [MemPriced EXCEPT !.active_revision = 8]
MemStaleMetricRevision == [MemPriced EXCEPT !.metric_revision = 8]
MemStaleWindowRevision == [MemPriced EXCEPT !.memory_window_revision = 8]
MemOtherMetricFamily == [MemPriced EXCEPT !.metric_family = "family-b"]
MemSparseMemoryCoverage == [MemPriced EXCEPT !.memory_window_sample_count = 1]
MemSparseP95Coverage == [MemPriced EXCEPT !.p95_sample_count = 1]
MemClusteredCoverage == [MemPriced EXCEPT !.memory_window_covered_day_count = 1, !.p95_covered_day_count = 1]
MemMissingCoverage == [MemPriced EXCEPT !.memory_window_sample_count = MissingP95]
MemPartialCoverage == [MemPriced EXCEPT !.p95_covered_day_count = MissingRevision]
MemMismatchedP95Interval == [MemPriced EXCEPT !.p95_end_day = 29]
MemZeroPrice == Input("containers.low_requested_memory", "ecs-task-definition",
    1024, 256, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, 0, MissingRate)
MemProjectionMismatch == [Input("containers.low_requested_memory", "ecs-task-definition",
    1024, 256, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, 1, MissingRate)
     EXCEPT !.price = [@ EXCEPT !.offer_service_code = "AmazonEC2"]]
MemNoRate == Input("containers.low_requested_memory", "ecs-task-definition",
    1024, 256, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, MissingRate, MissingRate)
MemNearMiss == Input("containers.low_requested_memory", "ecs-task-definition",
    1024, 257, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, 1, MissingRate)
MemMissingP95 == Input("containers.low_requested_memory", "ecs-task-definition",
    1024, MissingP95, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, 1, MissingRate)
MemMissingRevision == Input("containers.low_requested_memory", "ecs-task-definition",
    1024, 256, MissingRevision, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, 1, MissingRate)
MemIncompleteWindow == Input("containers.low_requested_memory", "ecs-task-definition",
    1024, 256, 7, FALSE, 0, MissingAssigned, FALSE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, 1, MissingRate)
MemShortWindow == [MemPriced EXCEPT !.memory_window_end_day = 29]

ResPriced == Input("containers.unscheduled_reserved_capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, TRUE, FALSE, FALSE, FALSE, TRUE, TRUE, MissingRate, 10)
ResShortWindow == [ResPriced EXCEPT !.schedule_end_day = 1, !.schedule_covered_day_count = 1,
    !.history_end_day = 1, !.history_covered_day_count = 1]
ResMismatchedWindow == [ResPriced EXCEPT !.history_start_day = 1, !.history_end_day = 31]
ResOneTask == Input("containers.unscheduled_reserved_capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 1, TRUE, TRUE, FALSE, FALSE, FALSE, TRUE, TRUE, MissingRate, 10)
ResStandby == Input("containers.unscheduled_reserved_capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, TRUE, TRUE, FALSE, FALSE, TRUE, TRUE, MissingRate, 10)
ResProtected == Input("containers.unscheduled_reserved_capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, TRUE, FALSE, TRUE, FALSE, TRUE, TRUE, MissingRate, 10)
ResRetained == Input("containers.unscheduled_reserved_capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, TRUE, FALSE, FALSE, TRUE, TRUE, TRUE, MissingRate, 10)
ResUnknownSafety == Input("containers.unscheduled_reserved_capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, TRUE, FALSE, FALSE, FALSE, FALSE, TRUE, MissingRate, 10)
ResMissingWindow == Input("containers.unscheduled_reserved_capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, FALSE, TRUE, FALSE, FALSE, FALSE, TRUE, TRUE, MissingRate, 10)
ResMissingHistory == Input("containers.unscheduled_reserved_capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, MissingRate, 10)
ResMissingRate == Input("containers.unscheduled_reserved_capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, TRUE, FALSE, FALSE, FALSE, TRUE, TRUE, MissingRate, MissingRate)

TaskDefOnResCheck == Input("containers.unscheduled_reserved_capacity", "ecs-task-definition",
    1024, 256, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, 1, MissingRate)
ServiceOnMemCheck == Input("containers.low_requested_memory", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, TRUE, FALSE, FALSE, FALSE, TRUE, TRUE, MissingRate, 10)

AllInputs == {MemPriced, MemZeroPrice, MemProjectionMismatch, MemNoRate, MemNearMiss,
    MemMissingP95, MemMissingRevision, MemIncompleteWindow, MemShortWindow, MemStaleActiveRevision,
    MemStaleWindowRevision, MemStaleMetricRevision, MemOtherMetricFamily,
    MemSparseMemoryCoverage, MemSparseP95Coverage, MemClusteredCoverage, MemMissingCoverage, MemPartialCoverage, MemMismatchedP95Interval, ResPriced, ResOneTask,
    ResStandby, ResProtected, ResRetained, ResUnknownSafety, ResMissingWindow, ResShortWindow, ResMismatchedWindow,
    ResMissingHistory, ResMissingRate, TaskDefOnResCheck, ServiceOnMemCheck}

ReservationSafetyInputs == {ResProtected, ResRetained, ResUnknownSafety}

Eligible(input) ==
    (input.check = "containers.low_requested_memory" <=> input.kind = "ecs-task-definition")

MemQuantitiesPresent(input) ==
    /\ input.requested_mib >= 0
    /\ input.p95_mib >= 0
    /\ input.revision >= 0

ResQuantitiesPresent(input) ==
    /\ input.units >= 0
    /\ input.assigned >= 0

MemWindowsComplete(input) ==
    input.memory_window_complete
    /\ input.memory_window_revision = input.revision
    /\ input.family = input.active_family
    /\ input.family = input.metric_family
    /\ input.family = input.memory_window_family
    /\ input.memory_window_start_day >= 0
    /\ input.memory_window_end_day >= input.memory_window_start_day
    /\ input.memory_window_end_day - input.memory_window_start_day >= 30
    /\ input.memory_window_sample_count >= input.memory_window_required_sample_count
    /\ input.memory_window_required_sample_count = input.memory_window_end_day - input.memory_window_start_day
    /\ input.memory_window_covered_day_count = input.memory_window_end_day - input.memory_window_start_day
    /\ input.memory_window_required_sample_count >= 30
    /\ input.p95_sample_count >= input.p95_required_sample_count
    /\ input.p95_covered_day_count = input.p95_end_day - input.p95_start_day
    /\ input.p95_required_sample_count = input.p95_end_day - input.p95_start_day
    /\ input.p95_required_sample_count >= 30
    /\ input.p95_start_day = input.memory_window_start_day
    /\ input.p95_end_day = input.memory_window_end_day
 ResWindowsComplete(input) ==
     /\ input.schedule_start_day >= 0
     /\ input.schedule_end_day - input.schedule_start_day >= 30
     /\ input.schedule_covered_day_count = input.schedule_end_day - input.schedule_start_day
     /\ input.history_start_day >= 0
     /\ input.history_end_day - input.history_start_day >= 30
     /\ input.history_covered_day_count = input.history_end_day - input.history_start_day
    /\ input.schedule_start_day = input.history_start_day
    /\ input.schedule_end_day = input.history_end_day

MemWithinThreshold(input) == input.p95_mib * MemoryThresholdDenominator <= input.requested_mib
MemDelta(input) == input.requested_mib - input.p95_mib
ResDelta(input) == input.assigned

MemPricedEligible(input) ==
    /\ Eligible(input)
    /\ MemQuantitiesPresent(input)
    /\ MemWindowsComplete(input)
    /\ MemWithinThreshold(input)
    /\ MemDelta(input) > 0
    /\ input.mem_rate >= 0

ResPricedEligible(input) ==
    /\ Eligible(input)
    /\ ResQuantitiesPresent(input)
    /\ ResWindowsComplete(input)
    /\ ~input.standby
    /\ ~input.protection_enabled
    /\ ~input.retention_active
    /\ input.cleanup_safety_known
    /\ input.units > 0
    /\ input.assigned = 0
    /\ input.unit_rate >= 0

Classify(input) ==
    IF input.check = "containers.low_requested_memory"
    THEN IF ~Eligible(input)
         THEN "not-eligible"
         ELSE IF ~MemQuantitiesPresent(input)
              THEN "not-assessed"
              ELSE IF input.active_revision # input.revision \/ input.metric_revision # input.revision \/ input.memory_window_revision # input.revision
                   THEN "not-assessed"
                   ELSE IF ~MemWindowsComplete(input)
                   THEN "not-assessed"
                   ELSE IF ~MemWithinThreshold(input) \/ MemDelta(input) <= 0
                        THEN "below-threshold"
                        ELSE IF input.mem_rate < 0
                             THEN "not-assessed"
                             ELSE "priced"
    ELSE IF ~Eligible(input)
         THEN "not-eligible"
         ELSE IF ~ResQuantitiesPresent(input)
              THEN "not-assessed"
              ELSE IF ~ResWindowsComplete(input)
                   THEN "not-assessed"
                   ELSE IF input.standby \/ input.protection_enabled \/ input.retention_active
                        THEN "excluded"
                        ELSE IF ~input.cleanup_safety_known
                             THEN "not-assessed"
                             ELSE IF input.units > 0 /\ input.assigned = 0
                             THEN IF input.unit_rate < 0
                                  THEN "not-assessed"
                                  ELSE "priced"
                             ELSE "below-threshold"

MemSavings(input) ==
    IF input.check = "containers.low_requested_memory" /\ Classify(input) = "priced"
    THEN MemDelta(input) * input.mem_rate
    ELSE 0
MemoryPriceMatches(input) ==
    LET price == input.price
        savings == MemSavings(input)
    IN          /\ input.check = "containers.low_requested_memory"
        /\ input.kind = "ecs-task-definition"
        /\ price.partition = "aws"
        /\ price.source_region = price.finding_region
        /\ price.source_date <= price.observed_date
        /\ price.effective_start <= price.observed_date
        /\ price.observed_date <= price.effective_end
        /\ price.service_code = "AmazonECS"
        /\ price.offer_service_code = price.service_code
        /\ price.offer_region = price.source_region
        /\ price.rate_in_offer
        /\ price.rate_unit = "GB-Mo"
        /\ price.priced_unit = "GBMonth"
        /\ price.rate_currency = "USD"
        /\ price.priced_currency = "USD"
        /\ price.rate_amount = ScaledRate(input.mem_rate)
        /\ price.rate_date = price.effective_start
        /\ price.priced_amount = ScaledAmount(savings)


ResSavings(input) ==
    IF input.check = "containers.unscheduled_reserved_capacity" /\ Classify(input) = "priced"
    THEN input.units * input.unit_rate
    ELSE 0

PricedSavings(input) == MemSavings(input) + ResSavings(input)

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

ConsumerResult(input) ==
    [classification |-> IF input.check = "containers.unscheduled_reserved_capacity" /\ Classify(input) = "priced"
                        THEN "unpriced"
                        ELSE Classify(input),
     savings |-> IF input.check = "containers.unscheduled_reserved_capacity" /\ Classify(input) = "priced"
                 THEN 0
                 ELSE PricedSavings(input),
     reason |-> IF input.check = "containers.unscheduled_reserved_capacity" /\ Classify(input) = "priced"
                THEN "unsupported-price-unit"
                 ELSE IF input.check = "containers.low_requested_memory" /\ Classify(input) = "priced"
                         /\ ~MemoryPriceMatches(input)
                     THEN "price-identity-mismatch"
                     ELSE "none",
     projection |-> IF input.check = "containers.unscheduled_reserved_capacity" /\ Classify(input) = "priced"
                    THEN "withheld"
                    ELSE IF input.check = "containers.low_requested_memory" /\ Classify(input) = "priced"
                            /\ ~MemoryPriceMatches(input)
                         THEN "failed"
                         ELSE IF Classify(input) = "priced" THEN "succeeded" ELSE "not-attempted",
     input |-> input]

EmptyInput ==
    Input("", "ecs-task-definition", 0, 0, 0, FALSE,
        0, MissingAssigned, FALSE, FALSE, FALSE, FALSE, FALSE, TRUE, TRUE, MissingRate, MissingRate)

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> EmptyInput]

NoConsumerResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     reason |-> "none",
     projection |-> "not-attempted",
     input |-> NoResult.input]

Calls ==
    CASE Scenario = "happy" -> <<MemPriced, MemPriced>>
      [] Scenario = "failure" -> <<MemPriced, MemNoRate>>
      [] Scenario = "edge" -> <<MemPriced, MemNearMiss>>
      [] Scenario = "reservation" -> <<ResPriced>>
      [] Scenario = "reservation-short-window" -> <<ResShortWindow>>
      [] Scenario = "reservation-mismatched-window" -> <<ResMismatchedWindow>>
      [] Scenario = "reservation-duplicate" -> <<ResPriced, ResPriced>>
      [] Scenario = "memory-batch-duplicate" -> <<MemPriced>>
      [] Scenario = "reservation-failure" -> <<ResPriced, ResMissingWindow, ResPriced>>
      [] Scenario = "reservation-edge" -> <<ResPriced, ResOneTask>>
      [] Scenario = "reservation-missing-rate" -> <<ResPriced, ResMissingRate>>
      [] Scenario = "reservation-no-stale" -> <<ResPriced, ResMissingWindow>>
      [] Scenario = "reservation-missing-history" -> <<ResPriced, ResMissingHistory>>
      [] Scenario = "reservation-safety" -> <<ResProtected, ResRetained, ResUnknownSafety>>
      [] Scenario = "reservation-safety-recovery" -> <<ResProtected, ResUnknownSafety, ResPriced>>
      [] Scenario = "memory-projection-recovery" -> <<MemProjectionMismatch, MemZeroPrice>>
      [] Scenario = "memory-missing-observation-recovery" -> <<MemPriced, MemMissingP95, MemPriced>>
      [] Scenario = "memory-family-mismatch" -> <<MemPriced, MemOtherMetricFamily, MemPriced>>
      [] Scenario = "memory-sparse-coverage" -> <<MemPriced, MemSparseMemoryCoverage, MemPriced>>
       [] Scenario = "memory-sparse-p95" -> <<MemPriced, MemSparseP95Coverage, MemPriced>>
      [] Scenario = "memory-clustered-coverage" -> <<MemPriced, MemClusteredCoverage, MemPriced>>
      [] Scenario = "memory-missing-coverage-recovery" -> <<MemPriced, MemMissingCoverage, MemPriced>>
      [] Scenario = "memory-partial-coverage-recovery" -> <<MemPriced, MemPartialCoverage, MemPriced>>
      [] Scenario = "memory-p95-window-mismatch" -> <<MemPriced, MemMismatchedP95Interval, MemPriced>>

MemoryBatchCandidate(input) ==
    [check |-> input.check,
     resource_id |-> "ecs-task-wcontainers02",
     finding_id |-> "memory-finding-id",
     evidence_reference |-> "memory-evidence-reference",
     amount |-> ConsumerResult(input).savings,
     currency |-> "USD",
     period |-> "monthly",
     price_identity |-> <<"memory-price-source", "memory-gbmonth-rate", ScaledAmount(ConsumerResult(input).savings)>>,
     source_input |-> input]

MemoryBatch == <<MemoryBatchCandidate(MemPriced), MemoryBatchCandidate(MemPriced)>>

SameBatchKey(left, right) ==
    left.check = right.check /\ left.resource_id = right.resource_id

SameBatchValue(left, right) ==
    /\ left.check = right.check
    /\ left.resource_id = right.resource_id
    /\ left.finding_id = right.finding_id
    /\ left.evidence_reference = right.evidence_reference
    /\ left.amount = right.amount
    /\ left.currency = right.currency
    /\ left.period = right.period
    /\ left.price_identity = right.price_identity
    /\ left.source_input = right.source_input

RECURSIVE DeduplicateBatch(_, _)
DeduplicateBatch(batch, accepted) ==
    IF Len(batch) = 0
    THEN [conflict |-> FALSE, accepted |-> accepted]
    ELSE
        LET candidate == Head(batch)
            existing_indices == {i \in 1..Len(accepted) :
                SameBatchKey(accepted[i], candidate)}
         IN IF existing_indices = {}
            THEN DeduplicateBatch(Tail(batch), Append(accepted, candidate))
            ELSE
                IF \A i \in existing_indices : SameBatchValue(accepted[i], candidate)
                THEN DeduplicateBatch(Tail(batch), accepted)
                ELSE [conflict |-> TRUE, accepted |-> <<>>]

MemoryBatchIntake == DeduplicateBatch(MemoryBatch, <<>>)
MemoryBatchPublication ==
    IF MemoryBatchIntake.conflict
    THEN <<>>
    ELSE [i \in 1..Len(MemoryBatchIntake.accepted) |->
        MemoryBatchIntake.accepted[i].amount]

MemoryBatchIntakeCorrect ==
    /\ Classify(MemPriced) = "priced"
    /\ ConsumerResult(MemPriced).projection = "succeeded"
    /\ MemoryPriceMatches(MemPriced)
    /\ ~MemoryPriceMatches(MemProjectionMismatch)
    /\ ConsumerResult(MemProjectionMismatch).projection = "failed"
    /\ MemoryBatch = <<MemoryBatchCandidate(MemPriced), MemoryBatchCandidate(MemPriced)>>
    /\ ~MemoryBatchIntake.conflict
    /\ Len(MemoryBatchIntake.accepted) = 1
    /\ MemoryBatchIntake.accepted[1].check = "containers.low_requested_memory"
    /\ MemoryBatchIntake.accepted[1].resource_id = "ecs-task-wcontainers02"
    /\ MemoryBatchIntake.accepted[1].finding_id = "memory-finding-id"
    /\ MemoryBatchIntake.accepted[1].evidence_reference = "memory-evidence-reference"
    /\ MemoryBatchIntake.accepted[1].amount = 768
    /\ MemoryBatchIntake.accepted[1].currency = "USD"
    /\ MemoryBatchIntake.accepted[1].period = "monthly"
    /\ MemoryBatchIntake.accepted[1].price_identity = <<"memory-price-source", "memory-gbmonth-rate", ScaledAmount(768)>>
    /\ MemoryBatchIntake.accepted[1].source_input = MemPriced
    /\ Len(MemoryBatchPublication) = 1
    /\ MemoryBatchPublication = <<768>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
ConsumerResultDomain == {NoConsumerResult} \cup {ConsumerResult(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
     /\ call = 1
     /\ public_result = NoResult
     /\ consumer_result = NoConsumerResult
     /\ history = <<>>
     /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN LET consumed == ConsumerResult(Calls[call])
          IN              /\ public_result' = result
             /\ consumer_result' = consumed
             /\ history' = Append(history, result)
             /\ publication' =
                 IF Scenario = "memory-batch-duplicate"
                 THEN MemoryBatchPublication
                 ELSE IF consumed.projection = "succeeded"
                      THEN <<consumed.savings>>
                      ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ConsumerResultDomain
    /\ history \in Seq(ResultDomain)
     /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..500000} \cup {<<>>}

EvidenceTypes ==
    \A input \in AllInputs :
        /\ input.check \in Checks
        /\ input.kind \in ResourceKinds
        /\ input.requested_mib \in QuantityDomain
        /\ input.p95_mib \in QuantityDomain
        /\ input.revision \in QuantityDomain
        /\ input.active_revision \in QuantityDomain
         /\ input.metric_revision \in QuantityDomain
         /\ input.memory_window_revision \in QuantityDomain
         /\ input.memory_window_start_day \in QuantityDomain
         /\ input.memory_window_end_day \in QuantityDomain
         /\ input.memory_window_sample_count \in QuantityDomain
         /\ input.memory_window_required_sample_count \in QuantityDomain
         /\ input.memory_window_covered_day_count \in QuantityDomain
         /\ input.p95_sample_count \in QuantityDomain
         /\ input.p95_required_sample_count \in QuantityDomain
         /\ input.p95_covered_day_count \in QuantityDomain
         /\ input.p95_start_day \in QuantityDomain
         /\ input.p95_end_day \in QuantityDomain
         /\ input.units \in UnitDomain
        /\ input.assigned \in UnitDomain
        /\ input.schedule_start_day \in QuantityDomain
        /\ input.schedule_end_day \in QuantityDomain
        /\ input.schedule_covered_day_count \in QuantityDomain
        /\ input.history_start_day \in QuantityDomain
        /\ input.history_end_day \in QuantityDomain
        /\ input.history_covered_day_count \in QuantityDomain
        /\ input.protection_enabled \in BOOLEAN
        /\ input.retention_active \in BOOLEAN
        /\ input.cleanup_safety_known \in BOOLEAN
        /\ input.mem_rate \in RateDomain
        /\ input.unit_rate \in RateDomain

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(MemStaleActiveRevision) = "not-assessed"
    /\ Classify(MemStaleMetricRevision) = "not-assessed"
    /\ Classify(MemStaleWindowRevision) = "not-assessed"
    /\ Classify(TaskDefOnResCheck) = "not-eligible"
    /\ Classify(ServiceOnMemCheck) = "not-eligible"
    /\ Classify(MemPriced) = "priced"
    /\ Classify(ResPriced) = "priced"
    /\ Classify(ResShortWindow) = "not-assessed"
    /\ Classify(ResMissingRate) = "not-assessed"
    /\ PricedSavings(ResMissingRate) = 0


RevisionBoundToMetricAndActive ==
    /\ Classify(MemOtherMetricFamily) = "not-assessed"
    /\ Classify(MemSparseMemoryCoverage) = "not-assessed"
    /\ Classify(MemSparseP95Coverage) = "not-assessed"
    /\ Classify(MemClusteredCoverage) = "not-assessed"
    /\ Classify(MemMissingCoverage) = "not-assessed"
    /\ Classify(MemPartialCoverage) = "not-assessed"
    /\ Classify(MemMismatchedP95Interval) = "not-assessed"
    /\ Classify(MemPriced) = "priced"
    /\ MemPriced.memory_window_sample_count = 30
    /\ MemPriced.memory_window_required_sample_count = 30
    /\ MemPriced.p95_sample_count = 30
    /\ MemPriced.p95_required_sample_count = 30
    /\ MemPriced.memory_window_start_day = 0
    /\ MemPriced.memory_window_end_day = 30
    /\ MemPriced.p95_start_day = 0
    /\ MemPriced.p95_end_day = 30
    /\ MemPriced.family = "family-a"
    /\ MemPriced.active_family = "family-a"
    /\ MemPriced.metric_family = "family-a"
    /\ MemPriced.memory_window_family = "family-a"
    /\ PricedSavings(MemOtherMetricFamily) = 0
    /\ PricedSavings(MemSparseMemoryCoverage) = 0
    /\ PricedSavings(MemSparseP95Coverage) = 0
    /\ PricedSavings(MemClusteredCoverage) = 0
    /\ PricedSavings(MemMissingCoverage) = 0
    /\ PricedSavings(MemPartialCoverage) = 0
    /\ PricedSavings(MemMismatchedP95Interval) = 0
    /\ Classify(MemStaleActiveRevision) = "not-assessed"
    /\ Classify(MemStaleMetricRevision) = "not-assessed"
    /\ Classify(MemStaleWindowRevision) = "not-assessed"
    /\ \A input \in AllInputs :
        (input.check = "containers.low_requested_memory" /\ input.revision >= 0 =>
            (Classify(input) = "priced" =>
                 /\ input.active_revision = input.revision
                 /\ input.metric_revision = input.revision
                 /\ input.memory_window_revision = input.revision
                 /\ input.family = input.active_family
                 /\ input.family = input.metric_family
                 /\ input.family = input.memory_window_family
                 /\ input.memory_window_sample_count >= input.memory_window_required_sample_count
                 /\ input.memory_window_required_sample_count = input.memory_window_end_day - input.memory_window_start_day
                 /\ input.memory_window_covered_day_count = input.memory_window_end_day - input.memory_window_start_day
                 /\ input.memory_window_required_sample_count >= 30
                 /\ input.p95_sample_count >= input.p95_required_sample_count
                 /\ input.p95_covered_day_count = input.p95_end_day - input.p95_start_day
                 /\ input.p95_required_sample_count = input.p95_end_day - input.p95_start_day
                 /\ input.p95_required_sample_count >= 30
                 /\ input.p95_start_day = input.memory_window_start_day
                 /\ input.p95_end_day = input.memory_window_end_day))

ThresholdExact25 ==
    \A input \in AllInputs :
        (input.check = "containers.low_requested_memory" /\ Eligible(input) /\ MemQuantitiesPresent(input)
         /\ input.active_revision = input.revision /\ input.metric_revision = input.revision
         /\ input.memory_window_revision = input.revision
         /\ input.family = input.active_family
         /\ input.family = input.metric_family
         /\ input.family = input.memory_window_family
         /\ MemWindowsComplete(input) =>
            (Classify(input) = "priced" <=>
                MemWithinThreshold(input) /\ MemDelta(input) > 0 /\ input.mem_rate >= 0)
            /\ (Classify(input) = "below-threshold" <=> ~MemWithinThreshold(input) \/ MemDelta(input) <= 0))
    /\ MemPriced.p95_mib * MemoryThresholdDenominator = MemPriced.requested_mib
    /\ MemNearMiss.p95_mib * MemoryThresholdDenominator > MemNearMiss.requested_mib
    /\ Classify(MemPriced) = "priced"
    /\ Classify(MemNearMiss) = "below-threshold"
    /\ Result(MemPriced).savings = MemDelta(MemPriced) * MemPriced.mem_rate

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(MemNoRate) = "not-assessed"
    /\ PricedSavings(MemNoRate) = 0
    /\ Classify(MemMissingP95) = "not-assessed"
    /\ Classify(MemMissingRevision) = "not-assessed"
     /\ Classify(MemShortWindow) = "not-assessed"
     /\ PricedSavings(MemShortWindow) = 0
     /\ Classify(ResMissingWindow) = "not-assessed"
     /\ Classify(ResShortWindow) = "not-assessed"
     /\ PricedSavings(ResShortWindow) = 0
     /\ Classify(ResMismatchedWindow) = "not-assessed"
     /\ PricedSavings(ResMismatchedWindow) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        (Classify(input) = "priced" =>
            (PricedSavings(input) =
                IF input.check = "containers.low_requested_memory"
                THEN MemDelta(input) * input.mem_rate
                ELSE input.units * input.unit_rate))
    /\ (PricedSavings(MemPriced) = 768)
    /\ (PricedSavings(ResPriced) = 30)
    /\ Classify(MemZeroPrice) = "priced"
    /\ PricedSavings(MemZeroPrice) = 0
    /\ ConsumerResult(MemZeroPrice).projection = "succeeded"

ExcludedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "excluded" => PricedSavings(input) = 0
    /\ Classify(ResStandby) = "excluded"
    /\ Classify(ResProtected) = "excluded"
    /\ Classify(ResRetained) = "excluded"
    /\ PricedSavings(ResStandby) = 0
    /\ PricedSavings(ResProtected) = 0
    /\ PricedSavings(ResRetained) = 0
    /\ Classify(ResUnknownSafety) = "not-assessed"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (Len(history) = 0 => consumer_result = NoConsumerResult)
    /\ (Len(history) > 0 =>
        consumer_result = ConsumerResult(history[Len(history)].input))

NoUnverifiedPublication ==
    /\ (consumer_result.projection \in {"not-attempted", "withheld", "failed"}
        => publication = <<>>)
    /\ (consumer_result.projection = "succeeded"
        => publication = <<consumer_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)
    /\ ConsumerResult(MemProjectionMismatch).projection = "failed"
    /\ ConsumerResult(MemZeroPrice).projection = "succeeded"
    /\ ConsumerResult(MemZeroPrice).savings = 0

ReservationConsumerWithholdsUnsupportedPrice ==
    /\ \A input \in AllInputs :
        (input.check = "containers.unscheduled_reserved_capacity" /\ Classify(input) = "priced" =>
            /\ ConsumerResult(input).classification = "unpriced"
            /\ ConsumerResult(input).savings = 0
            /\ ConsumerResult(input).reason = "unsupported-price-unit")
    /\ Classify(ResProtected) = "excluded"
    /\ ConsumerResult(ResProtected).savings = 0
    /\ Classify(ResRetained) = "excluded"
    /\ ConsumerResult(ResRetained).savings = 0
    /\ Classify(ResUnknownSafety) = "not-assessed"
    /\ ConsumerResult(ResUnknownSafety).savings = 0
    /\ (consumer_result.classification = "unpriced" => publication = <<>>)
    /\ (consumer_result.classification = "not-assessed" => publication = <<>>)

ReservationWitness ==
    /\ Scenario = "reservation"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(ResPriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 30
    /\ consumer_result = ConsumerResult(ResPriced)
    /\ consumer_result.classification = "unpriced"
    /\ consumer_result.reason = "unsupported-price-unit"
    /\ consumer_result.savings = 0
    /\ publication = <<>>

ReservationFailureWitness ==
    /\ Scenario = "reservation-failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(ResPriced)
    /\ history[2] = Result(ResMissingWindow)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(ResPriced)
    /\ consumer_result = ConsumerResult(ResPriced)
    /\ consumer_result.classification = "unpriced"
    /\ consumer_result.reason = "unsupported-price-unit"
    /\ consumer_result.savings = 0
    /\ publication = <<>>
    /\ ConsumerResult(history[2].input).classification = "not-assessed"
    /\ ConsumerResult(history[2].input).savings = 0

ReservationMissingHistoryWitness ==
    /\ Scenario = "reservation-missing-history"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ResPriced)
    /\ history[2] = Result(ResMissingHistory)
    /\ public_result = Result(ResMissingHistory)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ consumer_result = ConsumerResult(ResMissingHistory)
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.savings = 0
    /\ consumer_result.reason = "none"
    /\ consumer_result.projection = "not-attempted"
    /\ publication = <<>>
NotReachedReservationMissingHistory ==
    Scenario = "reservation-missing-history" /\ ~ReservationMissingHistoryWitness

ReservationNoStaleWitness ==
    /\ Scenario = "reservation-no-stale"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ResPriced)
    /\ history[2] = Result(ResMissingWindow)
    /\ public_result = Result(ResMissingWindow)
    /\ consumer_result = ConsumerResult(ResMissingWindow)
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.savings = 0
    /\ publication = <<>>
    /\ ConsumerResult(history[2].input) = consumer_result

ReservationMissingRateWitness ==
    /\ Scenario = "reservation-missing-rate"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ResPriced)
    /\ history[2] = Result(ResMissingRate)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ consumer_result = ConsumerResult(ResMissingRate)
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.reason = "none"
    /\ publication = <<>>

ReservationSafetyWitness ==
    /\ Scenario = "reservation-safety"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(ResProtected)
    /\ history[1].classification = "excluded"
    /\ history[2] = Result(ResRetained)
    /\ history[2].classification = "excluded"
    /\ history[3] = Result(ResUnknownSafety)
    /\ history[3].classification = "not-assessed"
    /\ consumer_result = ConsumerResult(ResUnknownSafety)
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.savings = 0
    /\ publication = <<>>

ReservationSafetyRecoveryWitness ==
    /\ Scenario = "reservation-safety-recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(ResProtected)
    /\ history[1].classification = "excluded"
    /\ history[2] = Result(ResUnknownSafety)
    /\ history[2].classification = "not-assessed"
    /\ history[3] = Result(ResPriced)
    /\ history[3].classification = "priced"
    /\ consumer_result = ConsumerResult(ResPriced)
    /\ consumer_result.classification = "unpriced"
    /\ consumer_result.reason = "unsupported-price-unit"
    /\ consumer_result.savings = 0
    /\ publication = <<>>

ReservationEdgeWitness ==
    /\ Scenario = "reservation-edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ResPriced)
    /\ history[2] = Result(ResOneTask)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ consumer_result = ConsumerResult(ResOneTask)
    /\ consumer_result.classification = "below-threshold"
    /\ publication = <<>>

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(MemPriced)
    /\ history[2] = Result(MemPriced)
    /\ history[1] = history[2]
    /\ history[1].classification = "priced"
    /\ history[1].savings = 768
    /\ history[2].classification = "priced"
    /\ history[2].savings = 768
    /\ public_result = history[2]
    /\ consumer_result = ConsumerResult(MemPriced)
    /\ consumer_result.projection = "succeeded"
    /\ publication = <<768>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(MemPriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 768
    /\ history[2] = Result(MemNoRate)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = ConsumerResult(MemNoRate)
    /\ consumer_result.projection = "not-attempted"
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(MemPriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 768
    /\ history[2] = Result(MemNearMiss)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ MemNearMiss.p95_mib * MemoryThresholdDenominator > MemNearMiss.requested_mib
    /\ public_result = history[2]
    /\ consumer_result = ConsumerResult(MemNearMiss)
    /\ consumer_result.projection = "not-attempted"
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
ProjectionRecoveryWitness ==
    /\ Scenario = "memory-projection-recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(MemProjectionMismatch)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 768
    /\ ConsumerResult(MemProjectionMismatch).projection = "failed"
    /\ ConsumerResult(MemProjectionMismatch).reason = "price-identity-mismatch"
    /\ history[2] = Result(MemZeroPrice)
    /\ history[2].classification = "priced"
    /\ history[2].savings = 0
    /\ consumer_result = ConsumerResult(MemZeroPrice)
    /\ consumer_result.reason = "none"
    /\ consumer_result.projection = "succeeded"
    /\ consumer_result.savings = 0
    /\ publication = <<0>>

NotReachedProjectionRecovery == ~ProjectionRecoveryWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedReservationSafety == ~ReservationSafetyWitness
NotReachedReservationSafetyRecovery == ~ReservationSafetyRecoveryWitness
 ReservationShortWindowWitness ==
     /\ Scenario = "reservation-short-window"
     /\ phase = "done"
     /\ call = CallLimit
     /\ Len(history) = 1
     /\ history[1] = Result(ResShortWindow)
     /\ history[1].classification = "not-assessed"
     /\ history[1].savings = 0
     /\ consumer_result = ConsumerResult(ResShortWindow)
     /\ consumer_result.classification = "not-assessed"
     /\ consumer_result.savings = 0
     /\ consumer_result.reason = "none"
     /\ consumer_result.projection = "not-attempted"
     /\ publication = <<>>
 NotReachedReservationShortWindow == ~ReservationShortWindowWitness

ReservationMismatchedWindowWitness ==
    /\ Scenario = "reservation-mismatched-window"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(ResMismatchedWindow)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ consumer_result = ConsumerResult(ResMismatchedWindow)
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.savings = 0
    /\ consumer_result.reason = "none"
    /\ consumer_result.projection = "not-attempted"
    /\ publication = <<>>
NotReachedReservationMismatchedWindow == ~ReservationMismatchedWindowWitness

NotReachedReservation == ~ReservationWitness
NotReachedReservationFailure == ~ReservationFailureWitness
NotReachedReservationEdge == ~ReservationEdgeWitness
NotReachedReservationMissingRate == ~ReservationMissingRateWitness
NotReachedReservationNoStale == ~ReservationNoStaleWitness
ReservationDuplicateWitness ==
    /\ Scenario = "reservation-duplicate"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(ResPriced)
    /\ history[2] = Result(ResPriced)
    /\ history[1].input.check = "containers.unscheduled_reserved_capacity"
    /\ history[1].input = history[2].input
    /\ history[1].savings = 30
    /\ history[2].savings = 30
    /\ ConsumerResult(history[1].input).classification = "unpriced"
    /\ ConsumerResult(history[2].input).classification = "unpriced"
    /\ ConsumerResult(history[1].input).reason = "unsupported-price-unit"
    /\ ConsumerResult(history[2].input).reason = "unsupported-price-unit"
    /\ consumer_result = ConsumerResult(ResPriced)
    /\ consumer_result.savings = 0
    /\ publication = <<>>
NotReachedReservationDuplicate == ~ReservationDuplicateWitness
MemoryBatchDuplicateModelWitness ==
    /\ Scenario = "memory-batch-duplicate"
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1] = Result(MemPriced)
    /\ history[1].input.check = "containers.low_requested_memory"
    /\ history[1].savings = 768
    /\ ConsumerResult(history[1].input).projection = "succeeded"
    /\ MemoryBatch = <<MemoryBatchCandidate(MemPriced), MemoryBatchCandidate(MemPriced)>>
    /\ MemoryBatchIntakeCorrect
    /\ ~MemoryBatchIntake.conflict
    /\ Len(MemoryBatchIntake.accepted) = 1
    /\ MemoryBatchIntake.accepted[1].source_input = history[1].input
    /\ MemoryBatchIntake.accepted[1].check = history[1].input.check
    /\ MemoryBatchIntake.accepted[1].finding_id = "memory-finding-id"
    /\ MemoryBatchIntake.accepted[1].evidence_reference = "memory-evidence-reference"
    /\ MemoryBatchPublication = <<768>>
    /\ consumer_result = ConsumerResult(MemPriced)
    /\ consumer_result.savings = 768
    /\ publication = MemoryBatchPublication
NotReachedMemoryBatchDuplicateModel == ~MemoryBatchDuplicateModelWitness
MemoryEvidenceFailureRecoveryWitness ==
    /\ Scenario \in {"memory-family-mismatch", "memory-sparse-coverage", "memory-sparse-p95", "memory-clustered-coverage", "memory-missing-coverage-recovery", "memory-partial-coverage-recovery", "memory-p95-window-mismatch"}
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result(MemPriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 768
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ (Scenario = "memory-family-mismatch" => history[2].input = MemOtherMetricFamily)
    /\ (Scenario = "memory-sparse-coverage" => history[2].input = MemSparseMemoryCoverage)
    /\ (Scenario = "memory-sparse-p95" => history[2].input = MemSparseP95Coverage)
    /\ (Scenario = "memory-clustered-coverage" => history[2].input = MemClusteredCoverage)
    /\ (Scenario = "memory-missing-coverage-recovery" => history[2].input = MemMissingCoverage)
    /\ (Scenario = "memory-partial-coverage-recovery" => history[2].input = MemPartialCoverage)
    /\ (Scenario = "memory-p95-window-mismatch" => history[2].input = MemMismatchedP95Interval)
    /\ ConsumerResult(history[2].input).classification = "not-assessed"
    /\ ConsumerResult(history[2].input).savings = 0
    /\ ConsumerResult(history[2].input).projection = "not-attempted"
    /\ (Scenario = "memory-family-mismatch" => ConsumerResult(MemOtherMetricFamily).savings = 0)
    /\ (Scenario = "memory-sparse-coverage" => ConsumerResult(MemSparseMemoryCoverage).savings = 0)
    /\ (Scenario = "memory-sparse-p95" => ConsumerResult(MemSparseP95Coverage).savings = 0)
    /\ (Scenario = "memory-clustered-coverage" => ConsumerResult(MemClusteredCoverage).savings = 0)
    /\ (Scenario = "memory-missing-coverage-recovery" => ConsumerResult(MemMissingCoverage).savings = 0)
    /\ (Scenario = "memory-partial-coverage-recovery" => ConsumerResult(MemPartialCoverage).savings = 0)
    /\ (Scenario = "memory-p95-window-mismatch" => ConsumerResult(MemMismatchedP95Interval).savings = 0)
    /\ history[3] = Result(MemPriced)
    /\ history[3].classification = "priced"
    /\ history[3].savings = 768
    /\ public_result = history[3]
    /\ consumer_result = ConsumerResult(MemPriced)
    /\ consumer_result.projection = "succeeded"
    /\ consumer_result.savings = 768
    /\ publication = <<768>>

NotReachedMemoryEvidenceFailureRecovery == ~MemoryEvidenceFailureRecoveryWitness
MemoryMissingObservationRecoveryWitness ==
    /\ Scenario = "memory-missing-observation-recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(MemPriced)
    /\ history[2] = Result(MemMissingP95)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[2].input = MemMissingP95
    /\ ConsumerResult(history[2].input).classification = "not-assessed"
    /\ ConsumerResult(history[2].input).savings = 0
    /\ history[3] = Result(MemPriced)
    /\ history[3].classification = "priced"
    /\ history[3].savings = 768
    /\ public_result = history[3]
    /\ consumer_result = ConsumerResult(MemPriced)
    /\ consumer_result.projection = "succeeded"
    /\ consumer_result.savings = 768
    /\ publication = <<768>>
NotReachedMemoryMissingObservationRecovery == ~MemoryMissingObservationRecoveryWitness
====