---- MODULE AssessmentWcontainers02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwcontainers02"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"low-requested-memory", "unscheduled-reserved-capacity"}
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

Input(check, kind, requested_mib, p95_mib, revision, memory_window_complete,
      units, assigned, schedule_complete, history_complete, standby,
      mem_rate, unit_rate) ==
    [check |-> check, kind |-> kind,
     requested_mib |-> requested_mib, p95_mib |-> p95_mib,
     revision |-> revision, memory_window_complete |-> memory_window_complete,
     units |-> units, assigned |-> assigned,
     schedule_complete |-> schedule_complete, history_complete |-> history_complete,
     standby |-> standby, mem_rate |-> mem_rate, unit_rate |-> unit_rate]

MemPriced == Input("low-requested-memory", "ecs-task-definition",
    1024, 256, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, 1, MissingRate)
MemNoRate == Input("low-requested-memory", "ecs-task-definition",
    1024, 256, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, MissingRate, MissingRate)
MemNearMiss == Input("low-requested-memory", "ecs-task-definition",
    1024, 257, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, 1, MissingRate)
MemMissingP95 == Input("low-requested-memory", "ecs-task-definition",
    1024, MissingP95, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, 1, MissingRate)
MemMissingRevision == Input("low-requested-memory", "ecs-task-definition",
    1024, 256, MissingRevision, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, 1, MissingRate)
MemIncompleteWindow == Input("low-requested-memory", "ecs-task-definition",
    1024, 256, 7, FALSE, 0, MissingAssigned, FALSE, FALSE, FALSE, 1, MissingRate)

ResPriced == Input("unscheduled-reserved-capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, TRUE, FALSE, MissingRate, 10)
ResOneTask == Input("unscheduled-reserved-capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 1, TRUE, TRUE, FALSE, MissingRate, 10)
ResStandby == Input("unscheduled-reserved-capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, TRUE, TRUE, MissingRate, 10)
ResMissingWindow == Input("unscheduled-reserved-capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, FALSE, TRUE, FALSE, MissingRate, 10)
ResMissingHistory == Input("unscheduled-reserved-capacity", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, FALSE, FALSE, MissingRate, 10)

TaskDefOnResCheck == Input("unscheduled-reserved-capacity", "ecs-task-definition",
    1024, 256, 7, TRUE, 0, MissingAssigned, FALSE, FALSE, FALSE, 1, MissingRate)
ServiceOnMemCheck == Input("low-requested-memory", "ecs-service",
    MissingP95, MissingP95, MissingRevision, FALSE,
    3, 0, TRUE, TRUE, FALSE, MissingRate, 10)

AllInputs == {MemPriced, MemNoRate, MemNearMiss, MemMissingP95, MemMissingRevision,
    MemIncompleteWindow, ResPriced, ResOneTask, ResStandby, ResMissingWindow,
    ResMissingHistory, TaskDefOnResCheck, ServiceOnMemCheck}

Eligible(input) ==
    (input.check = "low-requested-memory" <=> input.kind = "ecs-task-definition")

MemQuantitiesPresent(input) ==
    /\ input.requested_mib >= 0
    /\ input.p95_mib >= 0
    /\ input.revision >= 0

ResQuantitiesPresent(input) ==
    /\ input.units >= 0
    /\ input.assigned >= 0

MemWindowsComplete(input) == input.memory_window_complete
ResWindowsComplete(input) == input.schedule_complete /\ input.history_complete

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
    /\ input.units > 0
    /\ input.assigned = 0
    /\ input.unit_rate >= 0

Classify(input) ==
    IF input.check = "low-requested-memory"
    THEN IF ~Eligible(input)
         THEN "not-eligible"
         ELSE IF ~MemQuantitiesPresent(input)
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
                   ELSE IF input.standby
                        THEN "excluded"
                        ELSE IF input.units > 0 /\ input.assigned = 0
                             THEN IF input.unit_rate < 0
                                  THEN "not-assessed"
                                  ELSE "priced"
                             ELSE "below-threshold"

MemSavings(input) ==
    IF input.check = "low-requested-memory" /\ Classify(input) = "priced"
    THEN MemDelta(input) * input.mem_rate
    ELSE 0
ResSavings(input) ==
    IF input.check = "unscheduled-reserved-capacity" /\ Classify(input) = "priced"
    THEN input.units * input.unit_rate
    ELSE 0

PricedSavings(input) == MemSavings(input) + ResSavings(input)

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> Input("", "ecs-task-definition", 0, 0, 0, FALSE, 0, MissingAssigned,
         FALSE, FALSE, FALSE, MissingRate, MissingRate)]

Calls ==
    CASE Scenario = "happy" -> <<MemPriced, MemPriced>>
      [] Scenario = "failure" -> <<MemPriced, MemNoRate>>
      [] Scenario = "edge" -> <<MemPriced>>

CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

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
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>>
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
    /\ consumer_result \in ResultDomain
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
        /\ input.units \in UnitDomain
        /\ input.assigned \in UnitDomain
        /\ input.mem_rate \in RateDomain
        /\ input.unit_rate \in RateDomain

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input) <=> Classify(input) # "not-eligible")
    /\ Classify(TaskDefOnResCheck) = "not-eligible"
    /\ Classify(ServiceOnMemCheck) = "not-eligible"
    /\ Classify(MemPriced) = "priced"
    /\ Classify(ResPriced) = "priced"

ThresholdExact25 ==
    \A input \in AllInputs :
        (input.check = "low-requested-memory" /\ Eligible(input) /\ MemQuantitiesPresent(input)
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
    /\ Classify(ResMissingWindow) = "not-assessed"

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        (Classify(input) = "priced" =>
            (PricedSavings(input) =
                IF input.check = "low-requested-memory"
                THEN MemDelta(input) * input.mem_rate
                ELSE input.units * input.unit_rate))
    /\ (PricedSavings(MemPriced) = 768)
    /\ (PricedSavings(ResPriced) = 30)

ExcludedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "excluded" => PricedSavings(input) = 0
    /\ Classify(ResStandby) = "excluded"
    /\ PricedSavings(ResStandby) = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification \in {"not-assessed", "not-eligible", "excluded"}
        => publication = <<>>)
    /\ (public_result.classification = "priced"
        => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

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
    /\ public_result = history[2]
    /\ consumer_result = history[2]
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
    /\ consumer_result = history[2]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(MemPriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 768
    /\ MemPriced.p95_mib * MemoryThresholdDenominator = MemPriced.requested_mib
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<768>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====