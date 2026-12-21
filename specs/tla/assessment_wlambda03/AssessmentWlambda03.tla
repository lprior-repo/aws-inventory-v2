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
     resource_scope |-> "account-a",
     evidence |-> check, period |-> 7, binding |-> "bound",
     binding_identity |-> "evidence-a",
     kind |-> "function", deployed_age |-> 2592000, protected |-> FALSE,
     other_allocated |-> 8, other_measured |-> 2,
     quote |-> "valid",
     dependency_scope |-> IF check = "low-measured-memory"
                           THEN "memory-gb-second" ELSE "ephemeral-storage-gb-second",
     interval |-> 2592000,
     region |-> "us-east-1", currency |-> "USD", unit |-> "Lambda-GB-Second",
     price_scope |-> IF check = "low-measured-memory" THEN "compute" ELSE "ephemeral-storage",
     quote_date |-> "current", counterexample |-> FALSE]

Memory == Base("low-measured-memory", 4, 1, 200, 600, 10000, Threshold)
MemoryVariant == [Memory EXCEPT !.allocated = 5, !.measured = 1]
MemoryUnbound == [Memory EXCEPT !.binding = "unbound"]
MemoryOtherBinding == [Memory EXCEPT !.binding_identity = "evidence-b"]
MemoryOtherAccount == [Memory EXCEPT !.resource_scope = "account-b", !.binding_identity = "evidence-b"]
MemoryMissingDependency == [Memory EXCEPT !.dependency_scope = "missing"]
MemoryWrongDependencyScope == [Memory EXCEPT !.dependency_scope = "ephemeral-storage-gb-second"]
MemoryOtherKind == [Memory EXCEPT !.kind = "other"]
MemoryRetained == [Memory EXCEPT !.deployed_age = 604799]
MemoryProtected == [Memory EXCEPT !.protected = TRUE]
MemoryIrrelevantVariant == [Memory EXCEPT !.other_allocated = 200, !.other_measured = 4]
Storage == Base("overallocated-ephemeral-storage", 8, 2, 200, 600, 10000, Threshold)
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
MissingDependency == [Memory EXCEPT !.dependency_scope = "missing"]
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

AllInputs == {Memory, MemoryVariant, MemoryUnbound, MemoryMissingDependency, MemoryOtherKind,
              MemoryRetained, MemoryProtected, MemoryIrrelevantVariant, Storage, StorageIrrelevantVariant,
              StorageBilledVariant, MemoryOtherBinding, MemoryOtherAccount, MemoryWrongDependencyScope,
              NonDivisible, AtBelow, AtThreshold, AtAbove, NoRate,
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
    /\ input.dependency_scope = IF input.check = "low-measured-memory"
                               THEN "memory-gb-second" ELSE "ephemeral-storage-gb-second"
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
    IF input.kind # "function" THEN "not-eligible"
    ELSE IF input.protected THEN "not-eligible"
    ELSE IF input.deployed_age = Missing THEN "not-assessed"
    ELSE IF input.deployed_age < 604800 THEN "not-eligible"
    ELSE IF ~RequiredPresent(input) THEN "not-assessed"
    ELSE IF input.counterexample THEN "not-eligible"
    ELSE IF input.measured = input.allocated THEN "not-eligible"
    ELSE IF Delta(input) > 0 /\ Delta(input) >= input.threshold
         THEN "priced" ELSE "below-threshold"

Savings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
Result(input) == [classification |-> Classify(input), savings |-> Savings(input), input |-> input]
NoResult == [classification |-> "not-assessed", savings |-> 0, input |-> MissingQuantity]
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
PublicationDomain == {<<>>} \cup {<<Savings(i)>> : i \in AllInputs} \cup
                    {<<Savings(i), Savings(j)>> : i \in AllInputs, j \in AllInputs}

SameKey(a, b) ==
    /\ a.input.subject = b.input.subject
    /\ a.input.check = b.input.check
    /\ ((a.input.binding = "bound" /\ b.input.binding = "bound") =>
          a.input.resource_scope = b.input.resource_scope)
SameRelevantEvidence(a, b) ==
    /\ a.input.subject = b.input.subject
    /\ a.input.check = b.input.check
    /\ a.input.resource_scope = b.input.resource_scope
    /\ a.input.evidence = b.input.evidence
    /\ a.input.period = b.input.period
    /\ a.input.billed = b.input.billed
    /\ a.input.observation = b.input.observation
    /\ a.input.rate = b.input.rate
    /\ a.input.quote = b.input.quote
    /\ a.input.interval = b.input.interval
    /\ a.input.region = b.input.region
    /\ a.input.currency = b.input.currency
    /\ a.input.unit = b.input.unit
    /\ a.input.price_scope = b.input.price_scope
    /\ a.input.quote_date = b.input.quote_date
    /\ a.input.threshold = b.input.threshold
    /\ a.input.allocated = b.input.allocated
    /\ a.input.measured = b.input.measured
    /\ a.input.binding = b.input.binding
    /\ a.input.binding_identity = b.input.binding_identity
    /\ a.input.dependency_scope = b.input.dependency_scope
    /\ a.input.kind = b.input.kind
    /\ a.input.deployed_age = b.input.deployed_age
    /\ a.input.protected = b.input.protected
    /\ a.input.counterexample = b.input.counterexample
HasConflict(results, i) ==
    \E j \in 1..Len(results):
        SameKey(results[i], results[j]) /\ ~SameRelevantEvidence(results[i], results[j])
FirstForKey(results, i) == ~\E j \in 1..(i - 1): SameKey(results[i], results[j])
Selectable(results, i) ==
    /\ FirstForKey(results, i)
    /\ ~HasConflict(results, i)
    /\ results[i].input.binding = "bound"
    /\ results[i].classification = "priced"
RECURSIVE PublicationFrom(_, _)
PublicationFrom(results, i) ==
    IF i > Len(results) THEN <<>>
    ELSE IF Selectable(results, i)
         THEN <<results[i].savings>> \o PublicationFrom(results, i + 1)
         ELSE PublicationFrom(results, i + 1)
BatchPublication(results) == PublicationFrom(results, 1)
PublicationFor(results) == BatchPublication(results)

\* The raw history retains every call. The public and consumer projections merge
\* repeats for the latest key, while publication covers the whole batch.
MergedResultDomain == {NoResult} \cup
    {[classification |-> c, savings |-> s, input |-> input] :
        c \in Classifications,
        s \in {Savings(i) : i \in AllInputs},
        input \in AllInputs}
LatestClassification(results) ==
    IF \E j \in 1..Len(results):
         SameKey(results[Len(results)], results[j]) /\
         results[j].classification = "not-eligible"
    THEN "not-eligible"
    ELSE IF \E j \in 1..Len(results):
         SameKey(results[Len(results)], results[j]) /\
         results[j].classification = "not-assessed"
    THEN "not-assessed"
    ELSE IF HasConflict(results, Len(results))
    THEN "not-assessed"
    ELSE results[Len(results)].classification
MergedResult(results) ==
    LET current == results[Len(results)]
        classification == LatestClassification(results)
    IN [classification |-> classification,
        savings |-> IF classification = "priced" THEN current.savings ELSE 0,
        input |-> current.input]
FreshPublication(input) == PublicationFor(<<Result(input)>>)
FreshRequests(inputs) == <<FreshPublication(inputs[1]), FreshPublication(inputs[2]), FreshPublication(inputs[3])>>
FreshRequestSeparation ==
    /\ BatchPublication(<<Result(Memory), Result(ActiveCounterexample), Result(Memory)>>) = <<>>
    /\ FreshRequests(<<Memory, ActiveCounterexample, MemoryOtherBinding>>) =
        << <<150>>, <<>>, <<150>> >>

ConflictSelectionFailsClosed ==
    LET missingFirst == <<Result(NoRate), Result(Memory)>>
        validFirst == <<Result(Memory), Result(NoRate)>>
        conflictingAmount == <<Result(Memory), Result(MemoryVariant)>>
        conflictingAmountReverse == <<Result(MemoryVariant), Result(Memory)>>
        memoryMissingThenValid == <<Result(Memory), Result(MissingQuantity), Result(Memory)>>
        memoryActiveThenValid == <<Result(Memory), Result(ActiveCounterexample), Result(Memory)>>
        memoryIrrelevant == <<Result(Memory), Result(MemoryIrrelevantVariant)>>
        memoryIrrelevantReverse == <<Result(MemoryIrrelevantVariant), Result(Memory)>>
        storageIrrelevant == <<Result(Storage), Result(StorageIrrelevantVariant)>>
        storageIrrelevantReverse == <<Result(StorageIrrelevantVariant), Result(Storage)>>
        storageConflict == <<Result(Storage), Result(StorageBilledVariant)>>
        storageConflictReverse == <<Result(StorageBilledVariant), Result(Storage)>>
        memoryActiveConflict == <<Result(Memory), Result(ActiveCounterexample)>>
        memoryActiveConflictReverse == <<Result(ActiveCounterexample), Result(Memory)>>
        memoryRecovered == <<Result(Memory)>>
        bindingConflict == <<Result(Memory), Result(MemoryUnbound)>>
        evidenceBindingConflict == <<Result(Memory), Result(MemoryOtherBinding)>>
        otherAccountMemory == <<Result(Memory), Result(MemoryOtherAccount)>>
        otherAccountMemoryReverse == <<Result(MemoryOtherAccount), Result(Memory)>>
        otherAccountConflict == <<Result(Memory), Result(MemoryOtherAccount), Result(MemoryVariant)>>
        otherAccountConflictReverse == <<Result(MemoryVariant), Result(MemoryOtherAccount), Result(Memory)>>
        sameAccountRecovery == <<Result(Memory), Result(MemoryVariant), Result(Memory)>>
        dependencyConflict == <<Result(Memory), Result(MemoryMissingDependency)>>
        dependencyScopeConflict == <<Result(Memory), Result(MemoryWrongDependencyScope)>>
        kindConflict == <<Result(Memory), Result(MemoryOtherKind)>>
        ageConflict == <<Result(Memory), Result(MemoryRetained)>>
        protectionConflict == <<Result(Memory), Result(MemoryProtected)>>
        unboundConflictReverse == <<Result(MemoryUnbound), Result(Memory)>>
        bindingIdentityConflictReverse == <<Result(MemoryOtherBinding), Result(Memory)>>
        dependencyConflictReverse == <<Result(MemoryMissingDependency), Result(Memory)>>
        dependencyScopeConflictReverse == <<Result(MemoryWrongDependencyScope), Result(Memory)>>
        kindConflictReverse == <<Result(MemoryOtherKind), Result(Memory)>>
        ageConflictReverse == <<Result(MemoryRetained), Result(Memory)>>
        protectionConflictReverse == <<Result(MemoryProtected), Result(Memory)>>
    IN /\ PublicationFor(missingFirst) = <<>>
       /\ PublicationFor(validFirst) = <<>>
       /\ PublicationFor(conflictingAmount) = <<>>
       /\ PublicationFor(conflictingAmountReverse) = <<>>
       /\ PublicationFor(memoryMissingThenValid) = <<>>
       /\ PublicationFor(memoryActiveThenValid) = <<>>
       /\ PublicationFor(memoryIrrelevant) = <<150>>
       /\ PublicationFor(memoryIrrelevantReverse) = <<150>>
       /\ PublicationFor(storageIrrelevant) = <<150>>
       /\ PublicationFor(storageIrrelevantReverse) = <<150>>
       /\ PublicationFor(storageConflict) = <<>>
       /\ PublicationFor(storageConflictReverse) = <<>>
       /\ PublicationFor(memoryActiveConflict) = <<>>
       /\ PublicationFor(memoryActiveConflictReverse) = <<>>
       /\ PublicationFor(memoryRecovered) = <<150>>
       /\ FreshPublication(Memory) = <<150>>
       /\ FreshPublication(ActiveCounterexample) = <<>>
       /\ FreshPublication(MemoryOtherBinding) = <<150>>
       /\ FreshRequestSeparation
       /\ PublicationFor(bindingConflict) = <<>>
       /\ PublicationFor(evidenceBindingConflict) = <<>>
       /\ PublicationFor(otherAccountMemory) = <<150, 150>>
       /\ PublicationFor(otherAccountMemoryReverse) = <<150, 150>>
       /\ PublicationFor(otherAccountConflict) = <<150>>
       /\ PublicationFor(otherAccountConflictReverse) = <<150>>
       /\ PublicationFor(sameAccountRecovery) = <<>>
       /\ MergedResult(otherAccountMemory).classification = "priced"
       /\ MergedResult(otherAccountMemoryReverse).classification = "priced"
       /\ MergedResult(otherAccountMemory).input.resource_scope = "account-b"
       /\ MergedResult(otherAccountMemoryReverse).input.resource_scope = "account-a"
       /\ MergedResult(sameAccountRecovery).classification = "not-assessed"
       /\ ~SameKey(Result(Memory), Result(MemoryOtherAccount))
       /\ ~SameRelevantEvidence(Result(Memory), Result(MemoryOtherAccount))
       /\ PublicationFor(dependencyConflict) = <<>>
       /\ PublicationFor(dependencyScopeConflict) = <<>>
       /\ PublicationFor(kindConflict) = <<>>
       /\ PublicationFor(ageConflict) = <<>>
       /\ PublicationFor(protectionConflict) = <<>>
       /\ PublicationFor(unboundConflictReverse) = <<>>
       /\ PublicationFor(bindingIdentityConflictReverse) = <<>>
       /\ PublicationFor(dependencyConflictReverse) = <<>>
       /\ PublicationFor(dependencyScopeConflictReverse) = <<>>
       /\ PublicationFor(kindConflictReverse) = <<>>
       /\ PublicationFor(ageConflictReverse) = <<>>
       /\ PublicationFor(protectionConflictReverse) = <<>>
       /\ ~SameRelevantEvidence(Result(Memory), Result(MemoryUnbound))
       /\ ~SameRelevantEvidence(Result(Memory), Result(MemoryOtherBinding))
    /\ ~SameKey(Result(Memory), Result(MemoryOtherAccount))
    /\ ~SameKey(Result(MemoryOtherAccount), Result(Memory))
       /\ SameKey(Result(Memory), Result(MemoryVariant))
       /\ SameRelevantEvidence(Result(Memory), Result(Memory))
       /\ HasConflict(sameAccountRecovery, 1)
       /\ ~SameRelevantEvidence(Result(Memory), Result(MemoryMissingDependency))
       /\ ~SameRelevantEvidence(Result(Memory), Result(MemoryWrongDependencyScope))
       /\ ~SameRelevantEvidence(Result(Memory), Result(MemoryOtherKind))
       /\ ~SameRelevantEvidence(Result(Memory), Result(MemoryRetained))
       /\ ~SameRelevantEvidence(Result(Memory), Result(MemoryProtected))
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
          next_history == Append(history, result)
       IN /\ public_result' = MergedResult(next_history)
          /\ consumer_result' = MergedResult(next_history)
          /\ history' = next_history
          /\ publication' = BatchPublication(next_history)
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
    /\ public_result \in MergedResultDomain
    /\ consumer_result \in MergedResultDomain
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
        /\ input.resource_scope \in {"account-a", "account-b"}
        /\ input.period = 7
        /\ input.binding \in {"bound", "unbound"}
        /\ input.kind \in {"function", "other"}
        /\ input.deployed_age \in {Missing, 604799, 604800, 2592000}
        /\ input.protected \in BOOLEAN
        /\ input.quote \in QuoteDomain
        /\ input.region \in {"us-east-1", "us-west-2"}
        /\ input.currency \in {"USD", "EUR"}
        /\ input.unit \in {"Lambda-GB-Second", "Requests"}
        /\ input.price_scope \in {"compute", "ephemeral-storage", "ambiguous"}
        /\ input.quote_date \in {"current", "stale"}
        /\ input.dependency_scope \in {"memory-gb-second", "ephemeral-storage-gb-second", "missing"}
        /\ input.binding_identity \in {"evidence-a", "evidence-b"}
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
    /\ Memory.resource_scope = "account-a"
    /\ MemoryOtherAccount.resource_scope = "account-b"
    /\ MemoryOtherAccount.subject = Memory.subject
    /\ MemoryOtherAccount.check = Memory.check
    /\ MemoryOtherAccount.binding = "bound"
    /\ MemoryOtherAccount.binding_identity # Memory.binding_identity
    /\ Memory.allocated = 4 /\ Memory.measured = 1
    /\ Memory.billed = 200 /\ Memory.rate = 10000
    /\ MemoryVariant.allocated = 5 /\ MemoryVariant.measured = 1
    /\ Delta(MemoryVariant) = 160
    /\ MemoryIrrelevantVariant.allocated = Memory.allocated
    /\ MemoryIrrelevantVariant.measured = Memory.measured
    /\ MemoryIrrelevantVariant.other_allocated # Memory.other_allocated
    /\ MemoryIrrelevantVariant.other_measured # Memory.other_measured
    /\ Storage.allocated = 8 /\ Storage.measured = 2
    /\ Delta(Storage) = 150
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
    /\ Delta(Storage) = 150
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
            (input.kind = "function" /\ ~input.protected
                /\ input.deployed_age # Missing /\ input.deployed_age >= 604800
                /\ RequiredPresent(input) /\ ~input.counterexample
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
            (input.kind = "function" /\ ~input.protected
                /\ input.deployed_age # Missing /\ input.deployed_age >= 604800
                /\ RequiredPresent(input) /\ ~input.counterexample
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
    /\ (Len(history) > 0 => public_result = MergedResult(history))

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = MergedResult(history))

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
    /\ publication = BatchPublication(history)
    /\ \A i \in 1..Len(history):
         Selectable(history, i) =>
           /\ history[i].classification = "priced"
           /\ history[i].savings = Delta(history[i].input)
    /\ (consumer_result.classification # "priced" => consumer_result.savings = 0)
    /\ (consumer_result.classification = "priced" =>
          consumer_result.savings = Delta(consumer_result.input))
    /\ PublicationFor(<<Result(Memory), Result(ActiveCounterexample)>>) = <<>>
    /\ PublicationFor(<<Result(ActiveCounterexample), Result(Memory)>>) = <<>>
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(Memory) /\ history[1].savings = 150
    /\ history[2] = Result(MemoryVariant) /\ history[2].savings = 160
    /\ history[3] = Result(NonDivisible) /\ history[3].savings = 999
    /\ history[4] = Result(Storage) /\ history[4].savings = 150
    /\ public_result = history[4] /\ consumer_result = history[4]
    /\ publication = <<150>>

FailureWitness ==
    /\ ProvenanceAndRecoveryFailClosed
    /\ ConflictSelectionFailsClosed
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 8
    /\ history[1].input = Memory
    /\ history[2] = Result(MissingQuantity)
    /\ history[2].classification = "not-assessed" /\ history[2].savings = 0
    /\ history[3].input = Memory
    /\ history[4] = Result(ActiveCounterexample)
    /\ history[4].classification = "not-eligible" /\ history[4].savings = 0
    /\ history[5].input = Memory
    /\ history[6] = Result(StorageNoObservation)
    /\ history[6].classification = "not-assessed" /\ history[6].savings = 0
    /\ history[7] = Result(StorageMissingQuantity)
    /\ history[7].classification = "not-assessed" /\ history[7].savings = 0
    /\ history[8].input = Storage
    /\ BatchPublication(history) = <<>>
    /\ public_result = MergedResult(history) /\ consumer_result = MergedResult(history)
    /\ consumer_result.classification = "not-assessed"
    /\ consumer_result.savings = 0
    /\ consumer_result.input = Storage
    /\ publication = <<>>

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
    /\ public_result = MergedResult(history) /\ consumer_result = MergedResult(history)
    /\ public_result.classification = "not-assessed"
    /\ public_result.savings = 0
    /\ publication = <<>>
    /\ FreshPublication(AtBelow) = <<>>
    /\ FreshPublication(AtThreshold) = <<Threshold>>
    /\ FreshPublication(AtAbove) = <<Threshold + 1>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
