---- MODULE AssessmentAiws303 ----
EXTENDS Integers, Sequences, FiniteSets

\* Bounded transition model for the ws303 S3 hygiene checks
\* (unbounded version accumulation / cold standard objects).
\* One owner: aws-inventory-v2-aiws303. Consumer: aws-inventory-v2-aitsavings.
\* Refinement map: Evaluate -> classify(check, BucketEvidence, Rates, ...),
\* publication -> SavingsRow.amount()/coverage() through encode_savings_csv.

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiws303"
CurInputID == "aws-inventory-v2-aie06"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"version-accumulation", "cold-standard-objects"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
MissingRate == -1
RateDomain == {MissingRate, 10, 13, 23}

VersionCountThreshold == 10000
DaysThreshold == 90
SavingsThreshold == 1
\* Proven signal/quantity bytes are fixed for the bounded witnesses.
VersionCount == 20000
VersionGiB == 500
ColdGiB == 400
NoncurrentRate == 10
StandardRate == 23
ColdRate == 13

VersionBucket == [check |-> "version-accumulation",
                  rule |-> FALSE, retention |-> FALSE, versioningKnown |-> TRUE]
ColdBucket == [check |-> "cold-standard-objects",
               rule |-> FALSE, retention |-> FALSE, versioningKnown |-> TRUE]
UnmanagedVersion == [check |-> "version-accumulation",
                     rule |-> TRUE, retention |-> FALSE, versioningKnown |-> TRUE]
ProtectedVersion == [check |-> "version-accumulation",
                     rule |-> FALSE, retention |-> TRUE, versioningKnown |-> TRUE]

Input(bucket, rates) ==
    [bucket |-> bucket, rates |-> rates]

FullVersionRates == [noncurrent |-> NoncurrentRate, standard |-> StandardRate,
                     cold |-> ColdRate]
FullColdRates == [noncurrent |-> NoncurrentRate, standard |-> StandardRate,
                  cold |-> ColdRate]
NoNoncurrentRates == [noncurrent |-> MissingRate, standard |-> StandardRate,
                      cold |-> ColdRate]

VersionInput == Input(VersionBucket, FullVersionRates)
NoRateInput == Input(VersionBucket, NoNoncurrentRates)
ColdInput == Input(ColdBucket, FullColdRates)
UnmanagedInput == Input(UnmanagedVersion, FullVersionRates)
ProtectedInput == Input(ProtectedVersion, FullVersionRates)
AllInputs == {VersionInput, NoRateInput, ColdInput, UnmanagedInput, ProtectedInput}

Signal(bucket) ==
    IF bucket.check = "version-accumulation" THEN VersionCount ELSE DaysThreshold

SignalPresent(bucket) == TRUE
RatePresent(rates) == rates.noncurrent # MissingRate

QuantityProven(bucket) ==
    IF bucket.check = "version-accumulation" THEN VersionGiB ELSE ColdGiB

Eligible(bucket) ==
    /\ SignalPresent(bucket)
    /\ ~bucket.retention
    /\ (bucket.check = "version-accumulation" =>
            ~bucket.rule /\ bucket.versioningKnown)
    /\ (bucket.check = "cold-standard-objects" => ~bucket.rule)

Savings(bucket, rates) ==
    IF bucket.check = "version-accumulation"
    THEN QuantityProven(bucket) * rates.noncurrent
    ELSE QuantityProven(bucket) * (rates.standard - rates.cold)

Classify(input) ==
    IF ~Eligible(input.bucket)
    THEN "not-eligible"
    ELSE IF ~RatePresent(input.rates)
         THEN "not-assessed"
         ELSE IF Savings(input.bucket, input.rates) >= SavingsThreshold
              THEN "priced"
              ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Savings(input.bucket, input.rates) ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> Input(ProtectedVersion, NoNoncurrentRates)]

Calls ==
    CASE Scenario = "happy" -> <<VersionInput, VersionInput>>
      [] Scenario = "failure" -> <<VersionInput, NoRateInput>>
      [] Scenario = "edge" -> <<ColdInput>>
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
    /\ publication \in {<<n>> : n \in 0..10000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.bucket.check \in Checks
         /\ input.bucket.rule \in BOOLEAN
         /\ input.bucket.retention \in BOOLEAN
         /\ input.bucket.versioningKnown \in BOOLEAN
         /\ input.rates.noncurrent \in RateDomain
         /\ input.rates.standard \in RateDomain
         /\ input.rates.cold \in RateDomain

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Eligible(input.bucket) <=> Classify(input) # "not-eligible")
    /\ Classify(UnmanagedInput) = "not-eligible"
    /\ Classify(ProtectedInput) = "not-eligible"
    /\ Classify(VersionInput) = "priced"
    /\ Classify(ColdInput) = "priced"

\* An existing lifecycle rule, retention protection, or unknown versioning
\* removes eligibility entirely: no cleanup guidance, no savings.
BlockedSignalBlocksGuidance ==
    \A bucket \in {UnmanagedVersion, ProtectedVersion} :
        ~Eligible(bucket)
    /\ Classify(ProtectedInput) = "not-eligible"

\* Exact threshold either side on the priced join.
ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input.bucket) /\ RatePresent(input.rates) =>
            (Classify(input) = "priced" <=> Savings(input.bucket, input.rates) >= SavingsThreshold)
            /\ (Classify(input) = "below-threshold" <=>
                    Savings(input.bucket, input.rates) < SavingsThreshold))
    /\ Savings(VersionBucket, FullVersionRates) = 5000
    /\ Savings(ColdBucket, FullColdRates) = 4000
    /\ Classify(VersionInput) = "priced"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(NoRateInput) = "not-assessed"
    /\ PricedSavings(NoRateInput) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Savings(input.bucket, input.rates)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

\* No double counting: one classification per (check, bucket) evaluation and
\* publication only for priced results.
NoUnverifiedPublication ==
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(VersionInput)
    /\ history[2] = Result(VersionInput)
    /\ history[1] = history[2]
    /\ history[1].classification = "priced"
    /\ history[1].savings = 5000
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<5000>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(VersionInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 5000
    /\ history[2] = Result(NoRateInput)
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
    /\ history[1] = Result(ColdInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 4000
    /\ Savings(ColdBucket, FullColdRates) >= SavingsThreshold
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<4000>>

\* Invariants checked by the generated cfgs (safety + expect-violation):
\* TypeOK, EvidenceTypes, EligibilityIsolatesCheck, BlockedSignalBlocksGuidance,
\* ThresholdEitherSide, NotAssessedHasNoSavings, PricedSavingsEqualsDelta,
\* HistoryMatchesCalls, ConsumerBoundaryMatchesPublic, NoUnverifiedPublication.
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
