---- MODULE AssessmentWlambda03 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "storage", "failure", "edge"}
ASSUME Scenario \in Scenarios

Checks == {"low-measured-memory", "overallocated-ephemeral-storage"}
Classifications == {"priced", "not-assessed", "not-eligible"}
Missing == -1
Lookback == 2592000
ArithmeticLimit == 9223372036854775807

CheckedProduct(left, right) ==
    IF left < 0 \/ right < 0 \/ (right > 0 /\ left > ArithmeticLimit \div right)
    THEN Missing
    ELSE left * right

Base(check, allocated, measured, billed, observation, rate, quote) ==
    [check |-> check, allocated |-> allocated, measured |-> measured,
     billed |-> billed, observation |-> observation, rate |-> rate,
     quote |-> quote, duration_quote |-> FALSE, architecture_quote |-> FALSE,
     kind |-> "function", protected |-> FALSE, binding |-> "bound",
     subject |-> "lambda-function", account |-> "account-a"]

Memory == Base("low-measured-memory", 1024, 256, 200, Lookback, 10000, TRUE)
MemoryNearMiss == [Memory EXCEPT !.measured = 257]
MemoryMissingMetrics == [Memory EXCEPT !.observation = Missing]
MemoryShortLookback == [Memory EXCEPT !.observation = Lookback - 1]
MemoryUnbound == [Memory EXCEPT !.binding = "unbound"]
MemoryOtherKind == [Memory EXCEPT !.kind = "other"]
MemoryProtected == [Memory EXCEPT !.protected = TRUE]
Storage == Base("overallocated-ephemeral-storage", 10240, 2560, 200, Lookback, 10000, TRUE)
StorageNearMiss == [Storage EXCEPT !.measured = 2561]
StorageMissingMetrics == [Storage EXCEPT !.measured = Missing]
StorageShortLookback == [Storage EXCEPT !.observation = Lookback - 1]
StorageMissingQuote == [Storage EXCEPT !.quote = FALSE]
StorageZeroSavings == [Storage EXCEPT !.billed = 0]
StorageRoundedToZero == [Storage EXCEPT !.billed = 1, !.rate = 1]
StoragePositiveSavings == [Storage EXCEPT !.billed = 2]

AllInputs == {Memory, MemoryNearMiss, MemoryMissingMetrics, MemoryShortLookback,
              MemoryUnbound, MemoryOtherKind, MemoryProtected, Storage,
              StorageNearMiss, StorageMissingMetrics, StorageShortLookback,
              StorageMissingQuote, StorageZeroSavings, StorageRoundedToZero,
              StoragePositiveSavings}

Calls == CASE Scenario = "happy" -> <<Memory>>
          [] Scenario = "storage" -> <<Storage>>
          [] Scenario = "failure" -> <<Storage, StorageMissingMetrics, Storage>>
          [] Scenario = "edge" -> <<StorageZeroSavings, StorageRoundedToZero,
                                    StoragePositiveSavings>>
CallLimit == Len(Calls)

Complete(input) == input.observation >= Lookback
Signal(input) == input.measured <= input.allocated \div 4
RawSavings(input) ==
    LET numerator == CheckedProduct(
        CheckedProduct(input.billed, input.allocated - input.measured), input.rate)
        denominator == CheckedProduct(input.allocated, 10000)
    IN IF numerator = Missing \/ denominator = Missing
       THEN Missing
       ELSE numerator \div denominator
Savings(input) ==
    IF input.check = "overallocated-ephemeral-storage"
       /\ input.allocated > 0
       /\ input.measured >= 0
       /\ input.measured <= input.allocated
       /\ input.billed >= 0
       /\ input.rate > 0
       /\ input.quote
       /\ Complete(input)
    THEN IF RawSavings(input) = Missing THEN 0 ELSE RawSavings(input)
    ELSE 0

Classify(input) ==
    IF input.kind # "function" \/ input.protected
       \/ input.binding # "bound"
    THEN "not-eligible"
    ELSE IF input.allocated = Missing \/ input.measured = Missing
       \/ input.billed = Missing \/ input.observation = Missing
    THEN "not-assessed"
    ELSE IF input.allocated <= 0 \/ input.measured < 0
       \/ input.measured > input.allocated \/ input.billed < 0
    THEN "not-assessed"
    ELSE IF ~Complete(input)
    THEN "not-assessed"
    ELSE IF ~Signal(input)
    THEN "not-eligible"
    ELSE IF input.check = "low-measured-memory"
    THEN "not-assessed"
    ELSE IF ~input.quote \/ input.rate <= 0
    THEN "not-assessed"
    ELSE IF RawSavings(input) = Missing
    THEN "not-assessed"
    ELSE IF Savings(input) > 0
    THEN "priced"
    ELSE "not-eligible"

MissingProducers(input) ==
    IF input.check = "low-measured-memory" /\ Signal(input) /\ Complete(input)
    THEN {"duration", "architecture"}
    ELSE {}
Result(input) ==
    [classification |-> Classify(input), savings |-> Savings(input),
     reason |-> IF MissingProducers(input) # {} THEN "MissingDurationArchitectureQuote" ELSE "",
     missing_producers |-> MissingProducers(input), input |-> input]
NoResult ==
    [classification |-> "not-assessed", savings |-> 0, reason |-> "",
     missing_producers |-> {}, input |-> Memory]
PublicationDomain == {<<>>, <<150>>, <<1>>, <<150, 150>>, <<150, 1>>, <<1, 150>>}
RECURSIVE PublicationFrom(_, _)
PublicationFrom(results, i) ==
    IF i > Len(results) THEN <<>>
    ELSE IF results[i].classification = "priced"
         THEN <<results[i].savings>> \o PublicationFrom(results, i + 1)
         ELSE PublicationFrom(results, i + 1)
BatchPublication(results) == PublicationFrom(results, 1)
MergedResult(results) == IF Len(results) = 0 THEN NoResult ELSE results[Len(results)]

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
    /\ LET next_history == Append(history, Result(Calls[call]))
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
    /\ Len(history) <= CallLimit
    /\ history \in Seq({Result(input) : input \in AllInputs})
    /\ public_result \in {NoResult} \cup {Result(input) : input \in AllInputs}
    /\ consumer_result \in {NoResult} \cup {Result(input) : input \in AllInputs}
    /\ publication \in PublicationDomain

EvidenceTypes ==
    /\ Memory.allocated = 1024 /\ Memory.measured = 256
    /\ Memory.observation = Lookback /\ MemoryNearMiss.measured = 257
    /\ Storage.allocated = 10240 /\ Storage.measured = 2560
    /\ StorageNearMiss.measured = 2561
    /\ Classify(Memory) = "not-assessed"
    /\ Result(Memory).reason = "MissingDurationArchitectureQuote"
    /\ Result(Memory).missing_producers = {"duration", "architecture"}
    /\ Classify(MemoryNearMiss) = "not-eligible"
    /\ Classify(Storage) = "priced"
    /\ Classify(StorageNearMiss) = "not-eligible"

CheckIdsAreIsolated ==
    /\ Classify(Memory) = "not-assessed"
    /\ Result(Memory).reason = "MissingDurationArchitectureQuote"
    /\ Result(Memory).missing_producers = {"duration", "architecture"}
    /\ Savings(Memory) = 0
    /\ Classify(Storage) = "priced"
    /\ Savings(Storage) = 150

ProvenanceAndRecoveryFailClosed ==
    /\ Classify(StorageMissingQuote) = "not-assessed"
    /\ Savings(StorageMissingQuote) = 0
    /\ Classify(StorageMissingMetrics) = "not-assessed"
    /\ Savings(StorageMissingMetrics) = 0
    /\ Classify(Storage) = "priced"

ZeroSavingsIsNotPublished ==
    /\ Classify(StorageZeroSavings) = "not-eligible"
    /\ Classify(StorageRoundedToZero) = "not-eligible"
    /\ Classify(StoragePositiveSavings) = "priced"
    /\ Savings(StorageZeroSavings) = 0
    /\ Savings(StorageRoundedToZero) = 0
    /\ Savings(StoragePositiveSavings) = 1

NotAssessedHasNoSavings ==
    \A input \in AllInputs: Classify(input) = "not-assessed" => Savings(input) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs: Classify(input) = "priced" => Savings(input) = RawSavings(input)

ThresholdEitherSide ==
    /\ Memory.measured = 256 /\ MemoryNearMiss.measured = 257
    /\ Storage.allocated = 10240 /\ Storage.measured = 2560
    /\ StorageNearMiss.measured = 2561
    /\ RawSavings(Storage) = 150

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history): history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = MergedResult(history))

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = MergedResult(history))

ConflictSelectionFailsClosed ==
    /\ Classify(Memory) = "not-assessed"
    /\ Classify(Storage) = "priced"
    /\ Classify(MemoryUnbound) = "not-eligible"
    /\ Classify(MemoryOtherKind) = "not-eligible"
    /\ Classify(MemoryProtected) = "not-eligible"
    /\ BatchPublication(<<Result(Memory), Result(Storage)>>) = <<150>>

FreshRequestSeparation ==
    /\ BatchPublication(<<Result(Memory), Result(Storage)>>) = <<150>>
    /\ BatchPublication(<<Result(Storage)>>) = <<150>>
    /\ BatchPublication(<<Result(Memory)>>) = <<>>

NoUnverifiedPublication ==
    /\ publication = BatchPublication(history)
    /\ \A i \in 1..Len(history):
         history[i].classification = "priced" =>
           history[i].savings = RawSavings(history[i].input)
    /\ (consumer_result.classification # "priced" => consumer_result.savings = 0)

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ Len(history) = 1
    /\ history[1] = Result(Memory)
    /\ history[1].classification = "not-assessed" /\ history[1].savings = 0
    /\ publication = <<>>

StorageWitness ==
    /\ Scenario = "storage" /\ phase = "done" /\ Len(history) = 1
    /\ history[1] = Result(Storage)
    /\ history[1].classification = "priced" /\ history[1].savings = 150
    /\ publication = <<150>>

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ Len(history) = 3
    /\ history[1].classification = "priced"
    /\ history[2].classification = "not-assessed" /\ history[2].savings = 0
    /\ history[3].classification = "priced"
    /\ publication = <<150, 150>>

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ Len(history) = 3
    /\ history[1].classification = "not-eligible"
    /\ history[2].classification = "not-eligible"
    /\ history[3].classification = "priced"
    /\ publication = <<1>>

NotReachedHappy == ~HappyWitness
NotReachedStorage == ~StorageWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
