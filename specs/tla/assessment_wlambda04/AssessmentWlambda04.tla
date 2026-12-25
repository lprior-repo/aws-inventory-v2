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
                ELSE "wlambda04.recursive_invocation_cost_signal"]
Kinds == {"AWS::Lambda::Function", "other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -999999
WindowDays == 1
QuantityDomain == {Missing, -1, 0, 1, 9, 10, 11, 100, 9999, 10000, 12000, 1000000}
LookbackDomain == {Missing, -1, 0, 1, 6, 30}
RateDomain == {Missing, -1, 1, 1000, 10000, 100000000}
ObservationDomain == {"observed", "absent", "unknown"}
AsyncDomain == {"complete", "incomplete", "missing"}
RetryCountMin == 100
RecursionDepthMin == 10

Base(check, kind, retries, retry_qty, recursion, rec_qty, lookback, rate) ==
    [check |-> check, kind |-> kind,
     retries_observed |-> retries, retry_qty |-> retry_qty,
     recursion_observed |-> recursion, rec_qty |-> rec_qty,
     lookback |-> lookback, rate |-> rate,
     dlq_async |-> "complete", recursion_guard |-> "complete",
     deployed_identity |-> 7,
     resource_digest |-> 7,
     retry_count |-> IF retries = "observed" THEN 1000 ELSE 0,
     recursive_chain_depth |-> IF recursion = "observed" THEN 500 ELSE 0,
     resource |-> [account |-> "123456789012", region |-> "us-east-1",
                   kind |-> kind, id |-> "fn-0abc1234"],
     source |-> "lambda:telemetry", bound_source |-> "lambda:telemetry",
     stable_id |-> 11, bound_stable_id |-> 11,
     evidence_reference |-> 13, bound_evidence_reference |-> 13,
     evidence |-> check, period |-> lookback, bound_period |-> lookback]

RetryPriced == Base("high-retry-spend", "AWS::Lambda::Function", "observed", 10000, "absent", Missing, WindowDays, 1000)
RetryOtherAccount == [RetryPriced EXCEPT !.resource.account = "210987654321"]
RetryZeroCount == [RetryPriced EXCEPT !.retry_count = 0]
RecursionPriced == Base("recursive-invocation-cost", "AWS::Lambda::Function", "absent", Missing, "observed", 12000, WindowDays, 1000)
RecursionZeroDepth == [RecursionPriced EXCEPT !.recursive_chain_depth = 0]
RetryBelowCount == [RetryPriced EXCEPT !.retry_count = RetryCountMin - 1]
RecursionBelowDepth == [RecursionPriced EXCEPT !.recursive_chain_depth = RecursionDepthMin - 1]
MinimalPositive == [RetryPriced EXCEPT !.retry_qty = 1, !.rate = 10000]
NoLookback == [RetryPriced EXCEPT !.lookback = Missing, !.period = WindowDays, !.bound_period = WindowDays]
NoRetryLookback == [RetryPriced EXCEPT !.lookback = Missing, !.period = WindowDays, !.bound_period = WindowDays]
NoRecursionLookback == [RecursionPriced EXCEPT !.lookback = Missing, !.period = WindowDays, !.bound_period = WindowDays]
ShortLookback == [RetryPriced EXCEPT !.lookback = 6, !.period = 6, !.bound_period = 6]
NegativeLookback == [RetryPriced EXCEPT !.lookback = -1]
MultiDayLookback == [RetryPriced EXCEPT !.lookback = 30, !.period = 30, !.bound_period = 30]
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
DlqMissing == [RetryPriced EXCEPT !.dlq_async = "missing"]
DlqIncomplete == [RetryPriced EXCEPT !.dlq_async = "incomplete"]
GuardMissing == [RecursionPriced EXCEPT !.recursion_guard = "missing"]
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

AllInputs == {RetryPriced, RetryOtherAccount, RecursionPriced, RetryZeroCount, RecursionZeroDepth, RetryBelowCount, RecursionBelowDepth, MinimalPositive, NoLookback, NoRetryLookback, NoRecursionLookback, ShortLookback,
              NegativeLookback, MultiDayLookback, NoRate, NoRetryQty, NoRecQty,
              NegativeQty, NegativeRate, ZeroCost, RetriesAbsent,
              RecursionAbsent, RetriesUnknown, RecursionUnknown, DlqMissing, DlqIncomplete, GuardMissing, OtherKind, NoIdentity,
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
                 ZeroCost, MultiDayLookback, OtherKind, RecursionAbsent,
                 RecursionPriced>>
          [] Scenario = "binding" -> BindingCalls
          [] Scenario = "binding-recovery" -> BindingRecoveryCalls
          [] Scenario = "edge" -> <<MinimalPositive, ZeroCost>>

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
    ELSE input.recursive_chain_depth > 0

CountAtGate(input) ==
    IF input.check = "high-retry-spend"
    THEN input.retry_count >= RetryCountMin
    ELSE input.recursive_chain_depth >= RecursionDepthMin

GuardComplete(input) ==
    IF input.check = "high-retry-spend"
    THEN input.dlq_async = "complete"
    ELSE input.recursion_guard = "complete"

SignalEligible(input) ==
    /\ input.kind = "AWS::Lambda::Function"
     /\ IF input.check = "high-retry-spend"
       THEN input.retries_observed = "observed"
       ELSE input.recursion_observed = "observed"

SignalChecked(input) ==
    IF input.check = "high-retry-spend"
     THEN input.retry_qty ELSE input.rec_qty

QuantitiesValid(input) ==
    /\ input.retry_count >= 0
    /\ input.recursive_chain_depth >= 0
    /\ (input.retry_qty = Missing \/ input.retry_qty >= 0)
    /\ (input.rec_qty = Missing \/ input.rec_qty >= 0)

Cost(input) == (SignalChecked(input) * input.rate) \div 10000

Classify(input) ==
    IF input.kind # "AWS::Lambda::Function" THEN "not-eligible"
    ELSE IF input.deployed_identity < 0 THEN "not-assessed"
    ELSE IF input.deployed_identity # input.resource_digest THEN "not-assessed"
    ELSE IF ~ObservationBindingValid(input) THEN "not-assessed"
    ELSE IF input.check = "high-retry-spend" /\ input.retries_observed = "unknown" THEN "not-assessed"
    ELSE IF input.check = "recursive-invocation-cost" /\ input.recursion_observed = "unknown" THEN "not-assessed"
    ELSE IF ~SignalEligible(input) THEN "not-eligible"
    ELSE IF ~CountValid(input) THEN "not-assessed"
    ELSE IF ~CountAtGate(input) THEN "not-eligible"
    ELSE IF ~GuardComplete(input) THEN "not-assessed"
    ELSE IF ~QuantitiesValid(input) THEN "not-assessed"
    ELSE IF input.lookback = Missing \/ input.lookback # WindowDays THEN "not-assessed"
    ELSE IF SignalChecked(input) = Missing THEN "not-assessed"
    ELSE IF input.rate = Missing \/ input.rate < 0 THEN "not-assessed"
    ELSE IF Cost(input) > 0 THEN "priced"
    ELSE "below-threshold"

Reason(input) ==
    IF Classify(input) = "not-assessed"
     THEN IF input.kind = "AWS::Lambda::Function" /\ input.deployed_identity < 0 THEN "missing-identity"
         ELSE IF input.lookback # Missing /\ input.lookback # input.period THEN "invalid-period"
         ELSE IF ~ObservationBindingValid(input) THEN "invalid-binding"
         ELSE IF input.check = "high-retry-spend" /\ input.retries_observed = "unknown" THEN "missing-observation"
         ELSE IF input.check = "recursive-invocation-cost" /\ input.recursion_observed = "unknown" THEN "missing-observation"
         ELSE IF ~CountValid(input) THEN "invalid-signal-count"
         ELSE IF ~GuardComplete(input) THEN "missing-observation"
         ELSE IF ~QuantitiesValid(input) THEN "invalid-quantity"
         ELSE IF input.lookback = Missing THEN "missing-lookback"
         ELSE IF input.lookback # WindowDays THEN "invalid-lookback"
         ELSE IF SignalChecked(input) = Missing THEN "missing-quantity"
         ELSE IF input.rate = Missing THEN "missing-rate"
         ELSE "invalid-rate"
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

\* Rows that differ in any field conflict. The code keeps one representative row
\* chosen independently of input order; the model keeps only the check.
ConflictResult(check) == [check |-> check, classification |-> "not-assessed",
                          reason |-> "conflicting-duplicate", savings |-> 0,
                          evidence |-> "conflict", period |-> 0]

RECURSIVE FirstRows(_)
FirstRows(rows) ==
    IF rows = <<>> THEN <<>>
    ELSE LET last == rows[Len(rows)]
             before == SubSeq(rows, 1, Len(rows) - 1)
         IN IF \E i \in DOMAIN before : SameAssessmentKey(before[i], last)
            THEN FirstRows(before)
            ELSE Append(FirstRows(before), last)

BatchResults(rows) ==
    LET subjects == FirstRows(rows)
    IN [i \in DOMAIN subjects |->
          IF \E j \in DOMAIN rows :
                SameAssessmentKey(rows[j], subjects[i]) /\ rows[j] # subjects[i]
          THEN ConflictResult(subjects[i].check)
          ELSE Result(subjects[i])]

\* Every row for the RetryPriced subject, including invalid bindings.
RetryRows == {input \in AllInputs : SameAssessmentKey(input, RetryPriced)}

SameBatchDedupSemantics ==
    /\ RetryPriced.resource # RetryOtherAccount.resource
    /\ {RetryPriced, NoLookback, RetriesUnknown, RetriesAbsent, ZeroCost,
        RetryTampered, RetryPeriodAdverse, RetryMismatchedIdentity} \subseteq RetryRows
    /\ BatchResults(<<RetryPriced, RetryOtherAccount>>)
       = <<Result(RetryPriced), Result(RetryOtherAccount)>>
    /\ BatchResults(<<RetryPriced, RecursionPriced>>)
       = <<Result(RetryPriced), Result(RecursionPriced)>>
    /\ \A first, second, third \in RetryRows :
        BatchResults(<<first, second, third>>)
          = IF first = second /\ second = third
            THEN <<Result(first)>>
            ELSE <<ConflictResult(first.check)>>

VARIABLES phase, call, public_result, modeled_consumer_result, history, publication
vars == <<phase, call, public_result, modeled_consumer_result, history, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ modeled_consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
       IN /\ public_result' = Result(input)
          /\ modeled_consumer_result' = ModelConsumerProject(Result(input))
          /\ history' = Append(history, Result(input))
          /\ publication' = IF Classify(input) = "priced"
                            THEN <<Publication(input)>> ELSE <<>>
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
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.retry_qty \in QuantityDomain
        /\ input.rec_qty \in QuantityDomain
        /\ input.lookback \in LookbackDomain
        /\ input.rate \in RateDomain
        /\ input.retries_observed \in ObservationDomain
        /\ input.recursion_observed \in ObservationDomain
        /\ input.dlq_async \in AsyncDomain
        /\ input.recursion_guard \in AsyncDomain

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
    /\ MinimalPositive.retry_qty = 1

PositiveSignalCounts ==
    /\ Classify(RetryZeroCount) = "not-assessed"
    /\ Reason(RetryZeroCount) = "invalid-signal-count"
    /\ Classify(RecursionZeroDepth) = "not-assessed"
    /\ Reason(RecursionZeroDepth) = "invalid-signal-count"
    /\ Savings(RetryZeroCount) = 0
    /\ Savings(RecursionZeroDepth) = 0
    /\ Classify(RetryBelowCount) = "not-eligible"
    /\ Classify(RecursionBelowDepth) = "not-eligible"

EligibilityIsolatesCheck ==
    /\ Classify(RetryPriced) = "priced"
    /\ Classify(RecursionPriced) = "priced"
    /\ Classify(OtherKind) = "not-eligible"
    /\ Classify(RetriesAbsent) = "not-eligible"
    /\ Classify(RecursionAbsent) = "not-eligible"
    /\ \A input \in AllInputs :
        Classify(input) # "not-eligible" => input.kind = "AWS::Lambda::Function"
    /\ RetryPriced.check # RecursionPriced.check

PricedIffEvidencedWindow ==
    /\ Classify(MinimalPositive) = "priced" /\ Savings(MinimalPositive) = 1
    /\ Classify(ZeroCost) = "below-threshold" /\ Savings(ZeroCost) = 0
    /\ Cost(MinimalPositive) = 1
    /\ \A input \in AllInputs:
        Classify(input) = "priced" <=>
             (input.kind = "AWS::Lambda::Function"
             /\ SignalEligible(input)
             /\ input.deployed_identity >= 0
             /\ ObservationBindingValid(input)
             /\ CountValid(input)
             /\ CountAtGate(input)
             /\ GuardComplete(input)
             /\ QuantitiesValid(input)
             /\ input.lookback = WindowDays
             /\ SignalChecked(input) # Missing
             /\ input.rate >= 0
             /\ Cost(input) > 0)

NotAssessedHasNoSavings ==
    /\ Classify(NoLookback) = "not-assessed"
    /\ Classify(NoRetryLookback) = "not-assessed"
    /\ Reason(NoRetryLookback) = "missing-lookback"
    /\ Classify(NoRecursionLookback) = "not-assessed"
    /\ Reason(NoRecursionLookback) = "missing-lookback"
    /\ Classify(ShortLookback) = "not-assessed"
    /\ Classify(RetryZeroCount) = "not-assessed"
    /\ Classify(RecursionZeroDepth) = "not-assessed"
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
    /\ Reason(NoRate) = "missing-rate"
    /\ Classify(NegativeRate) = "not-assessed"
    /\ Reason(NegativeRate) = "invalid-rate"
    /\ Classify(NegativeQty) = "not-assessed"
    /\ \A input \in AllInputs : Classify(input) = "not-assessed" => Savings(input) = 0

PricedSavingsEqualsCost ==
    \A input \in AllInputs : Classify(input) = "priced" => Savings(input) = Cost(input)

OnlyEvidencedWindowPriced ==
    /\ Classify(MultiDayLookback) = "not-assessed"
    /\ Reason(MultiDayLookback) = "invalid-lookback"
    /\ Savings(MultiDayLookback) = 0
    /\ \A input \in AllInputs :
        Classify(input) = "priced" => input.lookback = WindowDays

AsyncEvidenceRequired ==
    /\ Classify(DlqMissing) = "not-assessed"
    /\ Reason(DlqMissing) = "missing-observation"
    /\ Savings(DlqMissing) = 0
    /\ Classify(DlqIncomplete) = "not-assessed"
    /\ Reason(DlqIncomplete) = "missing-observation"
    /\ Savings(DlqIncomplete) = 0
    /\ Classify(GuardMissing) = "not-assessed"
    /\ Reason(GuardMissing) = "missing-observation"
    /\ Savings(GuardMissing) = 0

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
    /\ Classify(RetryMismatchedIdentity) = "not-assessed"
    /\ Reason(RetryMismatchedIdentity) = "invalid-binding"
    /\ Savings(RetryMismatchedIdentity) = 0
    /\ Classify(RecursionMismatchedIdentity) = "not-assessed"
    /\ Reason(RecursionMismatchedIdentity) = "invalid-binding"
    /\ Savings(RecursionMismatchedIdentity) = 0
    /\ Reason(RecursionTampered) = "invalid-binding"
    /\ Savings(RecursionTampered) = 0
    /\ Classify(RecursionTampered) = "not-assessed"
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
    /\ history[1] = Result(RetryPriced) /\ history[1].savings = 1000
    /\ history[2] = Result(RecursionPriced) /\ history[2].savings = 1200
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
    /\ history[7] = Result(MultiDayLookback) /\ history[7].classification = "not-assessed"
    /\ history[7].reason = "invalid-lookback" /\ history[7].savings = 0
    /\ history[8] = Result(OtherKind) /\ history[8].classification = "not-eligible"
    /\ history[9] = Result(RecursionAbsent) /\ history[9].classification = "not-eligible"
    /\ history[10] = Result(RecursionPriced) /\ history[10].classification = "priced"
    /\ history[10].savings = 1200
    /\ public_result = history[10] /\ modeled_consumer_result = ModelConsumerProject(public_result)
    /\ publication = <<Publication(RecursionPriced)>>

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(MinimalPositive) /\ history[1].classification = "priced"
    /\ history[1].savings = 1
    /\ history[2] = Result(ZeroCost) /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ public_result = history[2] /\ modeled_consumer_result = ModelConsumerProject(public_result)
    /\ publication = <<>>

BindingWitness ==
    /\ Scenario = "binding" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 8
    /\ history[1] = Result(RetryPriced) /\ history[1].classification = "priced"
    /\ history[1].savings = 1000
    /\ history[2] = Result(RetryTampered) /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "invalid-binding" /\ history[2].savings = 0
    /\ history[3] = Result(RetryPriced) /\ history[3].classification = "priced"
    /\ history[3].savings = 1000
    /\ history[4] = Result(RetryPeriodAdverse) /\ history[4].classification = "not-assessed"
    /\ history[4].reason = "invalid-period" /\ history[4].savings = 0
    /\ history[5] = Result(RetryPriced) /\ history[5].classification = "priced"
    /\ history[5].savings = 1000
    /\ history[6] = Result(RecursionPriced) /\ history[6].classification = "priced"
    /\ history[6].savings = 1200
    /\ history[7] = Result(RecursionTampered) /\ history[7].classification = "not-assessed"
    /\ history[7].reason = "invalid-binding" /\ history[7].savings = 0
    /\ history[8] = Result(RecursionPriced) /\ history[8].classification = "priced"
    /\ history[8].savings = 1200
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
    /\ history = <<Result(RetryPriced), Result(RetryTampered), Result(RetryPriced),
                   Result(RetryPeriodAdverse), Result(RetryPriced), Result(RecursionPriced),
                   Result(RecursionTampered), Result(RecursionPriced)>>
    /\ history[1].classification = "priced" /\ history[1].savings = 1000
    /\ history[2].classification = "not-assessed" /\ history[2].reason = "invalid-binding" /\ history[2].savings = 0
    /\ history[3].classification = "priced" /\ history[3].savings = 1000
    /\ history[4].classification = "not-assessed" /\ history[4].reason = "invalid-period" /\ history[4].savings = 0
    /\ history[5].classification = "priced" /\ history[5].savings = 1000
    /\ history[6].classification = "priced" /\ history[6].savings = 1200
    /\ history[7].classification = "not-assessed" /\ history[7].reason = "invalid-binding" /\ history[7].savings = 0
    /\ history[8].classification = "priced" /\ history[8].savings = 1200
    /\ public_result = history[8] /\ modeled_consumer_result = ModelConsumerProject(history[8])
    /\ publication = <<Publication(RecursionPriced)>>

NotReachedBindingRecovery == ~BindingRecoveryAfterReject
====
