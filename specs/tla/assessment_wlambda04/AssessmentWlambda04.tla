---- MODULE AssessmentWlambda04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "binding", "binding-recovery"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwlambda04"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"high-retry-spend", "recursive-invocation-cost"}

CheckIDs == [check \in Checks |->
                IF check = "high-retry-spend"
                THEN "wlambda04.high_retry_spend"
                ELSE "wlambda04.recursive_invocation_cost"]
Kinds == {"AWS::Lambda::Function", "other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -999999
QuantityDomain == {Missing, -1, 0, 9, 10, 11, 100, 9999, 10000, 12000, 1000000}
LookbackDomain == {Missing, -1, 0, 6, 7, 29, 30}
RateDomain == {Missing, -1, 1, 1000, 100000000}
ObservationDomain == {"observed", "absent", "unknown"}
Threshold == 10000000
RetentionPolicy == [min_lookback_days |-> 7, retention_days |-> 30]

Base(check, kind, retries, retry_qty, recursion, rec_qty, lookback, rate) ==
    [check |-> check, kind |-> kind,
     retries_observed |-> retries, retry_qty |-> retry_qty,
     recursion_observed |-> recursion, rec_qty |-> rec_qty,
     lookback |-> lookback, rate |-> rate, threshold |-> Threshold,
     policy |-> RetentionPolicy,
     deployed_identity |-> 7,
     resource_digest |-> 7,
     retry_count |-> IF retries = "observed" THEN 1000 ELSE 0,
     recursive_cycles |-> IF recursion = "observed" THEN 500 ELSE 0,
     resource |-> [account |-> "123456789012", region |-> "us-east-1",
                   kind |-> kind, id |-> "fn-0abc1234"],
     source |-> "lambda:telemetry", bound_source |-> "lambda:telemetry",
     stable_id |-> 11, bound_stable_id |-> 11,
     evidence_reference |-> 13, bound_evidence_reference |-> 13,
     evidence |-> check, period |-> lookback, bound_period |-> lookback]

RetryPriced == Base("high-retry-spend", "AWS::Lambda::Function", "observed", 10000, "absent", Missing, 30, 1000)
RetryOtherAccount == [RetryPriced EXCEPT !.resource.account = "210987654321"]
RetryZeroCount == [RetryPriced EXCEPT !.retry_count = 0]
RecursionPriced == Base("recursive-invocation-cost", "AWS::Lambda::Function", "absent", Missing, "observed", 12000, 30, 1000)
RecursionZeroCycles == [RecursionPriced EXCEPT !.recursive_cycles = 0]
AtThreshold == Base("high-retry-spend", "AWS::Lambda::Function", "observed", 10000, "absent", Missing, 30, 1000)
Below == [AtThreshold EXCEPT !.retry_qty = 9999]
NoLookback == [RetryPriced EXCEPT !.lookback = Missing, !.period = 30, !.bound_period = 30]
NoRetryLookback == [RetryPriced EXCEPT !.lookback = Missing, !.period = 30, !.bound_period = 30]
NoRecursionLookback == [RecursionPriced EXCEPT !.lookback = Missing, !.period = 30, !.bound_period = 30]
ShortLookback == [RetryPriced EXCEPT !.lookback = 6, !.period = 6, !.bound_period = 6]
NegativeLookback == [RetryPriced EXCEPT !.lookback = -1]
Young == [RetryPriced EXCEPT !.lookback = 29, !.period = 29, !.bound_period = 29]
NoRate == [RetryPriced EXCEPT !.rate = Missing]
NoRetryQty == [RetryPriced EXCEPT !.retry_qty = Missing]
NoRecQty == [RecursionPriced EXCEPT !.rec_qty = Missing]
NegativeQty == [RetryPriced EXCEPT !.retry_qty = -1]
NegativeRate == [RetryPriced EXCEPT !.rate = -1]
ZeroCost == [RetryPriced EXCEPT !.retry_qty = 0]
RetriesAbsent == [RetryPriced EXCEPT !.retries_observed = "absent"]
RecursionAbsent == [RecursionPriced EXCEPT !.recursion_observed = "absent"]
RetriesUnknown == [RetryPriced EXCEPT !.retries_observed = "unknown"]
RecursionUnknown == [RecursionPriced EXCEPT !.recursion_observed = "unknown"]
OtherKind == [RetryPriced EXCEPT !.kind = "other"]
NoIdentity == [RetryPriced EXCEPT !.deployed_identity = Missing]
RetryNoIdentity == [RetryPriced EXCEPT !.deployed_identity = Missing]
RecursionNoIdentity == [RecursionPriced EXCEPT !.deployed_identity = Missing]
MismatchedIdentity(base) == [base EXCEPT !.deployed_identity = 99]
RetryMismatchedIdentity == MismatchedIdentity(RetryPriced)
RecursionMismatchedIdentity == MismatchedIdentity(RecursionPriced)

RetryPeriodAdverse == [RetryPriced EXCEPT !.lookback = 30, !.period = 29, !.bound_period = 29]
RecursionPeriodAdverse == [RecursionPriced EXCEPT !.lookback = 30, !.period = 29, !.bound_period = 29]

BindingAdverse(base) ==
    [base EXCEPT !.evidence = "tampered",
                  !.bound_source = "wrong-source",
                  !.bound_stable_id = 99,
                  !.bound_evidence_reference = 99]

RetryTampered == BindingAdverse(RetryPriced)
RecursionTampered == BindingAdverse(RecursionPriced)
OtherKindTampered == BindingAdverse(OtherKind)

AllInputs == {RetryPriced, RetryOtherAccount, RecursionPriced, RetryZeroCount, RecursionZeroCycles, Below, NoLookback, NoRetryLookback, NoRecursionLookback, ShortLookback,
              NegativeLookback, Young, NoRate, NoRetryQty, NoRecQty,
              NegativeQty, NegativeRate, ZeroCost, RetriesAbsent,
              RecursionAbsent, RetriesUnknown, RecursionUnknown, OtherKind, NoIdentity,
              RetryTampered, RecursionTampered,
              OtherKindTampered, RetryPeriodAdverse, RecursionPeriodAdverse,
              RetryMismatchedIdentity, RecursionMismatchedIdentity,
              RetryNoIdentity, RecursionNoIdentity}
BindingCalls == <<RetryPriced, RetryTampered, RetryPriced,
                  RetryPeriodAdverse, RetryPriced,
                  RecursionPriced, RecursionTampered, RecursionPriced>>
BindingRecoveryCalls == <<RetryPriced, RetryTampered, RetryPriced,
                          RetryPeriodAdverse, RetryPriced,
                          RecursionPriced, RecursionTampered, RecursionPriced>>

Calls == CASE Scenario = "happy" -> <<RetryPriced, RecursionPriced>>
          [] Scenario = "failure" ->
               <<RetryPriced, NoLookback, RetryPriced, NoRetryQty, NoRate,
                 ZeroCost, Young, OtherKind, RecursionAbsent,
                 RecursionPriced>>
          [] Scenario = "binding" -> BindingCalls
          [] Scenario = "binding-recovery" -> BindingRecoveryCalls
          [] OTHER -> <<AtThreshold, Below>>

CallLimit == Len(Calls)

BindingMatches(input) ==
    /\ input.source = input.bound_source
    /\ input.stable_id = input.bound_stable_id
    /\ input.evidence_reference = input.bound_evidence_reference
    /\ input.period = input.bound_period

ObservationBindingValid(input) ==
    /\ BindingMatches(input)
    /\ input.deployed_identity = input.resource_digest
    /\ input.evidence = input.check
    /\ (input.lookback = Missing \/ input.period = input.lookback)

CountValid(input) ==
    IF input.check = "high-retry-spend"
    THEN input.retry_count > 0
    ELSE input.recursive_cycles > 0

SignalEligible(input) ==
    /\ input.kind = "AWS::Lambda::Function"
     /\ IF input.check = "high-retry-spend"
       THEN input.retries_observed = "observed"
       ELSE input.recursion_observed = "observed"

SignalChecked(input) ==
    IF input.check = "high-retry-spend"
     THEN input.retry_qty ELSE input.rec_qty

RequiredPresent(input) ==
    /\ input.lookback >= 0
    /\ input.lookback # Missing
    /\ input.lookback >= input.policy.min_lookback_days
    /\ input.rate >= 0
    /\ input.retry_qty >= 0 \/ input.retry_qty = Missing
    /\ input.rec_qty >= 0 \/ input.rec_qty = Missing
    /\ SignalChecked(input) >= 0
    /\ SignalChecked(input) # Missing

Cost(input) == SignalChecked(input) * input.rate

Classify(input) ==
    IF input.kind # "AWS::Lambda::Function" THEN "not-eligible"
    ELSE IF input.deployed_identity < 0 THEN "not-assessed"
    ELSE IF input.deployed_identity # input.resource_digest THEN "not-assessed"
    ELSE IF ~ObservationBindingValid(input) THEN "not-assessed"
    ELSE IF input.check = "high-retry-spend" /\ input.retries_observed = "unknown" THEN "not-assessed"
    ELSE IF input.check = "recursive-invocation-cost" /\ input.recursion_observed = "unknown" THEN "not-assessed"
    ELSE IF ~SignalEligible(input) THEN "not-eligible"
    ELSE IF ~CountValid(input) THEN "not-assessed"
    ELSE IF ~RequiredPresent(input) THEN "not-assessed"
    ELSE IF input.lookback < input.policy.retention_days THEN "not-eligible"
    ELSE IF Cost(input) <= 0 \/ Cost(input) < input.threshold THEN "below-threshold"
    ELSE "priced"

Reason(input) ==
    IF Classify(input) = "not-assessed"
     THEN IF input.kind = "AWS::Lambda::Function" /\ input.deployed_identity < 0 THEN "missing-identity"
         ELSE IF input.lookback # Missing /\ input.lookback # input.period THEN "invalid-period"
         ELSE IF ~ObservationBindingValid(input) THEN "invalid-binding"
         ELSE IF input.kind = "AWS::Lambda::Function" /\ input.check = "high-retry-spend" /\ input.retries_observed = "unknown" THEN "missing-observation"
         ELSE IF input.kind = "AWS::Lambda::Function" /\ input.check = "recursive-invocation-cost" /\ input.recursion_observed = "unknown" THEN "missing-observation"
         ELSE IF input.kind = "AWS::Lambda::Function" /\ ~SignalEligible(input) THEN "not-eligible"
         ELSE IF input.kind = "AWS::Lambda::Function" /\ ~CountValid(input) THEN "invalid-signal-count"
         ELSE IF input.kind = "AWS::Lambda::Function" /\ ~RequiredPresent(input)
              THEN IF input.lookback = Missing THEN "missing-lookback"
                   ELSE IF input.lookback < 0 \/ input.lookback < input.policy.min_lookback_days
                        THEN "invalid-lookback"
                   ELSE IF input.lookback # input.period THEN "invalid-period"
                   ELSE IF SignalChecked(input) = Missing THEN "missing-quantity"
                   ELSE IF input.rate = Missing \/ input.rate < 0 THEN "missing-rate"
                   ELSE "invalid-quantity"
         ELSE IF input.lookback # Missing /\ input.lookback # input.period THEN "invalid-period"
         ELSE IF ~ObservationBindingValid(input) THEN "invalid-binding"
         ELSE "invalid-quantity"
    ELSE IF Classify(input) = "below-threshold" THEN "below-threshold"
    ELSE IF Classify(input) = "not-eligible" THEN "not-eligible"
    ELSE "priced"

Savings(input) == IF Classify(input) = "priced" THEN Cost(input) ELSE 0

Result(input) == [check |-> input.check, classification |-> Classify(input),
                  reason |-> Reason(input), savings |-> Savings(input),
                  evidence |-> input.evidence, period |-> input.period]

ModelConsumerProject(result) ==
    [check |-> result.check,
     classification |-> result.classification,
     reason |-> result.reason,
     savings |-> IF result.classification = "priced" THEN result.savings ELSE 0,
     evidence |-> result.evidence,
     period |-> result.period]


NoResult == [check |-> "none", classification |-> "not-eligible",
             reason |-> "none", savings |-> 0, evidence |-> "none",
             period |-> 0]
Publication(input) == [check |-> input.check, savings |-> Savings(input),
                       evidence |-> input.evidence, period |-> input.period]

SameAssessmentKey(first, second) ==
    /\ first.check = second.check
    /\ first.resource = second.resource

SelectDuplicate(first, second) ==
    IF SameAssessmentKey(first, second)
       /\ ObservationBindingValid(second)
       /\ (~ObservationBindingValid(first)
          \/ (Classify(first) # "priced" /\ Classify(second) = "priced")
          \/ (Classify(first) = "priced"
              /\ (Classify(second) = "not-assessed" \/ Classify(second) = "not-eligible")))
    THEN second
    ELSE first

BatchResults(first, second) ==
    IF SameAssessmentKey(first, second)
    THEN <<Result(SelectDuplicate(first, second))>>
    ELSE <<Result(first), Result(second)>>

SameBatchDedupSemantics ==
    /\ RetryPriced.resource # RetryOtherAccount.resource
    /\ BatchResults(RetryPriced, RetryOtherAccount)
       = <<Result(RetryPriced), Result(RetryOtherAccount)>>
    /\ BatchResults(RetryPriced, NoLookback) = <<Result(NoLookback)>>
    /\ BatchResults(NoLookback, RetryPriced) = <<Result(RetryPriced)>>
    /\ BatchResults(RetryPriced, RetriesUnknown) = <<Result(RetriesUnknown)>>
    /\ BatchResults(RetriesUnknown, RetryPriced) = <<Result(RetryPriced)>>
    /\ BatchResults(RecursionPriced, RecursionUnknown) = <<Result(RecursionUnknown)>>
    /\ BatchResults(RecursionUnknown, RecursionPriced) = <<Result(RecursionPriced)>>
    /\ BatchResults(RetryTampered, RetryPriced) = <<Result(RetryPriced)>>
    /\ BatchResults(RetryPriced, RetryTampered) = <<Result(RetryPriced)>>
    /\ BatchResults(RetryPriced, RecursionPriced)
       = <<Result(RetryPriced), Result(RecursionPriced)>>

VARIABLES phase, call, public_result, modeled_consumer_result, history, publication, publication_history
vars == <<phase, call, public_result, modeled_consumer_result, history, publication, publication_history>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ modeled_consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ publication_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
       IN /\ public_result' = Result(input)
          /\ modeled_consumer_result' = ModelConsumerProject(Result(input))
          /\ history' = Append(history, Result(input))
          /\ publication' = IF Classify(input) = "priced"
                            THEN <<Publication(input)>> ELSE <<>>
          /\ publication_history' = Append(
                 publication_history,
                 IF Classify(input) = "priced" THEN <<Publication(input)>> ELSE <<>>)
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
    /\ public_result \in {NoResult} \cup {Result(i) : i \in AllInputs}
    /\ modeled_consumer_result \in {NoResult} \cup {ModelConsumerProject(Result(i)) : i \in AllInputs}
    /\ history \in Seq({Result(i) : i \in AllInputs})
    /\ publication \in {<<>>} \cup {<<Publication(i)>> : i \in AllInputs}
    /\ publication_history \in Seq({<<>>} \cup {<<Publication(i)>> : i \in AllInputs})
    /\ Len(publication_history) = Len(history)
    /\ \A i \in 1..Len(publication_history):
        publication_history[i] = IF Classify(Calls[i]) = "priced"
                                 THEN <<Publication(Calls[i])>> ELSE <<>>
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.retry_qty \in QuantityDomain
        /\ input.rec_qty \in QuantityDomain
        /\ input.lookback \in LookbackDomain
        /\ input.rate \in RateDomain
        /\ input.retries_observed \in ObservationDomain
        /\ input.recursion_observed \in ObservationDomain

EvidenceTypes ==
    /\ RetryPriced.check # RecursionPriced.check
    /\ CheckIDs[RetryPriced.check] # CheckIDs[RecursionPriced.check]
    /\ RetryPriced.evidence # RecursionPriced.evidence
    /\ RetryPriced.retries_observed = "observed"
    /\ RetryPriced.recursion_observed = "absent"
    /\ RecursionPriced.recursion_observed = "observed"
    /\ RecursionPriced.retries_observed = "absent"
    /\ NoRetryQty.retry_qty = Missing
    /\ NoRecQty.rec_qty = Missing
    /\ NoLookback.lookback = Missing
    /\ ShortLookback.lookback = 6
    /\ Below.retry_qty = 9999

PositiveSignalCounts ==
    /\ Classify(RetryZeroCount) = "not-assessed"
    /\ Reason(RetryZeroCount) = "invalid-signal-count"
    /\ Classify(RecursionZeroCycles) = "not-assessed"
    /\ Reason(RecursionZeroCycles) = "invalid-signal-count"
    /\ Savings(RetryZeroCount) = 0
    /\ Savings(RecursionZeroCycles) = 0

EligibilityIsolatesCheck ==
    /\ Classify(RetryPriced) = "priced"
    /\ Classify(RecursionPriced) = "priced"
    /\ Classify(OtherKind) = "not-eligible"
    /\ Classify(RetriesAbsent) = "not-eligible"
    /\ Classify(RecursionAbsent) = "not-eligible"
    /\ \A input \in AllInputs :
        Classify(input) # "not-eligible" => input.kind = "AWS::Lambda::Function"
    /\ RetryPriced.check # RecursionPriced.check

ThresholdEitherSide ==
    /\ Classify(AtThreshold) = "priced" /\ Savings(AtThreshold) = Threshold
    /\ Classify(Below) = "below-threshold" /\ Savings(Below) = 0
    /\ Cost(AtThreshold) = Threshold
    /\ \A input \in AllInputs:
        Classify(input) = "priced" <=>
             (input.kind = "AWS::Lambda::Function"
             /\ SignalEligible(input)
             /\ input.deployed_identity >= 0
             /\ ObservationBindingValid(input)
             /\ CountValid(input)
             /\ RequiredPresent(input)
             /\ input.lookback >= input.policy.retention_days
             /\ Cost(input) > 0 /\ Cost(input) >= input.threshold)

NotAssessedHasNoSavings ==
    /\ Classify(NoLookback) = "not-assessed"
    /\ Classify(NoRetryLookback) = "not-assessed"
    /\ Reason(NoRetryLookback) = "missing-lookback"
    /\ Classify(NoRecursionLookback) = "not-assessed"
    /\ Reason(NoRecursionLookback) = "missing-lookback"
    /\ Classify(ShortLookback) = "not-assessed"
    /\ Classify(RetryZeroCount) = "not-assessed"
    /\ Classify(RecursionZeroCycles) = "not-assessed"
    /\ Classify(RetriesAbsent) = "not-eligible"
    /\ Classify(RecursionAbsent) = "not-eligible"
    /\ Classify(NoIdentity) = "not-assessed"
    /\ Reason(NoIdentity) = "missing-identity"
    /\ Classify(RetryNoIdentity) = "not-assessed"
    /\ Reason(RetryNoIdentity) = "missing-identity"
    /\ Classify(RecursionNoIdentity) = "not-assessed"
    /\ Reason(RecursionNoIdentity) = "missing-identity"
    /\ Classify(NoRetryQty) = "not-assessed"
    /\ Classify(NoRecQty) = "not-assessed"
    /\ Classify(NoRate) = "not-assessed"
    /\ Classify(NegativeQty) = "not-assessed"
    /\ \A input \in AllInputs : Classify(input) = "not-assessed" => Savings(input) = 0

PricedSavingsEqualsCost ==
    \A input \in AllInputs : Classify(input) = "priced" => Savings(input) = Cost(input)

RetentionBlocksGuidance ==
    /\ Classify(Young) = "not-eligible" /\ Savings(Young) = 0
    /\ \A input \in AllInputs :
        (SignalEligible(input) /\ ObservationBindingValid(input) /\ RequiredPresent(input)
         /\ input.lookback < input.policy.retention_days) =>
            Classify(input) = "not-eligible"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ModeledConsumerProjectionMatches ==
    /\ modeled_consumer_result = ModelConsumerProject(public_result)

NoUnverifiedPublication ==
    /\ (public_result.classification # "priced" => publication = <<>>)
    /\ (public_result.classification = "priced" =>
        /\ public_result.savings > 0
        /\ publication = <<[check |-> public_result.check,
                           savings |-> public_result.savings,
                           evidence |-> public_result.evidence,
                           period |-> public_result.period]>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

AssessmentRowsIsolatedByCheck ==
    /\ RetryPriced.check = "high-retry-spend"
    /\ RecursionPriced.check = "recursive-invocation-cost"
    /\ Classify(RetryPriced) = "priced"
    /\ Classify(RecursionPriced) = "priced"
    /\ Classify(NoRetryLookback) = "not-assessed"
    /\ Classify(NoRecursionLookback) = "not-assessed"
    /\ Savings(NoRetryLookback) = 0
    /\ Savings(NoRecursionLookback) = 0

TamperedEvidenceNeverPublishes ==
    /\ RetryTampered.evidence # RetryPriced.evidence
    /\ RecursionTampered.evidence # RecursionPriced.evidence
    /\ Classify(RetryTampered) = "not-assessed"
    /\ Reason(RetryTampered) = "invalid-binding"
    /\ Classify(RetriesUnknown) = "not-assessed"
    /\ Reason(RetriesUnknown) = "missing-observation"
    /\ Savings(RetriesUnknown) = 0
    /\ Classify(RecursionUnknown) = "not-assessed"
    /\ Reason(RecursionUnknown) = "missing-observation"
    /\ Savings(RecursionUnknown) = 0
    /\ Reason(RetryTampered) = "invalid-binding"
    /\ Savings(RetryTampered) = 0
    /\ Classify(RecursionTampered) = "not-assessed"
    /\ Reason(RecursionTampered) = "invalid-binding"
    /\ Classify(RetryMismatchedIdentity) = "not-assessed"
    /\ Reason(RetryMismatchedIdentity) = "invalid-binding"
    /\ Savings(RetryMismatchedIdentity) = 0
    /\ Classify(RecursionMismatchedIdentity) = "not-assessed"
    /\ Reason(RecursionMismatchedIdentity) = "invalid-binding"
    /\ Savings(RecursionMismatchedIdentity) = 0
    /\ Reason(RecursionTampered) = "invalid-binding"
    /\ Savings(RecursionTampered) = 0
    /\ ~BindingMatches(RetryTampered)
    /\ ~BindingMatches(RecursionTampered)
    /\ BindingMatches(RetryPeriodAdverse)
    /\ BindingMatches(RecursionPeriodAdverse)
    /\ ~ObservationBindingValid(RetryTampered)
    /\ ~ObservationBindingValid(RecursionTampered)
    /\ ~ObservationBindingValid(RetryPeriodAdverse)
    /\ ~ObservationBindingValid(RecursionPeriodAdverse)
    /\ Classify(RetryPeriodAdverse) = "not-assessed"
    /\ Reason(RetryPeriodAdverse) = "invalid-period"
    /\ Savings(RetryPeriodAdverse) = 0
    /\ Classify(RecursionPeriodAdverse) = "not-assessed"
    /\ Reason(RecursionPeriodAdverse) = "invalid-period"
    /\ Savings(RecursionPeriodAdverse) = 0
    /\ ~ObservationBindingValid(OtherKindTampered)
    /\ Classify(OtherKindTampered) = "not-eligible"
    /\ Savings(OtherKindTampered) = 0
    /\ SameBatchDedupSemantics

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ ModeledConsumerProjectionMatches
    /\ Len(history) = 2
    /\ history[1] = Result(RetryPriced) /\ history[1].savings = 10000000
    /\ history[2] = Result(RecursionPriced) /\ history[2].savings = 12000000
    /\ public_result = history[2] /\ modeled_consumer_result = ModelConsumerProject(public_result)
    /\ publication = <<Publication(RecursionPriced)>>

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ ModeledConsumerProjectionMatches
    /\ Len(history) = 10
    /\ history[1] = Result(RetryPriced) /\ history[1].classification = "priced"
    /\ history[2] = Result(NoLookback) /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "missing-lookback" /\ history[2].savings = 0
    /\ history[3] = Result(RetryPriced) /\ history[3].classification = "priced"
    /\ history[4] = Result(NoRetryQty) /\ history[4].classification = "not-assessed"
    /\ history[4].reason = "missing-quantity" /\ history[4].savings = 0
    /\ history[5] = Result(NoRate) /\ history[5].classification = "not-assessed"
    /\ history[5].reason = "missing-rate" /\ history[5].savings = 0
    /\ history[6] = Result(ZeroCost) /\ history[6].classification = "below-threshold"
    /\ history[6].savings = 0
    /\ history[7] = Result(Young) /\ history[7].classification = "not-eligible"
    /\ history[8] = Result(OtherKind) /\ history[8].classification = "not-eligible"
    /\ history[9] = Result(RecursionAbsent) /\ history[9].classification = "not-eligible"
    /\ history[10] = Result(RecursionPriced) /\ history[10].classification = "priced"
    /\ history[10].savings = 12000000
    /\ public_result = history[10] /\ modeled_consumer_result = ModelConsumerProject(public_result)
    /\ publication = <<Publication(RecursionPriced)>>

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(AtThreshold) /\ history[1].savings = Threshold
    /\ history[2] = Result(Below) /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ public_result = history[2] /\ modeled_consumer_result = ModelConsumerProject(public_result)
    /\ publication = <<>>

BindingWitness ==
    /\ Scenario = "binding" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 8
    /\ history[1] = Result(RetryPriced) /\ history[1].classification = "priced"
    /\ history[1].savings = 10000000
    /\ history[2] = Result(RetryTampered) /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "invalid-binding" /\ history[2].savings = 0
    /\ history[3] = Result(RetryPriced) /\ history[3].classification = "priced"
    /\ history[3].savings = 10000000
    /\ history[4] = Result(RetryPeriodAdverse) /\ history[4].classification = "not-assessed"
    /\ history[4].reason = "invalid-period" /\ history[4].savings = 0
    /\ history[5] = Result(RetryPriced) /\ history[5].classification = "priced"
    /\ history[5].savings = 10000000
    /\ history[6] = Result(RecursionPriced) /\ history[6].classification = "priced"
    /\ history[6].savings = 12000000
    /\ history[7] = Result(RecursionTampered) /\ history[7].classification = "not-assessed"
    /\ history[7].reason = "invalid-binding" /\ history[7].savings = 0
    /\ history[8] = Result(RecursionPriced) /\ history[8].classification = "priced"
    /\ history[8].savings = 12000000
    /\ public_result = history[8] /\ modeled_consumer_result = ModelConsumerProject(history[8])
    /\ publication = <<Publication(RecursionPriced)>>
    /\ TamperedEvidenceNeverPublishes
    /\ Classify(RetryMismatchedIdentity) = "not-assessed"
    /\ Savings(RetryMismatchedIdentity) = 0
    /\ Classify(RecursionMismatchedIdentity) = "not-assessed"
    /\ Savings(RecursionMismatchedIdentity) = 0

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedBinding == ~BindingWitness
BindingRecoveryAfterReject ==
    /\ Scenario = "binding-recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 8
    /\ history[1].classification = "priced" /\ history[1].savings = 10000000
    /\ history[2].classification = "not-assessed" /\ history[2].reason = "invalid-binding" /\ history[2].savings = 0
    /\ history[3].classification = "priced" /\ history[3].savings = 10000000
    /\ history[4].classification = "not-assessed" /\ history[4].reason = "invalid-period" /\ history[4].savings = 0
    /\ history[5].classification = "priced" /\ history[5].savings = 10000000
    /\ history[6].classification = "priced" /\ history[6].savings = 12000000
    /\ history[7].classification = "not-assessed" /\ history[7].reason = "invalid-binding" /\ history[7].savings = 0
    /\ history[8].classification = "priced" /\ history[8].savings = 12000000
    /\ history = <<Result(RetryPriced), Result(RetryTampered), Result(RetryPriced),
                   Result(RetryPeriodAdverse), Result(RetryPriced), Result(RecursionPriced),
                   Result(RecursionTampered), Result(RecursionPriced)>>
    /\ publication_history = <<<<Publication(RetryPriced)>>, <<>>,
                               <<Publication(RetryPriced)>>, <<>>,
                               <<Publication(RetryPriced)>>,
                               <<Publication(RecursionPriced)>>, <<>>,
                               <<Publication(RecursionPriced)>>>>
    /\ history[1].classification = "priced" /\ history[1].savings = 10000000
    /\ history[2].classification = "not-assessed" /\ history[2].reason = "invalid-binding" /\ history[2].savings = 0
    /\ history[3].classification = "priced" /\ history[3].savings = 10000000
    /\ history[4].classification = "not-assessed" /\ history[4].reason = "invalid-period" /\ history[4].savings = 0
    /\ history[5].classification = "priced" /\ history[5].savings = 10000000
    /\ history[6].classification = "priced" /\ history[6].savings = 12000000
    /\ history[7].classification = "not-assessed" /\ history[7].reason = "invalid-binding" /\ history[7].savings = 0
    /\ history[8].classification = "priced" /\ history[8].savings = 12000000
    /\ public_result = history[8] /\ modeled_consumer_result = ModelConsumerProject(history[8])
    /\ publication = <<Publication(RecursionPriced)>>

NotReachedBindingRecovery == ~BindingRecoveryAfterReject
====
