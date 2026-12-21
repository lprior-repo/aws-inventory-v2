--------------------------- MODULE AssessmentWdynamodb02 ---------------------------
EXTENDS Naturals, Integers, Sequences, TLC

CONSTANT Scenario

\* aws-inventory-v2-aiwdynamodb02 — excess read units / excess write units.
\* Bounded transition model of the pure classification core in
\* crates/assessment/src/waste/wdynamodb02.rs, exercised through the same
\* observable sequence the native consumer tests pin: each call is one bound
\* (check, subject, evidence, binding) row; the public result, the consumer
\* result and the publication advance together and never outlive a call.

Checks == {"excess-read-units", "excess-write-units"}
Dimensions == {"read", "write"}
Classifications == {"priced", "below-threshold", "not-assessed", "invalid-quantity",
                    "missing-observation-hours", "missing-lookback-hours",
                    "missing-deployed-identity", "invalid-binding", "not-eligible",
                    "conflicting-duplicate"}
NotAssessedClasses == {"not-assessed", "invalid-quantity", "missing-observation-hours",
                       "missing-lookback-hours", "missing-deployed-identity", "invalid-binding"}
Missing == -1
MissingDigest == "missing-deployed-digest"
Negative == -2
\* 744 hours is a full month lookback; 743 is one hour short of it.
HoursDomain == {Negative, Missing, 0, 1, 743, 744, 745}
RateDomain == {Missing, 1, 1000}
Threshold == 7300
\* TLC's bounded integer domain models aggregate overflow at a tractable bound.
ModelMaxCost == 300000
OverflowExcess == 250
OverflowMonthly == OverflowExcess * 730
OverflowWriteMonthly == 250 * 730

ReadResource == [account |-> "123456789012", region |-> "us-east-1",
                 kind |-> "AWS::DynamoDB::Table", id |-> "tbl-0abc1234",
                 digest |-> "resource-digest"]
WriteResource == [account |-> "123456789012", region |-> "us-east-1",
                  kind |-> "AWS::DynamoDB::Table", id |-> "tbl-0def5678",
                  digest |-> "resource-digest"]
ReadBinding == [resource |-> ReadResource, source |-> "cloudwatch://dynamodb-metrics",
                period |-> 17, evidence_ref |-> "ref-read-31",
                stable_id |-> "stable-read-v1"]
WriteBinding == [resource |-> WriteResource, source |-> "cloudwatch://dynamodb-metrics",
                 period |-> 18, evidence_ref |-> "ref-write-37",
                 stable_id |-> "stable-write-v1"]
NoBinding == [resource |-> [account |-> "none", region |-> "none",
                            kind |-> "none", id |-> "none", digest |-> "none"],
              source |-> "none", period |-> 0, evidence_ref |-> "none",
              stable_id |-> "none"]
ExpectedBinding(check) ==
    IF check = "excess-read-units" THEN ReadBinding ELSE WriteBinding
BoundInput(ev, rates, check, binding) ==
    [ev |-> ev, rates |-> rates, check |-> check, binding |-> binding,
     threshold |-> Threshold]
Input(ev, rates, check) == BoundInput(ev, rates, check, ExpectedBinding(check))

FullResourceMatches(left, right) ==
    /\ left.account = right.account
    /\ left.region = right.region
    /\ left.kind = right.kind
    /\ left.id = right.id
    /\ left.digest = right.digest
FullBindingMatches(left, right) ==
    /\ FullResourceMatches(left.resource, right.resource)
    /\ left.source = right.source
    /\ left.period = right.period
    /\ left.evidence_ref = right.evidence_ref
    /\ left.stable_id = right.stable_id
BindingShapeValid(binding) ==
    /\ binding.resource.account # ""
    /\ binding.resource.region # ""
    /\ binding.resource.kind # ""
    /\ binding.resource.id # ""
    /\ binding.source # ""
    /\ binding.period >= 0
    /\ binding.evidence_ref # ""
    /\ binding.stable_id # ""

ReadEv(dimension, provisioned, consumed, hours, lookback, on_demand) ==
    [dimension |-> dimension, provisioned |-> provisioned,
     consumed |-> consumed, hours |-> hours, lookback |-> lookback,
     on_demand |-> on_demand, digest |-> "resource-digest"]
WriteEv(dimension, provisioned, consumed, hours, lookback, on_demand) ==
    [dimension |-> dimension, provisioned |-> provisioned,
     consumed |-> consumed, hours |-> hours, lookback |-> lookback,
     on_demand |-> on_demand, digest |-> "resource-digest"]

FullRates == [readKnown |-> TRUE, readRate |-> 2,
              writeKnown |-> TRUE, writeRate |-> 3]
NoRates == [readKnown |-> FALSE, readRate |-> 0,
            writeKnown |-> FALSE, writeRate |-> 0]
NegativeRates == [readKnown |-> TRUE, readRate |-> Missing,
                  writeKnown |-> FALSE, writeRate |-> 0]
RatesAt2 == [readKnown |-> TRUE, readRate |-> 4,
             writeKnown |-> TRUE, writeRate |-> 3]
UnitRates == [readKnown |-> TRUE, readRate |-> 1,
              writeKnown |-> TRUE, writeRate |-> 1]

ReadPriced == Input(ReadEv("read", 100, 10, 745, 744, FALSE), FullRates,
                    "excess-read-units")
ReadPricedAt2 == Input(ReadEv("read", 100, 10, 745, 744, FALSE),
                       [readKnown |-> TRUE, readRate |-> 4,
                        writeKnown |-> TRUE, writeRate |-> 3], "excess-read-units")
WritePricedDistinct == Input(WriteEv("write", 100, 0, 744, 744, FALSE),
                             [readKnown |-> TRUE, readRate |-> 2,
                              writeKnown |-> TRUE, writeRate |-> 3],
                             "excess-write-units")
ReadLongSample == Input(ReadEv("read", 100, 10, 745, 744, FALSE), FullRates,
                        "excess-read-units")
ReadNoRateRevision == Input(ReadEv("read", 100, 10, 744, 744, FALSE), NoRates,
                            "excess-read-units")
ReadConflictInvalid == BoundInput(
    ReadEv("read", 100, 10, 745, 744, FALSE), FullRates,
    "excess-read-units", [ReadBinding EXCEPT !.period = 19])
ReadConflictInvalidFirst == BoundInput(
    ReadEv("read", 100, 10, 745, 744, FALSE), FullRates,
    "excess-read-units", [ReadBinding EXCEPT !.period = 19])
WritePriced == Input(WriteEv("write", 50, 5, 744, 744, FALSE), FullRates,
                     "excess-write-units")
ReadMissingDigest == BoundInput(
    [ReadEv("read", 100, 10, 745, 744, FALSE) EXCEPT !.digest = MissingDigest],
    FullRates, "excess-read-units", ReadBinding)
WriteMissingDigest == BoundInput(
    [WriteEv("write", 50, 5, 744, 744, FALSE) EXCEPT !.digest = MissingDigest],
    FullRates, "excess-write-units", WriteBinding)
ReadDigestMismatch == BoundInput(
    [ReadEv("read", 100, 10, 745, 744, FALSE) EXCEPT !.digest = "different-digest"],
    FullRates, "excess-read-units", ReadBinding)
WriteDigestMismatch == BoundInput(
    [WriteEv("write", 50, 5, 744, 744, FALSE) EXCEPT !.digest = "different-digest"],
    FullRates, "excess-write-units", WriteBinding)
ReadDigestMismatchRecovery == ReadPriced
WriteDigestMismatchRecovery == WritePriced
DigestMismatchCalls ==
    <<ReadPriced, ReadDigestMismatch, ReadDigestMismatchRecovery,
      WritePriced, WriteDigestMismatch, WriteDigestMismatchRecovery>>
ReadMissingDigestRecovery == ReadPriced
MissingDigestCalls == <<ReadPriced, ReadMissingDigest, ReadMissingDigestRecovery>>
ReadOverflowPriced == Input(ReadEv("read", OverflowExcess, 0, 1, 1, FALSE), UnitRates,
                            "excess-read-units")
WriteOverflowPriced == Input(WriteEv("write", 250, 0, 1, 1, FALSE), UnitRates,
                             "excess-write-units")
ReadBoundary == Input(ReadEv("read", 10, 0, 1, 1, FALSE), UnitRates,
                      "excess-read-units")
ReadAbove == Input(ReadEv("read", 11, 0, 1, 1, FALSE), UnitRates,
                   "excess-read-units")
ReadBelow == Input(ReadEv("read", 9, 0, 1, 1, FALSE), UnitRates,
                   "excess-read-units")
WriteBoundary == Input(WriteEv("write", 10, 0, 1, 1, FALSE), UnitRates,
                       "excess-write-units")
ReadNoRate == Input(ReadEv("read", 100, 10, 744, 744, FALSE), NoRates,
                    "excess-read-units")
WriteBelow == Input(WriteEv("write", 9, 0, 1, 1, FALSE), UnitRates,
                    "excess-write-units")
WriteNoRate == Input(WriteEv("write", 50, 5, 744, 744, FALSE), NoRates,
                     "excess-write-units")
ReadNegativeRate == Input(ReadEv("read", 100, 10, 744, 744, FALSE),
                          NegativeRates, "excess-read-units")
ReadShortLookback == Input(ReadEv("read", 100, 10, 743, 744, FALSE),
                           FullRates, "excess-read-units")
WriteShortLookback == Input(WriteEv("write", 50, 5, 10, 744, FALSE),
                            FullRates, "excess-write-units")
ReadNegativeLookback == Input(ReadEv("read", 10, 0, 1, Negative, FALSE),
                              FullRates, "excess-read-units")
WriteNegativeLookback == Input(WriteEv("write", 10, 0, 1, Negative, FALSE),
                               FullRates, "excess-write-units")
ReadNoProvisioned == Input(ReadEv("read", Missing, 10, 744, 744, FALSE),
                           FullRates, "excess-read-units")
ReadNoConsumed == Input(ReadEv("read", 100, Missing, 744, 744, FALSE),
                        FullRates, "excess-read-units")
ReadNoHours == Input(ReadEv("read", 100, 10, Missing, 744, FALSE),
                     FullRates, "excess-read-units")
ReadNoLookback == Input(ReadEv("read", 100, 10, 744, Missing, FALSE),
                        FullRates, "excess-read-units")
ReadZeroHours == Input(ReadEv("read", 100, 10, 0, 744, FALSE),
                       FullRates, "excess-read-units")
ReadZeroLookback == Input(ReadEv("read", 100, 10, 744, 0, FALSE),
                          FullRates, "excess-read-units")
ReadZeroHoursAndLookback == Input(ReadEv("read", 100, 10, 0, 0, FALSE),
                                  FullRates, "excess-read-units")
WriteZeroHours == Input(WriteEv("write", 50, 5, 0, 744, FALSE),
                        FullRates, "excess-write-units")
WriteZeroLookback == Input(WriteEv("write", 50, 5, 744, 0, FALSE),
                           FullRates, "excess-write-units")
WriteZeroHoursAndLookback == Input(WriteEv("write", 50, 5, 0, 0, FALSE),
                                   FullRates, "excess-write-units")
ReadOnDemand == Input(ReadEv("read", 100, 10, 744, 744, TRUE), FullRates,
                      "excess-read-units")
WriteOnDemand == Input(WriteEv("write", 50, 5, 744, 744, TRUE), FullRates,
                       "excess-write-units")
\* Active counterexamples: cross-dimension evidence never matches.
ReadAsWrite == Input(ReadEv("write", 100, 10, 744, 744, FALSE), FullRates,
                     "excess-read-units")
WriteAsRead == Input(WriteEv("read", 50, 5, 744, 744, FALSE), FullRates,
                     "excess-write-units")
\* Adverse bindings: every binding field perturbed off the expected identity.
ReadWithBinding(binding) ==
    BoundInput(ReadEv("read", 100, 10, 744, 744, FALSE), FullRates,
               "excess-read-units", binding)
WriteWithBinding(binding) ==
    BoundInput(WriteEv("write", 50, 5, 744, 744, FALSE), FullRates,
               "excess-write-units", binding)
ReadOtherAccount == ReadWithBinding(
    [ReadBinding EXCEPT !.resource.account = "210987654321"])
ReadOtherRegion == ReadWithBinding(
    [ReadBinding EXCEPT !.resource.region = "us-west-2"])
ReadOtherKind == ReadWithBinding(
    [ReadBinding EXCEPT !.resource.kind = "AWS::S3::Bucket"])
ReadOtherId == ReadWithBinding(
    [ReadBinding EXCEPT !.resource.id = "tbl-other"])
ReadOtherSource == ReadWithBinding(
    [ReadBinding EXCEPT !.source = "cloudwatch://other",
                           !.stable_id = "stable-read-other-source"])
ReadOtherPeriod == ReadWithBinding([ReadBinding EXCEPT !.period = 18])
ReadOtherRef == ReadWithBinding(
    [ReadBinding EXCEPT !.evidence_ref = "ref-read-32"])
ReadOtherStable == ReadWithBinding(
    [ReadBinding EXCEPT !.stable_id = "stable-read-v2"])
WriteOtherAccount == WriteWithBinding(
    [WriteBinding EXCEPT !.resource.account = "210987654321"])
WriteOtherRegion == WriteWithBinding(
    [WriteBinding EXCEPT !.resource.region = "us-west-2"])
WriteOtherKind == WriteWithBinding(
    [WriteBinding EXCEPT !.resource.kind = "AWS::S3::Bucket"])
WriteOtherId == WriteWithBinding(
    [WriteBinding EXCEPT !.resource.id = "tbl-other"])
WriteOtherSource == WriteWithBinding(
    [WriteBinding EXCEPT !.source = "cloudwatch://other",
                            !.stable_id = "stable-write-other-source"])
WriteOtherPeriod == WriteWithBinding([WriteBinding EXCEPT !.period = 19])
WriteOtherRef == WriteWithBinding(
    [WriteBinding EXCEPT !.evidence_ref = "ref-write-38"])
WriteOtherStable == WriteWithBinding(
    [WriteBinding EXCEPT !.stable_id = "stable-write-v2"])

BindingAdverseInputs ==
    {ReadOtherAccount, ReadOtherRegion, ReadOtherKind, ReadOtherId,
     ReadOtherSource, ReadOtherPeriod, ReadOtherRef, ReadOtherStable,
     WriteOtherAccount, WriteOtherRegion, WriteOtherKind, WriteOtherId,
     WriteOtherSource, WriteOtherPeriod, WriteOtherRef, WriteOtherStable}
BindingCalls ==
    <<ReadOtherAccount, ReadOtherRegion, ReadOtherKind, ReadOtherId,
      ReadOtherSource, ReadOtherPeriod, ReadOtherRef, ReadOtherStable,
      WriteOtherAccount, WriteOtherRegion, WriteOtherKind, WriteOtherId,
      WriteOtherSource, WriteOtherPeriod, WriteOtherRef, WriteOtherStable>>

AllInputs == {ReadPriced, ReadPricedAt2, ReadLongSample, WritePriced,
              ReadMissingDigest, WriteMissingDigest,
              ReadDigestMismatch, WriteDigestMismatch,
              WritePricedDistinct, ReadBoundary, WriteBoundary,
              ReadAbove, ReadBelow, WriteBelow, ReadOverflowPriced, WriteOverflowPriced,
              ReadNoRate, WriteNoRate, ReadNegativeRate, ReadShortLookback,
              WriteShortLookback, ReadNegativeLookback, WriteNegativeLookback,
              ReadNoProvisioned, ReadNoConsumed,
              ReadNoHours, ReadNoLookback, ReadZeroHours, ReadZeroLookback,
              ReadZeroHoursAndLookback, WriteZeroHours, WriteZeroLookback,
              WriteZeroHoursAndLookback, ReadOnDemand, WriteOnDemand,
              ReadAsWrite, WriteAsRead} \cup BindingAdverseInputs

RequiredPresent(input) ==
    /\ input.ev.provisioned # Missing
    /\ input.ev.consumed # Missing
    /\ input.ev.hours # Missing
    /\ input.ev.lookback # Missing

QuantitiesValid(input) ==
    /\ input.ev.provisioned >= 0
    /\ input.ev.consumed >= 0
    /\ input.ev.hours >= 0
    /\ input.ev.lookback >= 0
    /\ input.ev.consumed <= input.ev.provisioned

\* The single threshold decision mirrors threshold_classification_spec: a
\* strictly positive cost at or above the threshold prices; anything else,
\* including cost 0 at threshold 0, does not.
Classify(input) ==
    IF input.ev.digest = MissingDigest THEN "missing-deployed-identity"
    ELSE IF input.ev.digest # input.binding.resource.digest THEN "invalid-binding"
    ELSE IF input.ev.dimension # (IF input.check = "excess-read-units"
                                  THEN "read" ELSE "write")
    THEN "not-eligible"
    ELSE IF input.ev.on_demand THEN "not-eligible"
    ELSE IF ~RequiredPresent(input) THEN "not-assessed"
    ELSE IF input.ev.hours = 0 THEN "not-assessed"
    ELSE IF input.ev.lookback = 0 THEN "missing-lookback-hours"
    ELSE IF ~QuantitiesValid(input) THEN "invalid-quantity"
    ELSE IF input.ev.hours < input.ev.lookback THEN "missing-observation-hours"
    ELSE IF ~(IF input.ev.dimension = "read"
              THEN input.rates.readKnown ELSE input.rates.writeKnown)
         THEN "not-assessed"
    ELSE IF (IF input.ev.dimension = "read"
             THEN input.rates.readRate ELSE input.rates.writeRate) < 0
         THEN "not-assessed"
    ELSE IF ~BindingShapeValid(input.binding)
         \/ ~FullBindingMatches(input.binding, ExpectedBinding(input.check))
    THEN "not-assessed"
    ELSE IF (input.ev.provisioned - input.ev.consumed) * 730
            * (IF input.ev.dimension = "read"
               THEN input.rates.readRate ELSE input.rates.writeRate) > 0
         /\ (input.ev.provisioned - input.ev.consumed) * 730
            * (IF input.ev.dimension = "read"
               THEN input.rates.readRate ELSE input.rates.writeRate) >= input.threshold
    THEN "priced"
    ELSE "below-threshold"

MonthlyCost(input) ==
    (input.ev.provisioned - input.ev.consumed) * 730
        * (IF input.ev.dimension = "read"
           THEN input.rates.readRate ELSE input.rates.writeRate)

PricedSavings(input) == IF Classify(input) = "priced" THEN MonthlyCost(input) ELSE 0

Result(input) == [check |-> input.check, evidence |-> input.ev,
                  binding |-> input.binding, classification |-> Classify(input),
                  savings |-> PricedSavings(input)]
ConflictResult(input) ==
    [Result(input) EXCEPT !.classification = "conflicting-duplicate", !.savings = 0]
SameIdentity(left, right) ==
    /\ left.check = right.check
    /\ FullResourceMatches(left.binding.resource, right.binding.resource)
    /\ left.binding.source = right.binding.source
    /\ left.binding.stable_id = right.binding.stable_id
SameObservation(left, right) ==
    /\ left.ev = right.ev
    /\ FullBindingMatches(left.binding, right.binding)
\* Model the consuming report boundary as a projection of the public assessment
\* item, not an alias of the public result or a fresh classification.
ConsumeResult(result) ==
    [check |-> result.check, evidence |-> result.evidence,
     binding |-> result.binding, classification |-> result.classification,
     savings |-> result.savings]
ConsumePublication(result) ==
    [check |-> result.check, binding |-> result.binding,
     savings |-> result.savings]
ReportPublication(input) == ConsumePublication(ConsumeResult(Result(input)))
ReportBatchPublication(results) == <<ConsumePublication(results[1]),
                                      ConsumePublication(results[2])>>
ReportBatchSavings(results) == <<results[1].savings, results[2].savings>>
ReportBatchCalls(results) == <<[check |-> results[1].check,
                                 classification |-> results[1].classification,
                                 savings |-> results[1].savings],
                               [check |-> results[2].check,
                                 classification |-> results[2].classification,
                                 savings |-> results[2].savings]>>
\* A pair models the checked aggregate at the consuming boundary. Each input
\* is independently priced; overflow rejects the pair rather than saturating.
PricedPairAggregate(left, right) ==
    LET total == MonthlyCost(left) + MonthlyCost(right)
    IN IF total > ModelMaxCost
       THEN [status |-> "overflow", total |-> 0, publication |-> <<>>]
       ELSE [status |-> "ok", total |-> total,
             publication |-> <<ReportPublication(left), ReportPublication(right)>>]
NoResult == [check |-> "none", evidence |-> [dimension |-> "none"],
             binding |-> NoBinding, classification |-> "none", savings |-> 0]

ConflictScenarios == {"conflict-valid-first", "conflict-invalid-first"}
RateRevisionScenarios == {"rate-revision", "rate-invalidation"}
ZeroCalls == <<ReadZeroHours, ReadZeroLookback, ReadZeroHoursAndLookback,
              WriteZeroHours, WriteZeroLookback, WriteZeroHoursAndLookback,
              ReadPriced, WritePriced>>
Calls ==
    CASE Scenario = "happy" -> <<ReadPriced, WritePriced>>
      [] Scenario = "aggregate-overflow" -> <<ReadOverflowPriced, WriteOverflowPriced>>
      [] Scenario = "failure" ->
           <<ReadPriced, ReadNoRateRevision, ReadShortLookback, WriteShortLookback,
             ReadNoProvisioned, ReadNoConsumed, ReadNoHours, ReadNoLookback,
             ReadNegativeRate, ReadOnDemand, WriteOnDemand, ReadAsWrite,
             WriteAsRead, ReadPriced>>
      [] Scenario = "binding" -> BindingCalls
      [] Scenario = "conflict-valid-first" -> <<ReadPriced, ReadConflictInvalid>>
      [] Scenario = "conflict-invalid-first" -> <<ReadConflictInvalidFirst, ReadPriced>>
      [] Scenario = "rate-revision" -> <<ReadPriced, ReadPricedAt2>>
      [] Scenario = "rate-invalidation" -> <<ReadPriced, ReadNoRateRevision>>
      [] Scenario = "zero" -> ZeroCalls
      [] Scenario = "negative-lookback" ->
           <<ReadNegativeLookback, ReadPriced, WriteNegativeLookback, WritePriced>>
      [] Scenario = "missing-digest" -> MissingDigestCalls
      [] Scenario = "digest-mismatch" -> DigestMismatchCalls
      [] OTHER -> <<ReadBoundary, ReadAbove, ReadBelow>>

CallLimit == Len(Calls)

VARIABLE phase, call, history, public_result, consumer_result, publication

vars == <<phase, call, history, public_result, consumer_result, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ history = <<>>
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ LET input == Calls[call]
           conflict == Scenario \in ConflictScenarios
                        /\ call = 2
                        /\ SameIdentity(Calls[1], input)
                        /\ ~SameObservation(Calls[1], input)
           conflict_result == IF conflict THEN ConflictResult(input) ELSE Result(input)
        IN /\ history' = IF conflict
                          THEN <<ConflictResult(Calls[1]), ConflictResult(input)>>
                          ELSE Append(history, Result(input))
           /\ public_result' = conflict_result
           /\ consumer_result' = ConsumeResult(public_result')
           /\ publication' = (IF ((Scenario = "happy" \/ Scenario = "aggregate-overflow")
                                  /\ call = CallLimit)
                              THEN IF Scenario = "happy"
                                   THEN ReportBatchPublication(history')
                                   ELSE PricedPairAggregate(ReadOverflowPriced,
                                                            WriteOverflowPriced).publication
                              ELSE IF conflict
                                   THEN <<>>
                                   ELSE IF (consumer_result').classification = "priced"
                                        THEN <<ConsumePublication(consumer_result')>> ELSE <<>>)
           /\ phase' = (IF call = CallLimit THEN "done" ELSE "ready")
           /\ call' = (IF call = CallLimit THEN call ELSE call + 1)

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

HappyFinalBatchIsAuthenticated ==
    (Scenario = "happy" /\ phase = "done" =>
        publication = ReportBatchPublication(history)
        /\ ReportBatchCalls(history) = <<
             [check |-> "excess-read-units", classification |-> "priced", savings |-> 131400],
             [check |-> "excess-write-units", classification |-> "priced", savings |-> 98550]>>
        /\ publication[1].check = "excess-read-units"
        /\ publication[1].savings = 131400
        /\ publication[2].check = "excess-write-units"
        /\ publication[2].savings = 98550)

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Len(history) <= CallLimit
    /\ public_result \in {Result(i) : i \in AllInputs} \cup
         {ConflictResult(i) : i \in AllInputs} \cup {NoResult}
    /\ consumer_result \in {ConsumeResult(i) : i \in {Result(j) : j \in AllInputs} \cup
        {ConflictResult(j) : j \in AllInputs}} \cup {ConsumeResult(NoResult)}
    /\ publication \in ({<<>>} \cup {<<ReportPublication(i)>> : i \in AllInputs}
       \cup {ReportBatchPublication(<<Result(ReadPriced),
                                     Result(WritePriced)>>)})


DigestMismatchRejected ==
    /\ Classify(ReadDigestMismatch) = "invalid-binding"
    /\ PricedSavings(ReadDigestMismatch) = 0
    /\ Result(ReadDigestMismatch).classification = "invalid-binding"
    /\ Classify(WriteDigestMismatch) = "invalid-binding"
    /\ PricedSavings(WriteDigestMismatch) = 0
    /\ Result(WriteDigestMismatch).classification = "invalid-binding"
    /\ (Scenario = "digest-mismatch" /\ phase = "done" =>
        /\ history = <<Result(ReadPriced), Result(ReadDigestMismatch), Result(ReadPriced),
                       Result(WritePriced), Result(WriteDigestMismatch), Result(WritePriced)>>
        /\ history[2].savings = 0
        /\ history[5].savings = 0
        /\ public_result = history[6]
        /\ publication = <<ReportPublication(WritePriced)>>)

MissingDigestRejected ==
    /\ Classify(ReadMissingDigest) = "missing-deployed-identity"
    /\ PricedSavings(ReadMissingDigest) = 0
    /\ Classify(WriteMissingDigest) = "missing-deployed-identity"
    /\ PricedSavings(WriteMissingDigest) = 0
    /\ Result(ReadMissingDigest).classification = "missing-deployed-identity"
    /\ Result(WriteMissingDigest).classification = "missing-deployed-identity"
    /\ (Scenario = "missing-digest" /\ phase = "done" =>
        /\ history[1] = Result(ReadPriced)
        /\ history[1].classification = "priced"
        /\ history[2] = Result(ReadMissingDigest)
        /\ history[2].classification = "missing-deployed-identity"
        /\ history[2].savings = 0
        /\ history[3] = Result(ReadPriced)
        /\ history[3].classification = "priced"
        /\ history[3].savings = 131400
        /\ public_result = history[3]
        /\ consumer_result = ConsumeResult(history[3])
        /\ publication = <<ReportPublication(ReadPriced)>>)

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
        (Classify(input) # "not-eligible" =>
            (input.check = "excess-read-units" => input.ev.dimension = "read")
            /\ (input.check = "excess-write-units" => input.ev.dimension = "write"))
    /\ Classify(ReadAsWrite) = "not-eligible"
    /\ Classify(WriteAsRead) = "not-eligible"
    /\ Classify(ReadOnDemand) = "not-eligible"
    /\ Classify(WriteOnDemand) = "not-eligible"
    /\ Classify(ReadPriced) = "priced"
    /\ Classify(WritePriced) = "priced"
    /\ Classify(ReadPricedAt2) = "priced"
    /\ MonthlyCost(ReadPricedAt2) = 262800
    /\ MonthlyCost(ReadPriced) = 131400
    /\ MonthlyCost(WritePriced) = 98550
    /\ Classify(WritePricedDistinct) = "priced"
    /\ MonthlyCost(WritePricedDistinct) = 219000
    /\ Classify(ReadLongSample) = "priced"
    /\ MonthlyCost(ReadLongSample) = 131400

ThresholdEitherSide ==
    /\ MonthlyCost(ReadBoundary) = 7300
    /\ Classify(ReadMissingDigest) = "missing-deployed-identity"
    /\ Classify(WriteMissingDigest) = "missing-deployed-identity"
    /\ PricedSavings(ReadMissingDigest) = 0
    /\ PricedSavings(WriteMissingDigest) = 0
    /\ Classify(ReadBoundary) = "priced"
    /\ MonthlyCost(WriteBoundary) = 7300
    /\ Classify(WriteBoundary) = "priced"
    /\ Classify(ReadAbove) = "priced"
    /\ Classify(ReadBelow) = "below-threshold"
    /\ Classify(WriteBelow) = "below-threshold"
    /\ PricedSavings(ReadBelow) = 0
    /\ PricedSavings(WriteBelow) = 0
    /\ \A input \in AllInputs :
        (Classify(input) = "priced" <=>
            (input.ev.dimension = (IF input.check = "excess-read-units"
                                   THEN "read" ELSE "write")
             /\ input.ev.digest = input.binding.resource.digest
             /\ ~input.ev.on_demand
             /\ RequiredPresent(input)
             /\ input.ev.hours > 0
             /\ input.ev.lookback > 0
             /\ QuantitiesValid(input)
             /\ input.ev.hours >= input.ev.lookback
             /\ (IF input.ev.dimension = "read"
                 THEN input.rates.readKnown ELSE input.rates.writeKnown)
             /\ (IF input.ev.dimension = "read"
                 THEN input.rates.readRate ELSE input.rates.writeRate) >= 0
             /\ BindingShapeValid(input.binding)
             /\ FullBindingMatches(input.binding, ExpectedBinding(input.check))
             /\ MonthlyCost(input) > 0
             /\ MonthlyCost(input) >= input.threshold))

NegativeLookbackRejected ==
    /\ Classify(ReadNegativeLookback) = "invalid-quantity"
    /\ PricedSavings(ReadNegativeLookback) = 0
    /\ Classify(WriteNegativeLookback) = "invalid-quantity"
    /\ PricedSavings(WriteNegativeLookback) = 0
    /\ Classify(ReadShortLookback) = "missing-observation-hours"
    /\ Classify(WriteShortLookback) = "missing-observation-hours"
    /\ Classify(ReadZeroLookback) = "missing-lookback-hours"

ZeroHoursRejected ==
    /\ Classify(ReadZeroHours) = "not-assessed" /\ PricedSavings(ReadZeroHours) = 0
    /\ Classify(ReadZeroLookback) = "missing-lookback-hours"
    /\ PricedSavings(ReadZeroLookback) = 0
    /\ Classify(ReadZeroHoursAndLookback) = "not-assessed"
    /\ PricedSavings(ReadZeroHoursAndLookback) = 0
    /\ Classify(WriteZeroHours) = "not-assessed" /\ PricedSavings(WriteZeroHours) = 0
    /\ Classify(WriteZeroLookback) = "missing-lookback-hours"
    /\ PricedSavings(WriteZeroLookback) = 0
    /\ Classify(WriteZeroHoursAndLookback) = "not-assessed"
    /\ PricedSavings(WriteZeroHoursAndLookback) = 0

NotAssessedHasNoSavings ==
    /\ Classify(ReadMissingDigest) = "missing-deployed-identity"
    /\ PricedSavings(ReadMissingDigest) = 0
    /\ Classify(WriteMissingDigest) = "missing-deployed-identity"
    /\ PricedSavings(WriteMissingDigest) = 0
    /\ Classify(ReadNoRate) = "not-assessed" /\ PricedSavings(ReadNoRate) = 0
    /\ Classify(WriteNoRate) = "not-assessed" /\ PricedSavings(WriteNoRate) = 0
    /\ Classify(ReadNegativeRate) = "not-assessed"
    /\ Classify(ReadShortLookback) = "missing-observation-hours"
    /\ Classify(WriteShortLookback) = "missing-observation-hours"
    /\ Classify(ReadNoProvisioned) = "not-assessed"
    /\ Classify(ReadNoConsumed) = "not-assessed"
    /\ Classify(ReadNoHours) = "not-assessed"
    /\ Classify(ReadNoLookback) = "not-assessed"
    /\ Classify(ReadZeroHours) = "not-assessed"
    /\ Classify(ReadZeroLookback) = "missing-lookback-hours"
    /\ Classify(ReadZeroHoursAndLookback) = "not-assessed"
    /\ \A input \in AllInputs :
        (Classify(input) \in NotAssessedClasses => PricedSavings(input) = 0)

BindingIdentityIsolated ==
    /\ FullBindingMatches(ReadPriced.binding, ReadBinding)
    /\ FullBindingMatches(WritePriced.binding, WriteBinding)
    /\ \A input \in BindingAdverseInputs :
        /\ RequiredPresent(input)
        /\ (IF input.ev.dimension = "read"
            THEN input.rates.readKnown ELSE input.rates.writeKnown)
        /\ (IF input.ev.dimension = "read"
            THEN input.rates.readRate ELSE input.rates.writeRate) >= 0
        /\ ~FullBindingMatches(input.binding, ExpectedBinding(input.check))
        /\ Classify(input) = "not-assessed"
        /\ PricedSavings(input) = 0
        /\ Result(input).binding = input.binding

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ (Scenario \in ConflictScenarios /\ phase = "done" => Len(history) = 2)
    /\ (Scenario \in ConflictScenarios /\ phase = "done" =>
        history[1] = ConflictResult(Calls[1]))
    /\ (Scenario \in ConflictScenarios /\ phase = "done" =>
        history[2] = ConflictResult(Calls[2]))
    /\ (Scenario \notin ConflictScenarios =>
        \A i \in 1..Len(history) : history[i] = Result(Calls[i]))
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Scenario = "missing-digest" /\ phase = "done" =>
        history = <<Result(ReadPriced), Result(ReadMissingDigest), Result(ReadPriced)>>)
    /\ (Scenario = "digest-mismatch" /\ phase = "done" =>
        /\ history = <<Result(ReadPriced), Result(ReadDigestMismatch), Result(ReadPriced),
                       Result(WritePriced), Result(WriteDigestMismatch), Result(WritePriced)>>
        /\ history[2].classification = "invalid-binding"
        /\ history[2].savings = 0
        /\ history[3].classification = "priced"
        /\ history[5].classification = "invalid-binding"
        /\ history[5].savings = 0
        /\ history[6].classification = "priced"
        /\ public_result = history[6]
        /\ publication = <<ReportPublication(WritePriced)>>)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ (Scenario = "rate-revision" /\ phase = "done" =>
        /\ public_result.classification = "priced"
        /\ public_result.savings = 131400)
    /\ (Scenario = "rate-invalidation" /\ phase = "done" =>
        /\ public_result.classification = "not-assessed"
        /\ public_result.savings = 0)
    /\ (Scenario = "temporal-conflict" /\ phase = "done" =>
        publication = <<>>)

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = ConsumeResult(public_result)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ (Len(history) > 0 => consumer_result = ConsumeResult(history[Len(history)]))

NoUnverifiedPublication ==
    /\ (consumer_result.classification # "priced" => publication = <<>>)
    /\ (consumer_result.classification = "priced" => consumer_result.savings > 0)
    /\ ((consumer_result.classification = "priced" =>
         publication = <<ConsumePublication(consumer_result)>>)
        \/ (Scenario = "happy" /\ phase = "done" =>
            publication = ReportBatchPublication(history)))
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

RateRevisionWitness ==
    /\ Scenario = "rate-revision"
    /\ phase = "done"
    /\ history[1].classification = "priced"
    /\ history[1].savings = 131400
    /\ history[2].classification = "priced"
    /\ history[2].savings = 262800
    /\ public_result = history[2]
    /\ consumer_result = ConsumeResult(history[2])
    /\ publication = <<ReportPublication(ReadPricedAt2)>>

RateInvalidationWitness ==
    /\ Scenario = "rate-invalidation"
    /\ phase = "done"
    /\ history[1].classification = "priced"
    /\ history[1].savings = 65700
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = ConsumeResult(history[2])
    /\ publication = <<>>

TemporalConflictWitness ==
    /\ Scenario \in ConflictScenarios
    /\ phase = "done"
    /\ Len(history) = 2
    /\ SameIdentity(Calls[1], Calls[2])
    /\ ~SameObservation(Calls[1], Calls[2])
    /\ history[1] = ConflictResult(Calls[1])
    /\ history[2] = ConflictResult(Calls[2])
    /\ history[1].classification = "conflicting-duplicate"
    /\ history[2].classification = "conflicting-duplicate"
    /\ history[1].savings = 0
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = ConsumeResult(history[2])
    /\ publication = <<>>

AggregateOverflowEvidence ==
    LET overflowResult == PricedPairAggregate(ReadOverflowPriced, WriteOverflowPriced)
        recoveryResult == PricedPairAggregate(ReadBoundary, WriteBoundary)
    IN /\ Classify(ReadOverflowPriced) = "priced"
       /\ Classify(WriteOverflowPriced) = "priced"
       /\ MonthlyCost(ReadOverflowPriced) = OverflowMonthly
       /\ MonthlyCost(WriteOverflowPriced) = OverflowWriteMonthly
       /\ OverflowMonthly <= ModelMaxCost
       /\ OverflowWriteMonthly <= ModelMaxCost
       /\ OverflowMonthly + OverflowWriteMonthly > ModelMaxCost
       /\ overflowResult.status = "overflow"
       /\ overflowResult.total = 0
       /\ overflowResult.publication = <<>>
       /\ Classify(ReadBoundary) = "priced"
       /\ Classify(WriteBoundary) = "priced"
       /\ recoveryResult.status = "ok"
       /\ recoveryResult.total = 14600
       /\ Len(recoveryResult.publication) = 2

AggregateOverflowWitness ==
    /\ Scenario = "aggregate-overflow"
    /\ phase = "done"
    /\ AggregateOverflowEvidence
    /\ Len(history) = 2
    /\ history = <<Result(ReadOverflowPriced), Result(WriteOverflowPriced)>>
    /\ history[1].classification = "priced"
    /\ history[1].savings = OverflowMonthly
    /\ history[2].classification = "priced"
    /\ history[2].savings = OverflowWriteMonthly
    /\ public_result = history[2]
    /\ consumer_result = ConsumeResult(history[2])
    /\ publication = <<>>

DigestMismatchWitness ==
    /\ Scenario = "digest-mismatch"
    /\ phase = "done"
    /\ history = <<Result(ReadPriced), Result(ReadDigestMismatch), Result(ReadPriced),
                   Result(WritePriced), Result(WriteDigestMismatch), Result(WritePriced)>>
    /\ history[2].classification = "invalid-binding"
    /\ history[2].savings = 0
    /\ history[5].classification = "invalid-binding"
    /\ history[5].savings = 0
    /\ public_result = history[6]
    /\ consumer_result = ConsumeResult(history[6])
    /\ publication = <<ReportPublication(WritePriced)>>

MissingDigestWitness ==
    /\ Scenario = "missing-digest"
    /\ phase = "done"
    /\ history = <<Result(ReadPriced), Result(ReadMissingDigest), Result(ReadPriced)>>
    /\ history[2].classification = "missing-deployed-identity"
    /\ history[2].savings = 0
    /\ history[3].classification = "priced"
    /\ history[3].savings = 131400
    /\ public_result = history[3]
    /\ consumer_result = ConsumeResult(history[3])
    /\ publication = <<ReportPublication(ReadPriced)>>

NegativeLookbackWitness ==
    /\ Scenario = "negative-lookback"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1].classification = "invalid-quantity" /\ history[1].savings = 0
    /\ history[2] = Result(ReadPriced)
    /\ history[2].classification = "priced"
    /\ history[3].classification = "invalid-quantity" /\ history[3].savings = 0
    /\ history[4] = Result(WritePriced)
    /\ history[4].classification = "priced"
    /\ public_result = history[4]
    /\ consumer_result = ConsumeResult(history[4])
    /\ publication = <<ConsumePublication(consumer_result)>>
    /\ Len(publication) = 1
    /\ publication[1].savings = 98550

ZeroWitness ==
    /\ Scenario = "zero"
    /\ phase = "done"
    /\ Len(history) = 8
    /\ history[1].classification = "not-assessed" /\ history[1].savings = 0
    /\ history[2].classification = "missing-lookback-hours" /\ history[2].savings = 0
    /\ history[3].classification = "not-assessed" /\ history[3].savings = 0
    /\ history[4].classification = "not-assessed" /\ history[4].savings = 0
    /\ history[5].classification = "missing-lookback-hours" /\ history[5].savings = 0
    /\ history[6].classification = "not-assessed" /\ history[6].savings = 0
    /\ history[7] = Result(ReadPriced)
    /\ history[7].classification = "priced" /\ history[7].savings = 131400
    /\ history[8] = Result(WritePriced)
    /\ history[8].classification = "priced" /\ history[8].savings = 98550
    /\ public_result = history[8]
    /\ consumer_result = ConsumeResult(history[8])
    /\ publication = <<ReportPublication(WritePriced)>>

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].savings # history[2].savings
    /\ ReportBatchSavings(history) = <<131400, 98550>>
    /\ ReportBatchCalls(history) = <<
         [check |-> "excess-read-units", classification |-> "priced", savings |-> 131400],
         [check |-> "excess-write-units", classification |-> "priced", savings |-> 98550]>>
    /\ ReportBatchPublication(history)[1].savings = history[1].savings
    /\ ReportBatchPublication(history)[2].savings = history[2].savings
    /\ history[1] = Result(ReadPriced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = (100 - 10) * 730 * 2
    /\ history[2] = Result(WritePriced)
    /\ history[2].classification = "priced"
    /\ history[2].savings = (50 - 5) * 730 * 3
    /\ public_result = history[2]
    /\ consumer_result = ConsumeResult(history[2])
    /\ publication = ReportBatchPublication(history)

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 14
    /\ history[1].classification = "priced" /\ history[1].savings = 131400
    /\ history[2].classification = "not-assessed" /\ history[2].savings = 0
    /\ history[3].classification = "missing-observation-hours" /\ history[3].savings = 0
    /\ history[4].classification = "missing-observation-hours" /\ history[4].savings = 0
    /\ history[5].classification = "not-assessed" /\ history[5].savings = 0
    /\ history[6].classification = "not-assessed" /\ history[6].savings = 0
    /\ history[7].classification = "not-assessed" /\ history[7].savings = 0
    /\ history[8].classification = "not-assessed" /\ history[8].savings = 0
    /\ history[9].classification = "not-assessed" /\ history[9].savings = 0
    /\ history[10].classification = "not-eligible"
    /\ history[11].classification = "not-eligible"
    /\ history[12].classification = "not-eligible"
    /\ history[13].classification = "not-eligible"
    \* Recovery: the accepted case repeats and publishes again, so no stale
    \* rejected state sticks to the subject.
    /\ history[14] = Result(ReadPriced)
    /\ history[14].classification = "priced" /\ history[14].savings = 131400
    /\ public_result = history[14]
    /\ consumer_result = ConsumeResult(history[14])
    /\ publication = <<ReportPublication(ReadPriced)>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1].classification = "priced" /\ history[1].savings = Threshold
    /\ history[2].classification = "priced" /\ history[2].savings = 8030
    /\ history[3].classification = "below-threshold" /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = ConsumeResult(history[3])
    /\ publication = <<>>

BindingWitness ==
    /\ Scenario = "binding"
    /\ phase = "done"
    /\ Len(history) = Len(BindingCalls)
    /\ \A i \in 1..Len(BindingCalls) :
        /\ history[i] = Result(BindingCalls[i])
        /\ history[i].classification = "not-assessed"
        /\ history[i].savings = 0
        /\ history[i].binding = BindingCalls[i].binding
        /\ ~FullBindingMatches(history[i].binding,
                               ExpectedBinding(BindingCalls[i].check))
    /\ public_result = history[Len(history)]
    /\ consumer_result = ConsumeResult(history[Len(history)])
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedBinding == ~BindingWitness
NotReachedConflictValidFirst == ~TemporalConflictWitness
NotReachedConflictInvalidFirst == ~TemporalConflictWitness
NotReachedRateRevision == ~RateRevisionWitness
NotReachedRateInvalidation == ~RateInvalidationWitness
NotReachedZero == ~ZeroWitness
NotReachedNegativeLookback == ~NegativeLookbackWitness
NotReachedMissingDigest == ~MissingDigestWitness
NotReachedDigestMismatch == ~DigestMismatchWitness
NotReachedAggregateOverflow == ~AggregateOverflowWitness

=============================================================================
