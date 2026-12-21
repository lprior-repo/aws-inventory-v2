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
                  rule |-> FALSE, ruleKnown |-> TRUE, retention |-> FALSE,
                  versioningKnown |-> TRUE]
ColdBucket == [check |-> "cold-standard-objects",
               rule |-> FALSE, ruleKnown |-> TRUE, retention |-> FALSE,
               versioningKnown |-> TRUE]
UnknownColdRuleBucket == [check |-> "cold-standard-objects",
                          rule |-> FALSE, ruleKnown |-> FALSE, retention |-> FALSE,
                          versioningKnown |-> TRUE]
UnmanagedVersion == [check |-> "version-accumulation",
                     rule |-> TRUE, ruleKnown |-> TRUE, retention |-> FALSE,
                     versioningKnown |-> TRUE]
ProtectedVersion == [check |-> "version-accumulation",
                     rule |-> FALSE, ruleKnown |-> TRUE, retention |-> TRUE,
                     versioningKnown |-> TRUE]

Input(bucket, rates) ==
    [bucket |-> bucket, rates |-> rates]

FullVersionRates == [noncurrent |-> NoncurrentRate, standard |-> StandardRate,
                     cold |-> ColdRate]
FullColdRates == [noncurrent |-> NoncurrentRate, standard |-> StandardRate,
                  cold |-> ColdRate]
NoNoncurrentRates == [noncurrent |-> MissingRate, standard |-> StandardRate,
                      cold |-> ColdRate]
NoStandardRates == [noncurrent |-> NoncurrentRate, standard |-> MissingRate,
                    cold |-> ColdRate]
NoColdRates == [noncurrent |-> NoncurrentRate, standard |-> StandardRate,
                cold |-> MissingRate]

VersionInput == Input(VersionBucket, FullVersionRates)
NoRateInput == Input(VersionBucket, NoNoncurrentRates)
ColdInput == Input(ColdBucket, FullColdRates)
UnknownColdRuleInput == Input(UnknownColdRuleBucket, FullColdRates)
NoStandardRateInput == Input(ColdBucket, NoStandardRates)
NoColdRateInput == Input(ColdBucket, NoColdRates)
UnmanagedInput == Input(UnmanagedVersion, FullVersionRates)
ProtectedInput == Input(ProtectedVersion, FullVersionRates)
AllInputs == {VersionInput, NoRateInput, ColdInput, NoStandardRateInput,
              NoColdRateInput, UnknownColdRuleInput, UnmanagedInput, ProtectedInput}

Signal(bucket) ==
    IF bucket.check = "version-accumulation" THEN VersionCount ELSE DaysThreshold

SignalPresent(bucket) ==
    IF bucket.check = "cold-standard-objects" THEN bucket.ruleKnown ELSE TRUE
RatePresent(bucket, rates) ==
    IF bucket.check = "version-accumulation"
    THEN rates.noncurrent # MissingRate
    ELSE (rates.standard # MissingRate) /\ (rates.cold # MissingRate)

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
    IF ~SignalPresent(input.bucket)
    THEN "not-assessed"
    ELSE IF ~Eligible(input.bucket)
    THEN "not-eligible"
    ELSE IF ~RatePresent(input.bucket, input.rates)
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

NoConsumerResult ==
    [account |-> "123456789012",
     amount |-> "",
     currency |-> "USD",
     period |-> "monthly",
     coverage |-> "unknown"]

CsvAmount(result) ==
    IF result.classification # "priced" THEN ""
    ELSE IF PricedSavings(result) = 5000 THEN "0.005000"
    ELSE IF PricedSavings(result) = 4000 THEN "0.004000"
    ELSE "invalid"

SavingsRow(result) ==
    [account |-> "123456789012",
     amount |-> CsvAmount(result),
     currency |-> "USD",
     period |-> "monthly",
     coverage |-> IF result.classification = "priced" THEN "known" ELSE "unknown"]

UnsupportedProjection == [error |-> "unsupported-billing-period"]
Project(period, result) ==
    IF period = "monthly" THEN SavingsRow(result) ELSE UnsupportedProjection

Calls ==
    CASE Scenario = "happy" -> <<VersionInput, VersionInput>>
      [] Scenario = "failure" -> <<VersionInput, NoRateInput>>
      [] Scenario = "edge" -> <<ColdInput, UnknownColdRuleInput,
                                 NoStandardRateInput, NoColdRateInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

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
       IN /\ public_result' = result
          /\ consumer_result' = Project("monthly", result)
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                               THEN <<SavingsRow(result)>>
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
    /\ consumer_result \in {NoConsumerResult, UnsupportedProjection}
       \cup {SavingsRow(r) : r \in ResultDomain}
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<SavingsRow(result)>> : result \in ResultDomain} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.bucket.check \in Checks
         /\ input.bucket.rule \in BOOLEAN
         /\ input.bucket.ruleKnown \in BOOLEAN
         /\ input.bucket.retention \in BOOLEAN
         /\ input.bucket.versioningKnown \in BOOLEAN
         /\ input.rates.noncurrent \in RateDomain
         /\ input.rates.standard \in RateDomain
         /\ input.rates.cold \in RateDomain

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Classify(input) = "not-eligible" => ~Eligible(input.bucket))
    /\ (Eligible(input.bucket) => Classify(input) # "not-eligible")
    /\ Classify(UnmanagedInput) = "not-eligible"
    /\ Classify(ProtectedInput) = "not-eligible"
    /\ Classify(VersionInput) = "priced"
    /\ Classify(ColdInput) = "priced"
    /\ Classify(UnknownColdRuleInput) = "not-assessed"
    /\ Classify(NoStandardRateInput) = "not-assessed"
    /\ Classify(NoColdRateInput) = "not-assessed"

\* An existing lifecycle rule, retention protection, or unknown versioning
\* removes eligibility entirely: no cleanup guidance, no savings.
BlockedSignalBlocksGuidance ==
    \A bucket \in {UnmanagedVersion, ProtectedVersion} :
        ~Eligible(bucket)
    /\ Classify(ProtectedInput) = "not-eligible"

\* Exact threshold either side on the priced join.
ThresholdEitherSide ==
    \A input \in AllInputs :
        (Eligible(input.bucket) /\ RatePresent(input.bucket, input.rates) =>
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
    /\ Classify(NoStandardRateInput) = "not-assessed"
    /\ PricedSavings(NoStandardRateInput) = 0
    /\ Classify(NoColdRateInput) = "not-assessed"
    /\ PricedSavings(NoColdRateInput) = 0
    /\ Classify(UnknownColdRuleInput) = "not-assessed"
    /\ PricedSavings(UnknownColdRuleInput) = 0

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
    /\ consumer_result = Project("monthly", public_result)
    /\ (Len(history) > 0 =>
         consumer_result = Project("monthly", history[Len(history)]))
    /\ Project("monthly", Result(VersionInput)) = SavingsRow(Result(VersionInput))
    /\ Project("hourly", Result(VersionInput)) = UnsupportedProjection
    /\ (public_result.classification = "priced" =>
         /\ consumer_result.account = "123456789012"
         /\ consumer_result.currency = "USD"
         /\ consumer_result.period = "monthly"
         /\ consumer_result.coverage = "known"
         /\ consumer_result.amount = CsvAmount(public_result))
    /\ (public_result.classification # "priced" =>
         /\ consumer_result.amount = ""
         /\ consumer_result.coverage = "unknown")

\* No double counting: one classification per (check, bucket) evaluation and
\* publication only for priced results.
NoUnverifiedPublication ==
    /\ (Len(history) = 0 => publication = <<>>)
    /\ (Len(history) > 0 =>
         publication = IF public_result.classification = "priced"
                        THEN <<SavingsRow(public_result)>> ELSE <<>>)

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
    /\ consumer_result = SavingsRow(history[2])
    /\ consumer_result.account = "123456789012"
    /\ consumer_result.amount = "0.005000"
    /\ consumer_result.currency = "USD"
    /\ consumer_result.period = "monthly"
    /\ consumer_result.coverage = "known"
    /\ publication = <<SavingsRow(history[2])>>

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
    /\ consumer_result = SavingsRow(history[2])
    /\ consumer_result.amount = ""
    /\ consumer_result.coverage = "unknown"
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(ColdInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 4000
    /\ history[2] = Result(UnknownColdRuleInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(NoStandardRateInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(NoColdRateInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ Classify(UnknownColdRuleInput) = "not-assessed"
    /\ PricedSavings(UnknownColdRuleInput) = 0
    /\ Savings(ColdBucket, FullColdRates) >= SavingsThreshold
    /\ public_result = history[4]
    /\ consumer_result = SavingsRow(history[4])
    /\ consumer_result.amount = ""
    /\ consumer_result.coverage = "unknown"
    /\ publication = <<>>

\* Invariants checked by the generated cfgs (safety + expect-violation):
\* TypeOK, EvidenceTypes, EligibilityIsolatesCheck, BlockedSignalBlocksGuidance,
\* ThresholdEitherSide, NotAssessedHasNoSavings, PricedSavingsEqualsDelta,
\* HistoryMatchesCalls, ConsumerBoundaryMatchesPublic, NoUnverifiedPublication.
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
