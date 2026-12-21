---- MODULE AssessmentWlambda03 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwlambda03"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"low-measured-memory", "overallocated-ephemeral-storage"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1
Threshold == 100
BelowBilled == Threshold - 1
AtBilled == Threshold
AboveBilled == Threshold + 1
QuantityDomain == {Missing, 0, 1, 2, 4, 5, 8, 10, 198, 200, 202, 1000, 1024, 1980, 2000,
                   2020, 20000, BelowBilled, AtBilled, AboveBilled}
ObservationDomain == {Missing, 0, 600, 3600}
RateDomain == {Missing, 0, 1, 10000, 10000000}
QuoteDomain == {"valid", "missing", "wrong-unit", "wrong-currency", "wrong-region", "expired", "wrong-dimension", "stale"}

Base(check, allocated, measured, billed, observation, rate, threshold) ==
    [check |-> check, allocated |-> allocated, measured |-> measured,
     billed |-> billed, observation |-> observation, rate |-> rate,
     threshold |-> threshold, subject |-> "lambda-fn",
     evidence |-> check, period |-> 7, other_allocated |-> 8, other_measured |-> 2,
     quote |-> "valid", dependency |-> "valid", interval |-> 2592000,
     region |-> "us-east-1", currency |-> "USD", unit |-> "Lambda-GB-Second",
     price_scope |-> IF check = "low-measured-memory" THEN "compute" ELSE "ephemeral-storage",
     quote_date |-> "current", counterexample |-> FALSE]

Memory == Base("low-measured-memory", 4, 1, 200, 600, 10000, Threshold)
MemoryVariant == [Memory EXCEPT !.allocated = 5, !.measured = 1]
MemoryIrrelevantVariant == [Memory EXCEPT !.other_allocated = 200, !.other_measured = 4]
Storage == Base("overallocated-ephemeral-storage", 10, 1, 200, 600, 10000, Threshold)
StorageIrrelevantVariant == [Storage EXCEPT !.other_allocated = 200, !.other_measured = 4]
StorageBilledVariant == [Storage EXCEPT !.billed = 20000]
NonDivisible == Base("low-measured-memory", 1024, 1, 1, 600, 10000000, Threshold)
AtBelow == Base("low-measured-memory", 1, 0, BelowBilled, 600, 10000, Threshold)
AtThreshold == Base("low-measured-memory", 1, 0, AtBilled, 600, 10000, Threshold)
AtAbove == Base("low-measured-memory", 1, 0, AboveBilled, 600, 10000, Threshold)
NoRate == [Memory EXCEPT !.rate = Missing, !.quote = "missing"]
WrongUnit == [Memory EXCEPT !.unit = "Requests"]
WrongDimension == [Memory EXCEPT !.quote = "wrong-dimension"]
WrongCurrency == [Memory EXCEPT !.currency = "EUR"]
WrongRegion == [Memory EXCEPT !.region = "us-west-2"]
ExpiredQuote == [Memory EXCEPT !.quote = "expired"]
StaleQuote == [Memory EXCEPT !.quote_date = "stale"]
AmbiguousStorageQuote == [Storage EXCEPT !.price_scope = "ambiguous"]
MissingDependency == [Memory EXCEPT !.dependency = "missing"]
MissingInterval == [Memory EXCEPT !.interval = Missing]
ShortInterval == [Memory EXCEPT !.interval = 2591999]
ActiveCounterexample == [Memory EXCEPT !.counterexample = TRUE]
NoObservation == [Memory EXCEPT !.observation = 0]
MissingQuantity == [Memory EXCEPT !.billed = Missing]
ZeroQuantity == [Memory EXCEPT !.billed = 0]
StorageNoRate == [Storage EXCEPT !.rate = Missing]
StorageNoObservation == [Storage EXCEPT !.observation = 0]
StorageMissingQuantity == [Storage EXCEPT !.billed = Missing]
EqualAllocated == [Memory EXCEPT !.measured = 4]
EqualNoObservation == [EqualAllocated EXCEPT !.observation = 0]

AllInputs == {Memory, MemoryVariant, MemoryIrrelevantVariant, Storage, StorageIrrelevantVariant,
              StorageBilledVariant, NonDivisible, AtBelow, AtThreshold, AtAbove, NoRate,
              NoObservation, MissingQuantity, ZeroQuantity, StorageNoRate, StorageNoObservation,
              StorageMissingQuantity,
              EqualAllocated, EqualNoObservation, WrongUnit, WrongDimension, WrongCurrency, WrongRegion,
              ExpiredQuote, StaleQuote, AmbiguousStorageQuote, MissingDependency, MissingInterval, ShortInterval,
              ActiveCounterexample}
Calls == CASE Scenario = "happy" -> <<Memory, MemoryVariant, NonDivisible, Storage>>
          [] Scenario = "failure" ->
              <<Memory, MissingQuantity, Memory, ActiveCounterexample, Memory,
                StorageNoObservation, StorageMissingQuantity, Storage>>
          [] Scenario = "edge" -> <<AtBelow, AtThreshold, AtAbove>>
CallLimit == Len(Calls)

QuoteScopeValid(input) ==
    input.price_scope = IF input.check = "low-measured-memory" THEN "compute" ELSE "ephemeral-storage"

QuoteValid(input) ==
    /\ input.quote = "valid"
    /\ QuoteScopeValid(input)
    /\ input.rate > 0
    /\ input.dependency = "valid"
    /\ input.interval >= 2592000
    /\ input.region = "us-east-1"
    /\ input.currency = "USD"
    /\ input.unit = "Lambda-GB-Second"
    /\ input.quote_date = "current"

RequiredPresent(input) ==
    /\ input.allocated > 0
    /\ input.measured >= 0
    /\ input.measured <= input.allocated
    /\ input.billed >= 0
    /\ input.observation > 0
    /\ QuoteValid(input)

Delta(input) ==
    (input.billed * (input.allocated - input.measured) * input.rate)
        \div (input.allocated * 10000)

Classify(input) ==
    IF ~RequiredPresent(input) THEN "not-assessed"
    ELSE IF input.counterexample THEN "not-eligible"
    ELSE IF input.measured = input.allocated THEN "not-eligible"
    ELSE IF Delta(input) > 0 /\ Delta(input) >= input.threshold
         THEN "priced" ELSE "below-threshold"

Savings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
Result(input) == [classification |-> Classify(input), savings |-> Savings(input), input |-> input]
NoResult == [classification |-> "not-assessed", savings |-> 0, input |-> MissingQuantity]
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
PublicationDomain == {<<>>} \cup {<<Savings(i)>> : i \in AllInputs}

SameKey(a, b) == a.input.subject = b.input.subject /\ a.input.check = b.input.check
SameRelevantEvidence(a, b) ==
    /\ a.input.check = b.input.check
    /\ a.input.billed = b.input.billed
    /\ a.input.observation = b.input.observation
    /\ a.input.rate = b.input.rate
    /\ a.input.threshold = b.input.threshold
    /\ a.input.allocated = b.input.allocated
    /\ a.input.measured = b.input.measured
HasConflict(results, i) ==
    \E j \in 1..Len(results):
        SameKey(results[i], results[j]) /\ ~SameRelevantEvidence(results[i], results[j])
FirstForKey(results, i) == ~\E j \in 1..(i - 1): SameKey(results[i], results[j])
Selectable(results, i) ==
    /\ FirstForKey(results, i)
    /\ ~HasConflict(results, i)
    /\ results[i].classification = "priced"
RECURSIVE PublicationFrom(_, _)
PublicationFrom(results, i) ==
    IF i > Len(results) THEN <<>>
    ELSE IF Selectable(results, i)
         THEN <<results[i].savings>> \o PublicationFrom(results, i + 1)
         ELSE PublicationFrom(results, i + 1)
PublicationFor(results) == PublicationFrom(results, 1)

ConflictSelectionFailsClosed ==
    LET missingFirst == <<Result(NoRate), Result(Memory)>>
        validFirst == <<Result(Memory), Result(NoRate)>>
        conflictingAmount == <<Result(Memory), Result(MemoryVariant)>>
        conflictingAmountReverse == <<Result(MemoryVariant), Result(Memory)>>
        memoryIrrelevant == <<Result(Memory), Result(MemoryIrrelevantVariant)>>
        memoryIrrelevantReverse == <<Result(MemoryIrrelevantVariant), Result(Memory)>>
        storageIrrelevant == <<Result(Storage), Result(StorageIrrelevantVariant)>>
        storageIrrelevantReverse == <<Result(StorageIrrelevantVariant), Result(Storage)>>
        storageConflict == <<Result(Storage), Result(StorageBilledVariant)>>
        storageConflictReverse == <<Result(StorageBilledVariant), Result(Storage)>>
    IN /\ PublicationFor(missingFirst) = <<>>
       /\ PublicationFor(validFirst) = <<>>
       /\ PublicationFor(conflictingAmount) = <<>>
       /\ PublicationFor(conflictingAmountReverse) = <<>>
       /\ PublicationFor(memoryIrrelevant) = <<150>>
       /\ PublicationFor(memoryIrrelevantReverse) = <<150>>
       /\ PublicationFor(storageIrrelevant) = <<180>>
       /\ PublicationFor(storageIrrelevantReverse) = <<180>>
       /\ PublicationFor(storageConflict) = <<>>
       /\ PublicationFor(storageConflictReverse) = <<>>
       /\ PublicationFor(<<Result(Memory), Result(Memory)>>) = <<150>>
       /\ PublicationFor(<<Result(Memory)>>) = <<150>>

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
                            THEN <<result.savings>> ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(history) <= CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ publication \in PublicationDomain
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.allocated \in QuantityDomain
        /\ input.measured \in QuantityDomain
        /\ input.other_allocated \in QuantityDomain
        /\ input.other_measured \in QuantityDomain
        /\ input.billed \in QuantityDomain
        /\ input.observation \in ObservationDomain
        /\ input.rate \in RateDomain
        /\ input.threshold = Threshold
        /\ input.subject = "lambda-fn"
        /\ input.period = 7
        /\ input.quote \in QuoteDomain
        /\ input.region \in {"us-east-1", "us-west-2"}
        /\ input.currency \in {"USD", "EUR"}
        /\ input.unit \in {"Lambda-GB-Second", "Requests"}
        /\ input.price_scope \in {"compute", "ephemeral-storage", "ambiguous"}
        /\ input.quote_date \in {"current", "stale"}
        /\ input.dependency \in {"valid", "missing"}
        /\ input.interval \in {Missing, 2591999, 2592000}
        /\ input.counterexample \in BOOLEAN

EvidenceTypes ==
    /\ Memory.check # Storage.check
    /\ Memory.evidence = MemoryVariant.evidence
    /\ MemoryVariant.subject = Memory.subject
    /\ MemoryVariant.period = Memory.period
    /\ Memory.evidence # Storage.evidence
    /\ Memory.subject = Storage.subject
    /\ Memory.period = Storage.period
    /\ Memory.allocated = 4 /\ Memory.measured = 1
    /\ Memory.billed = 200 /\ Memory.rate = 10000
    /\ MemoryVariant.allocated = 5 /\ MemoryVariant.measured = 1
    /\ Delta(MemoryVariant) = 160
    /\ MemoryIrrelevantVariant.allocated = Memory.allocated
    /\ MemoryIrrelevantVariant.measured = Memory.measured
    /\ MemoryIrrelevantVariant.other_allocated # Memory.other_allocated
    /\ MemoryIrrelevantVariant.other_measured # Memory.other_measured
    /\ Storage.allocated = 10 /\ Storage.measured = 1
    /\ Delta(Storage) = 180
    /\ StorageIrrelevantVariant.allocated = Storage.allocated
    /\ StorageIrrelevantVariant.measured = Storage.measured
    /\ StorageIrrelevantVariant.other_allocated # Storage.other_allocated
    /\ StorageIrrelevantVariant.other_measured # Storage.other_measured
    /\ StorageBilledVariant.billed = 20000
    /\ SameRelevantEvidence(Result(Memory), Result(MemoryIrrelevantVariant))
    /\ SameRelevantEvidence(Result(MemoryIrrelevantVariant), Result(Memory))
    /\ ~SameRelevantEvidence(Result(Memory), Result(MemoryVariant))
    /\ SameRelevantEvidence(Result(Storage), Result(StorageIrrelevantVariant))
    /\ SameRelevantEvidence(Result(StorageIrrelevantVariant), Result(Storage))
    /\ ~SameRelevantEvidence(Result(Storage), Result(StorageBilledVariant))
    /\ NoRate.rate = Missing
    /\ NoObservation.observation = 0
    /\ MissingQuantity.billed = Missing
    /\ StorageMissingQuantity.billed = Missing
    /\ StorageNoRate.rate = Missing
    /\ StorageNoObservation.observation = 0
    /\ EqualNoObservation.observation = 0
    /\ EqualNoObservation.measured = EqualNoObservation.allocated

CheckIdsAreIsolated ==
    /\ Classify(Memory) = "priced"
    /\ QuoteScopeValid(Memory)
    /\ Classify(MemoryVariant) = "priced"
    /\ Delta(MemoryVariant) = 160
    /\ Classify(MemoryIrrelevantVariant) = Classify(Memory)
    /\ Delta(MemoryIrrelevantVariant) = Delta(Memory)
    /\ Classify(StorageIrrelevantVariant) = Classify(Storage)
    /\ Delta(StorageIrrelevantVariant) = Delta(Storage)
    /\ Delta(Memory) = 150
    /\ Classify(Storage) = "priced"
    /\ QuoteScopeValid(Storage)
    /\ Delta(Storage) = 180
    /\ Classify(AmbiguousStorageQuote) = "not-assessed"
    /\ Savings(AmbiguousStorageQuote) = 0
    /\ ~QuoteScopeValid(AmbiguousStorageQuote)
    /\ Delta(NonDivisible) = 999
    /\ Delta(NonDivisible) # NonDivisible.billed * NonDivisible.rate
    /\ Classify(EqualAllocated) = "not-eligible"
    /\ Classify(EqualNoObservation) = "not-assessed"
    /\ Classify(NoRate) = "not-assessed"
    /\ Classify(NoObservation) = "not-assessed"
    /\ Classify(MissingQuantity) = "not-assessed"
    /\ Classify(ZeroQuantity) = "below-threshold"
    /\ Classify(StorageNoRate) = "not-assessed"
    /\ Classify(StorageNoObservation) = "not-assessed"
    /\ Classify(StorageMissingQuantity) = "not-assessed"
    /\ Savings(StorageMissingQuantity) = 0
    /\ \A input \in AllInputs:
        Classify(input) = "priced" <=>
            (RequiredPresent(input) /\ ~input.counterexample
                /\ Delta(input) > 0 /\ Delta(input) >= input.threshold)

ThresholdEitherSide ==
    /\ AtBelow.billed = Threshold - 1
    /\ AtThreshold.billed = Threshold
    /\ AtAbove.billed = Threshold + 1
    /\ Delta(AtBelow) = Threshold - 1 /\ Classify(AtBelow) = "below-threshold"
    /\ Delta(AtThreshold) = Threshold /\ Classify(AtThreshold) = "priced"
    /\ Delta(AtAbove) = Threshold + 1 /\ Classify(AtAbove) = "priced"
    /\ \A input \in AllInputs:
        Classify(input) = "priced" <=>
            (RequiredPresent(input) /\ ~input.counterexample
                /\ Delta(input) > 0 /\ Delta(input) >= input.threshold)
    /\ ProvenanceAndRecoveryFailClosed

NotAssessedHasNoSavings ==
    /\ \A input \in AllInputs: Classify(input) = "not-assessed" => Savings(input) = 0
    /\ \A input \in AllInputs: Classify(input) = "below-threshold" => Savings(input) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs: Classify(input) = "priced" => Savings(input) = Delta(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history): history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

ProvenanceAndRecoveryFailClosed ==
    /\ Classify(Memory) = "priced"
    /\ Classify(WrongUnit) = "not-assessed"
    /\ Classify(WrongDimension) = "not-assessed"
    /\ Classify(WrongCurrency) = "not-assessed"
    /\ Classify(WrongRegion) = "not-assessed"
    /\ Classify(ExpiredQuote) = "not-assessed"
    /\ Classify(StaleQuote) = "not-assessed"
    /\ Classify(AmbiguousStorageQuote) = "not-assessed"
    /\ Classify(MissingDependency) = "not-assessed"
    /\ Classify(MissingInterval) = "not-assessed"
    /\ Classify(ShortInterval) = "not-assessed"
    /\ Classify(ActiveCounterexample) = "not-eligible"
    /\ Savings(ActiveCounterexample) = 0
    /\ Classify([Memory EXCEPT !.counterexample = FALSE]) = "priced"
NoUnverifiedPublication ==
    /\ (public_result.classification # "priced" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(Memory) /\ history[1].savings = 150
    /\ history[2] = Result(MemoryVariant) /\ history[2].savings = 160
    /\ history[3] = Result(NonDivisible) /\ history[3].savings = 999
    /\ history[4] = Result(Storage) /\ history[4].savings = 180
    /\ public_result = history[4] /\ consumer_result = history[4]
    /\ publication = <<180>>

FailureWitness ==
    /\ ProvenanceAndRecoveryFailClosed
    /\ ConflictSelectionFailsClosed
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 8
    /\ history[1] = Result(Memory) /\ history[1].classification = "priced"
    /\ history[2] = Result(MissingQuantity)
    /\ history[2].classification = "not-assessed" /\ history[2].savings = 0
    /\ history[3] = Result(Memory) /\ history[3].classification = "priced"
    /\ history[4] = Result(ActiveCounterexample)
    /\ history[4].classification = "not-eligible" /\ history[4].savings = 0
    /\ history[5] = Result(Memory) /\ history[5].classification = "priced"
    /\ history[6] = Result(StorageNoObservation)
    /\ history[6].classification = "not-assessed" /\ history[6].savings = 0
    /\ history[7] = Result(StorageMissingQuantity)
    /\ history[7].classification = "not-assessed" /\ history[7].savings = 0
    /\ history[8] = Result(Storage) /\ history[8].classification = "priced"
    /\ history[8].savings = 180
    /\ public_result = history[8] /\ consumer_result = history[8]
    /\ publication = <<180>>

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(AtBelow) /\ history[1].savings = 0
    /\ history[2] = Result(AtThreshold) /\ history[2].savings = Threshold
    /\ history[3] = Result(AtAbove) /\ history[3].savings = Threshold + 1
    /\ AtBelow.billed = Threshold - 1
    /\ AtThreshold.billed = Threshold
    /\ AtAbove.billed = Threshold + 1
    /\ Delta(AtBelow) = Threshold - 1
    /\ Delta(AtThreshold) = Threshold
    /\ Delta(AtAbove) = Threshold + 1
    /\ history[1].classification = "below-threshold"
    /\ history[2].classification = "priced"
    /\ history[3].classification = "priced"
    /\ public_result = history[3] /\ consumer_result = history[3]
    /\ publication = <<Threshold + 1>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
