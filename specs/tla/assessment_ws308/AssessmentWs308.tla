---- MODULE AssessmentWs308 ----
EXTENDS Naturals, Integers, Sequences, FiniteSets

\* Bounded abstract boundary for ws308::assess and assess_batch. The pure Rust
\* classifier's per-item outcomes are abstracted by Classify; batch publication
\* is atomic as in assess_batch returning Result<Vec<_>, _>.
\* Rust mapping: assess(id, evidence, rate, currency), assess_batch, and the
\* FeeRate is a scaled price in the model; amount is the corresponding scaled money unit.
\* caller consuming BatchItem.result. This model is not Rust implementation proof.

CONSTANT Scenario
FeeRate == 100
BinaryUnits == 1073741824
Scenarios == {"happy", "missing", "scope", "counterexample", "duplicate", "threshold", "boundary-above", "retained", "unpriced", "outside-lookback", "stale-rate", "class-mismatch", "recovery", "missing-field", "invalid-interval", "happy-standard", "happy-one-zone", "happy-instant", "happy-flexible", "happy-deep"}
IDs == {"standard-ia", "one-zone-ia", "glacier-instant", "glacier-flexible", "glacier-deep"}
IDSequence == <<"standard-ia", "one-zone-ia", "glacier-instant", "glacier-flexible", "glacier-deep">>
DuplicateIDs == IDSequence
Kinds == IDs \cup {"other"}
IsolatedHappy == Scenario \in {"happy-standard", "happy-one-zone", "happy-instant", "happy-flexible", "happy-deep"}
ActiveID == CASE Scenario = "happy-standard" -> "standard-ia"
               [] Scenario = "happy-one-zone" -> "one-zone-ia"
               [] Scenario = "happy-instant" -> "glacier-instant"
               [] Scenario = "happy-flexible" -> "glacier-flexible"
               [] Scenario = "happy-deep" -> "glacier-deep"
ActiveSequence == IF IsolatedHappy THEN <<ActiveID>>
                  ELSE <<"standard-ia", "one-zone-ia", "glacier-instant", "glacier-flexible", "glacier-deep">>
MinimumDays(id) ==
    CASE id = "standard-ia" -> 30
      [] id = "one-zone-ia" -> 30
      [] id = "glacier-instant" -> 90
      [] id = "glacier-flexible" -> 90
      [] id = "glacier-deep" -> 180
Missing == -1

ExpectedKind(id) == IF IsolatedHappy /\ id # ActiveID THEN "other" ELSE id
ExpectedDays(id) == IF Scenario = "threshold" THEN MinimumDays(id)
                    ELSE IF Scenario = "boundary-above" THEN MinimumDays(id) + 1
                    ELSE MinimumDays(id) - 1
FeeRateFor(id) == FeeRate
Evidence(id) == [id |-> id, kind |-> ExpectedKind(id), subject |-> "bucket/key/version-7",
    reference |-> "s3-delete-event-17", stored |-> IF Scenario = "missing-field" THEN Missing ELSE 10,
    deleted |-> IF Scenario = "invalid-interval" THEN 9 ELSE 10 + ExpectedDays(id),
    lookbackStart |-> IF Scenario = "outside-lookback" THEN -400 ELSE 0, scope |-> Scenario # "scope",
    observed |-> IF Scenario = "missing" THEN "missing"
                    ELSE IF Scenario = "counterexample" THEN "absent" ELSE "observed",
    protected |-> Scenario = "retained", bytes |-> 3 * BinaryUnits, rate |-> Scenario # "unpriced",
    ratePeriod |-> IF Scenario = "stale-rate" THEN 19 ELSE 10 + ExpectedDays(id)]

ItemClassify(e) ==
    IF e.kind \notin IDs \/ e.kind # e.id THEN "no-match"
    ELSE IF ~e.scope THEN "not-assessed"
    ELSE IF e.observed = "missing" THEN "not-assessed"
    ELSE IF e.observed = "absent" THEN "no-match"
    ELSE IF e.protected THEN "not-assessed"
    ELSE IF e.stored = Missing \/ e.lookbackStart = Missing \/ e.reference = "" THEN "not-assessed"
    ELSE IF e.deleted - e.lookbackStart < 0 \/ e.deleted - e.lookbackStart > 366 THEN "not-assessed"
    ELSE IF e.deleted - e.stored < 0 THEN "not-assessed"
    ELSE IF e.deleted - e.stored >= MinimumDays[e.id] THEN "no-match"
    ELSE IF ~e.rate \/ e.ratePeriod # e.deleted THEN "not-assessed" ELSE "cost"

CostDays(e) == MinimumDays[e.id] - (e.deleted - e.stored)
CostAmount(e) == FeeRateFor(e.id) * CostDays(e) * e.bytes \div (BinaryUnits * 30)
Item(e) == IF ItemClassify(e) = "cost"
    THEN [status |-> "cost", id |-> e.id, subject |-> e.subject, evidence |-> e.reference,
          period |-> e.deleted, daysShort |-> CostDays(e),
          quantityUnit |-> "GBMonth", amount |-> CostAmount(e),
          reason |-> "none"]
    ELSE [status |-> ItemClassify(e), id |-> e.id, subject |-> e.subject, evidence |-> e.reference,
          period |-> e.deleted, daysShort |-> 0, quantityUnit |-> "none", amount |-> 0,
          reason |-> IF e.protected THEN "protected-or-retained" ELSE "not-assessed"]

DuplicateInputs == <<
    Evidence("standard-ia"), Evidence("standard-ia"),
    Evidence("one-zone-ia"), Evidence("one-zone-ia"),
    Evidence("glacier-instant"), Evidence("glacier-instant"),
    Evidence("glacier-flexible"), Evidence("glacier-flexible"),
    Evidence("glacier-deep"), Evidence("glacier-deep")>>
DuplicateItem(e) == [Item(e) EXCEPT
    !.status = "not-assessed", !.daysShort = 0, !.quantityUnit = "none",
    !.amount = 0, !.reason = "duplicate-evidence"]
ReduceDuplicatePair(input) ==
    LET first == Item(input[1])
        second == Item(input[2])
    IN IF input[1].subject # "" /\ input[1].subject = input[2].subject /\ input[1].id = input[2].id
       THEN <<DuplicateItem(input[1])>>
       ELSE <<first, second>>
DuplicatePair(i) == ReduceDuplicatePair(<<DuplicateInputs[2 * i - 1], DuplicateInputs[2 * i]>>)
DuplicateBatch == <<DuplicatePair(1)[1], DuplicatePair(2)[1], DuplicatePair(3)[1],
    DuplicatePair(4)[1], DuplicatePair(5)[1]>>
DuplicateReportEntry(i) == [DuplicateBatch[i] EXCEPT
    !.subject = DuplicateInputs[2 * i - 1].subject,
    !.evidence = DuplicateInputs[2 * i - 1].reference,
    !.period = DuplicateInputs[2 * i - 1].deleted]
DuplicateReport == <<DuplicateReportEntry(1), DuplicateReportEntry(2),
    DuplicateReportEntry(3), DuplicateReportEntry(4), DuplicateReportEntry(5)>>
DuplicateReportIsDeduplicated == Scenario = "duplicate" =>
    Len(DuplicateInputs) = 10 /\ Len(DuplicateBatch) = 5 /\ Len(DuplicateReport) = 5

GoodItems == [id \in IDs |-> Item(Evidence(id))]
OnlyEligibleID == Scenario = "happy" =>
    \A id \in IDs: GoodItems[id].status = "cost" /\ GoodItems[id].id = id
IsolatedEligibleID == IsolatedHappy =>
    \A id \in IDs: IF id = ActiveID
        THEN GoodItems[id].status = "cost" /\ GoodItems[id].id = id
        ELSE GoodItems[id].status = "no-match"
MissingUnknown == Scenario = "missing" => ItemClassify([Evidence("standard-ia") EXCEPT !.observed = "missing"]) = "not-assessed"
ScopeUnknown == Scenario = "scope" => ItemClassify([Evidence("standard-ia") EXCEPT !.scope = FALSE]) = "not-assessed"
CounterexampleNoMatch == Scenario = "counterexample" => ItemClassify([Evidence("standard-ia") EXCEPT !.observed = "absent"]) = "no-match"
ThresholdNoMatch == Scenario = "threshold" => ItemClassify(Evidence("standard-ia")) = "no-match"
UnpricedNoAssessment == Scenario = "unpriced" =>
    \A id \in IDs: GoodItems[id].status = "not-assessed"
StaleRateIsUnknown == Scenario = "stale-rate" =>
    \A id \in IDs: GoodItems[id].status = "not-assessed"
HappyCaseIsPriced == Scenario = "happy" => \A id \in IDs: GoodItems[id].status = "cost"
IsolatedCaseIsPriced == IsolatedHappy => GoodItems[ActiveID].status = "cost"
FeeMathIsExact == Scenario = "happy" => \A id \in IDs: GoodItems[id].amount = 10
RecoveryStartsPriced == Scenario = "recovery" /\ phase = "accepted" =>
    Len(consumerResult) = 5 /\ \A i \in 1..Len(consumerResult): consumerResult[i].status = "cost"
RecoveryUsesSameSubjects == Scenario = "recovery" =>
    phase = "accepted" => \A i \in 1..Len(consumerResult): consumerResult[i].subject = "bucket/key/version-7"
RecoveryReturnsPricedOutcomes == Scenario = "recovery" /\ phase = "published" =>
    Len(consumerResult) = 5 /\ \A i \in 1..Len(consumerResult): consumerResult[i].status = "cost"
RejectedRecoveryHasNoCost == Scenario = "recovery" /\ phase = "rejected" =>
    \A i \in 1..Len(consumerResult): consumerResult[i].status # "cost"
RecoveryCompletes == Scenario = "recovery" => <> (phase = "published")
NotReachedStandardIa == Scenario = "happy-standard" => phase # "published"
NotReachedOneZoneIa == Scenario = "happy-one-zone" => phase # "published"
NotReachedGlacierInstant == Scenario = "happy-instant" => phase # "published"
NotReachedGlacierFlexible == Scenario = "happy-flexible" => phase # "published"
NotReachedGlacierDeep == Scenario = "happy-deep" => phase # "published"
NotReachedThreshold == Scenario = "threshold" => phase # "published"
NotReachedBoundaryAbove == Scenario = "boundary-above" => phase # "published"
NotReachedRetention == Scenario = "retained" => phase # "published"
NotReachedDuplicate == Scenario = "duplicate" => phase # "published"
NotReachedMissing == Scenario = "missing" => phase # "published"
NotReachedScope == Scenario = "scope" => phase # "published"
NotReachedCounterexample == Scenario = "counterexample" => phase # "published"
NotReachedMissingField == Scenario = "missing-field" => phase # "published"
NotReachedInvalidInterval == Scenario = "invalid-interval" => phase # "published"
NotReachedRecovery == Scenario = "recovery" => phase # "published"
MissingEvidenceIsUnknown == Scenario = "missing" =>
    \A id \in IDs: GoodItems[id].status = "not-assessed"
MissingFieldIsUnknown == Scenario = "missing-field" =>
    \A id \in IDs: GoodItems[id].status = "not-assessed" /\ GoodItems[id].amount = 0
InvalidIntervalIsUnknown == Scenario = "invalid-interval" =>
    \A id \in IDs: GoodItems[id].status = "not-assessed" /\ GoodItems[id].amount = 0
ScopeEvidenceIsUnknown == Scenario = "scope" =>
    \A id \in IDs: GoodItems[id].status = "not-assessed"
ObservedAbsenceIsNoMatch == Scenario = "counterexample" =>
    \A id \in IDs: GoodItems[id].status = "no-match"
ThresholdBoundaryIsNoMatch == Scenario = "threshold" =>
    \A id \in IDs: GoodItems[id].status = "no-match"
ThresholdBoundaryPairIsNoMatch == Scenario \in {"threshold", "boundary-above"} =>
    \A id \in IDs: GoodItems[id].status = "no-match"
RetainedEvidenceIsUnknown == Scenario = "retained" =>
    \A id \in IDs: GoodItems[id].status = "not-assessed" /\ GoodItems[id].period = 9 + MinimumDays(id) /\ GoodItems[id].amount = 0 /\ GoodItems[id].reason = "protected-or-retained"
ClassMismatchIsNoMatch == Scenario = "class-mismatch" =>
    ItemClassify([Evidence("standard-ia") EXCEPT !.kind = "one-zone-ia"]) = "no-match"
DuplicateEvidenceCannotDoubleCount == Scenario = "duplicate" =>
    Len(DuplicateInputs) = 2 * Len(DuplicateIDs) /\
    Len(consumerResult) = Len(DuplicateIDs) /\
    \A i \in 1..Len(DuplicateIDs):
        DuplicateInputs[2 * i - 1].subject = DuplicateInputs[2 * i].subject /\
        DuplicateInputs[2 * i - 1].id = DuplicateInputs[2 * i].id /\
        consumerResult[i].status = "not-assessed" /\
        consumerResult[i].amount = 0 /\
        consumerResult[i].reason = "duplicate-evidence" /\
        consumerResult[i].id = DuplicateInputs[2 * i - 1].id /\
        consumerResult[i].subject = DuplicateInputs[2 * i - 1].subject /\
        consumerResult[i].evidence = DuplicateInputs[2 * i - 1].reference /\
        consumerResult[i].period = DuplicateInputs[2 * i - 1].deleted /\
    DuplicateReportIsDeduplicated /\ consumerResult = DuplicateReport

VARIABLES phase, result, publicResult, consumerResult
vars == <<phase, result, publicResult, consumerResult>>
Init == /\ Scenario \in Scenarios
        /\ phase = "ready"
        /\ result = <<>>
        /\ publicResult = <<>>
        /\ consumerResult = <<>>
Assess == /\ phase = "ready"
         /\ IF Scenario = "duplicate"
               THEN result' = DuplicateBatch
               ELSE result' = [i \in 1..Len(ActiveSequence) |-> GoodItems[SelectSeq(ActiveSequence, i)]]
         /\ IF Scenario = "duplicate"
               THEN publicResult' = DuplicateReport
               ELSE publicResult' = result'
         /\ consumerResult' = publicResult'
         /\ phase' = IF Scenario = "recovery" THEN "accepted" ELSE "published"
RecoveryReportIsExact == Scenario = "recovery" /\ phase = "published" =>
    Len(consumerResult) = 5 /\
    \A i \in 1..5: consumerResult[i].id = SelectSeq(<<"standard-ia", "one-zone-ia", "glacier-instant", "glacier-flexible", "glacier-deep">>, i) /\
        consumerResult[i].status = "cost" /\
        consumerResult[i].subject = "bucket/key/version-7" /\
        consumerResult[i].evidence = "s3-delete-event-17" /\
        consumerResult[i].quantityUnit = "GBMonth" /\
        consumerResult[i].amount = 10
IsolatedReportIsExact == IsolatedHappy /\ phase = "published" =>
    Len(consumerResult) = 1 /\ consumerResult[1].id = ActiveID /\
    consumerResult[1].status = "cost" /\
    consumerResult[1].subject = "bucket/key/version-7" /\
    consumerResult[1].evidence = "s3-delete-event-17" /\
    consumerResult[1].period = 9 + MinimumDays(ActiveID) /\
    consumerResult[1].daysShort = 1 /\
    consumerResult[1].quantityUnit = "GBMonth" /\
    consumerResult[1].amount = 10
Reject == /\ Scenario = "recovery" /\ phase = "accepted"
         /\ result' = [i \in 1..5 |-> Item([Evidence(SelectSeq(<<"standard-ia", "one-zone-ia", "glacier-instant", "glacier-flexible", "glacier-deep">>, i)) EXCEPT !.scope = FALSE])]
         /\ publicResult' = result'
         /\ consumerResult' = publicResult'
         /\ phase' = "rejected"
Recover == /\ Scenario = "recovery" /\ phase = "rejected"
         /\ result' = [i \in 1..5 |-> GoodItems[SelectSeq(<<"standard-ia", "one-zone-ia", "glacier-instant", "glacier-flexible", "glacier-deep">>, i)]]
         /\ publicResult' = result'
         /\ consumerResult' = publicResult'
         /\ phase' = "published"
PublishedStutter == /\ phase = "published" /\ UNCHANGED vars
Next == Assess \/ Reject \/ Recover \/ PublishedStutter
Spec == Init /\ [][Next]_vars /\ WF_vars(Assess) /\ WF_vars(Reject) /\ WF_vars(Recover)

TypeOK == /\ phase \in {"ready", "accepted", "rejected", "published"}
          /\ result \in Seq([status : {"cost", "no-match", "not-assessed"}, id : IDs \cup {"none"},
              subject : {"bucket/key/version-7", "none"}, evidence : {"s3-delete-event-17", "none"},
              period : 0..1000, daysShort : 0..180, quantityUnit : {"GBMonth", "none"},
              amount : 0..54000, reason : {"none", "duplicate-evidence", "not-assessed", "protected-or-retained"}])
          /\ publicResult \in Seq([status : {"cost", "no-match", "not-assessed"}, id : IDs \cup {"none"},
              subject : {"bucket/key/version-7", "none"}, evidence : {"s3-delete-event-17", "none"},
              period : 0..1000, daysShort : 0..180, quantityUnit : {"GBMonth", "none"},
              amount : 0..54000, reason : {"none", "duplicate-evidence", "not-assessed", "protected-or-retained"}])
          /\ consumerResult \in Seq([status : {"cost", "no-match", "not-assessed"}, id : IDs \cup {"none"},
              subject : {"bucket/key/version-7", "none"}, evidence : {"s3-delete-event-17", "none"},
              period : 0..1000, daysShort : 0..180, quantityUnit : {"GBMonth", "none"},
              amount : 0..54000, reason : {"none", "duplicate-evidence", "not-assessed", "protected-or-retained"}])
EligibilityIsolatesCheck == OnlyEligibleID
ThresholdEitherSide == IF Scenario = "threshold" THEN ThresholdNoMatch
                      ELSE (Scenario = "happy") =>
                          \A id \in IDs: GoodItems[id].status = "cost" /\ GoodItems[id].daysShort = 1
OnlyEligibleID == Scenario = "happy" =>
    \A id \in IDs: GoodItems[id].status = "cost" /\ GoodItems[id].id = id
PublishedIDsMatchInput == Scenario = "happy" /\ phase = "published" =>
    Len(consumerResult) = Len(IDSequence) /\
    \A i \in 1..Len(IDSequence):
        consumerResult[i].id = IDSequence[i] /\ consumerResult[i].status = "cost"
NotAssessedHasNoSavings == MissingUnknown /\ ScopeUnknown
ActiveCounterexampleHasNoMatch == CounterexampleNoMatch /\ ClassMismatchIsNoMatch
UnpricedIsUnknown == UnpricedNoAssessment /\ StaleRateIsUnknown
PricedCostsHaveProvenSubjectAndEvidence == \A i \in 1..Len(result):
    result[i].status = "cost" => result[i].subject = "bucket/key/version-7" /\ result[i].evidence = "s3-delete-event-17"
NoUnverifiedPublication == Scenario \in {"missing", "scope", "retained", "missing-field", "invalid-interval"} =>
    \A i \in 1..Len(consumerResult): consumerResult[i].status # "cost"
NoDoubleCount == Scenario = "duplicate" => DuplicateEvidenceCannotDoubleCount
PublicationCoherent == consumerResult = publicResult /\ publicResult = result
====
