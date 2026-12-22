---- MODULE AssessmentWs308 ----
EXTENDS Naturals, Integers, Sequences, FiniteSets

CONSTANT Scenario
FeeRate == 100
VARIABLES phase, result, publicResult, consumerResult
vars == <<phase, result, publicResult, consumerResult>>
Scenarios == {"happy", "missing", "scope", "counterexample", "duplicate", "threshold", "boundary-above", "retained", "unpriced", "outside-lookback", "stale-rate", "class-mismatch", "recovery", "missing-field", "missing-deleted", "invalid-interval", "empty-subject", "happy-standard", "happy-one-zone", "happy-instant", "happy-flexible", "happy-deep"}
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
Evidence(id) == [id |-> id, kind |-> ExpectedKind(id), subject |-> IF Scenario = "empty-subject" THEN "" ELSE "bucket/key/version-7",
    reference |-> "s3-delete-event-17",     stored |-> IF Scenario = "missing-field" THEN Missing ELSE 10,
    deleted |-> IF Scenario = "missing-deleted" THEN Missing ELSE IF Scenario = "invalid-interval" THEN 9 ELSE 10 + ExpectedDays(id),
    lookbackStart |-> IF Scenario = "outside-lookback" THEN -400 ELSE 0, scope |-> Scenario # "scope",
    observed |-> IF Scenario = "missing" THEN "missing"
                    ELSE IF Scenario = "counterexample" THEN "absent" ELSE "observed",
    protected |-> Scenario = "retained",     gib |-> 3, rate |-> Scenario # "unpriced",
    ratePeriod |-> IF Scenario = "stale-rate" THEN 19 ELSE 10 + ExpectedDays(id)]

ItemClassify(e) ==
    IF e.kind \notin IDs \/ e.kind # e.id THEN "no-match"
    ELSE IF ~e.scope THEN "not-assessed"
    ELSE IF e.observed = "missing" THEN "not-assessed"
    ELSE IF e.observed = "absent" THEN "no-match"
    ELSE IF e.subject = "" \/ e.reference = "" THEN "not-assessed"
    ELSE IF e.stored = Missing \/ e.deleted = Missing \/ e.lookbackStart = Missing THEN "not-assessed"
    ELSE IF e.deleted - e.lookbackStart < 0 \/ e.deleted - e.lookbackStart > 366 THEN "not-assessed"
    ELSE IF e.deleted - e.stored < 0 THEN "not-assessed"
    ELSE IF e.protected THEN "not-assessed"
    ELSE IF e.deleted - e.stored >= MinimumDays(e.id) THEN "no-match"
    ELSE IF ~e.rate \/ e.ratePeriod # e.deleted THEN "not-assessed" ELSE "cost"

CostDays(e) == MinimumDays(e.id) - (e.deleted - e.stored)
CostAmount(e) ==
    LET numerator == FeeRateFor(e.id) * CostDays(e) * e.gib
        denominator == 30
        amount == (numerator \div denominator)
    IN amount
Item(e) == IF ItemClassify(e) = "cost"
    THEN [status |-> "cost", id |-> e.id, subject |-> e.subject, evidence |-> e.reference,
          period |-> e.deleted, daysShort |-> CostDays(e),
          quantityUnit |-> "GBMonth", amount |-> CostAmount(e),
          reason |-> "none"]
    ELSE [status |-> ItemClassify(e), id |-> e.id, subject |-> e.subject, evidence |-> e.reference,
          period |-> IF e.deleted = Missing THEN Missing ELSE e.deleted, daysShort |-> 0, quantityUnit |-> "none", amount |-> 0,
          reason |-> IF e.subject = "" THEN "missing-subject"
                     ELSE IF e.protected THEN "protected-or-retained" ELSE "not-assessed"]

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
    !.period = IF DuplicateInputs[2 * i - 1].deleted = Missing THEN Missing ELSE DuplicateInputs[2 * i - 1].deleted]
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
    (phase = "accepted" => \A i \in 1..Len(consumerResult): consumerResult[i].subject = "bucket/key/version-7")
RecoveryReturnsPricedOutcomes == Scenario = "recovery" /\ phase = "published" =>
    Len(consumerResult) = 5 /\ \A i \in 1..Len(consumerResult): consumerResult[i].status = "cost"
RejectedRecoveryHasNoCost == Scenario = "recovery" /\ phase = "rejected" =>
    \A i \in 1..Len(consumerResult): consumerResult[i].status # "cost"
RecoveryCompletes == Scenario = "recovery" => <> (phase = "published")
MissingEvidenceIsUnknown == Scenario = "missing" =>
    \A id \in IDs: GoodItems[id].status = "not-assessed"
MissingFieldIsUnknown == Scenario = "missing-field" =>
    \A id \in IDs: GoodItems[id].status = "not-assessed" /\ GoodItems[id].amount = 0
MissingDeletedDateIsUnknown == Scenario = "missing-deleted" /\ phase = "published" =>
        \A id \in IDs: GoodItems[id].status = "not-assessed" /\ GoodItems[id].period = Missing /\ GoodItems[id].amount = 0 /\ GoodItems[id].reason = "not-assessed"
EmptySubjectGuard == Scenario = "empty-subject" =>
    LET item == Item(Evidence("standard-ia"))
    IN item.status = "not-assessed" /\ item.reason = "missing-subject"

EmptySubjectIsUnknown == Scenario = "empty-subject" =>
    \A id \in IDs: GoodItems[id].status = "not-assessed" /\
        GoodItems[id].amount = 0 /\ GoodItems[id].reason = "missing-subject"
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
DuplicateEvidenceCannotDoubleCount == Scenario = "duplicate" /\ phase = "published" =>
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
        consumerResult[i].period = (IF DuplicateInputs[2 * i - 1].deleted = Missing THEN Missing ELSE DuplicateInputs[2 * i - 1].deleted) /\
    DuplicateReportIsDeduplicated /\ (consumerResult = DuplicateReport)

Init == /\ Scenario \in Scenarios
        /\ phase = "ready"
        /\ result = <<>>
        /\ publicResult = <<>>
        /\ consumerResult = <<>>
Assess == /\ phase = "ready"
         /\ result' = (IF Scenario = "duplicate"
               THEN DuplicateBatch
               ELSE [i \in 1..Len(ActiveSequence) |-> GoodItems[ActiveSequence[i]]])
         /\ publicResult' = (IF Scenario = "duplicate"
               THEN DuplicateReport
               ELSE result')
         /\ consumerResult' = publicResult'
         /\ phase' = IF Scenario = "recovery" THEN "accepted" ELSE "published"
RecoveryReportIsExact == Scenario = "recovery" /\ phase = "published" =>
    Len(consumerResult) = 5 /\
    \A i \in 1..5: consumerResult[i].id = IDSequence[i] /\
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
         /\ result' = [i \in 1..5 |-> Item([Evidence(IDSequence[i]) EXCEPT !.scope = FALSE])]
         /\ publicResult' = result'
         /\ consumerResult' = publicResult'
         /\ phase' = "rejected"
Recover == /\ Scenario = "recovery" /\ phase = "rejected"
          /\ result' = [i \in 1..5 |-> GoodItems[IDSequence[i]]]
         /\ publicResult' = result'
         /\ consumerResult' = publicResult'
         /\ phase' = "published"
PublishedStutter == /\ phase = "published" /\ UNCHANGED vars
Next == Assess \/ Reject \/ Recover \/ PublishedStutter
Spec == Init /\ [][Next]_vars /\ WF_vars(Assess) /\ WF_vars(Reject) /\ WF_vars(Recover)
PublicationNotReached == phase # "published"

TypeOK == /\ phase \in {"ready", "accepted", "rejected", "published"}
           /\ result \in Seq([status : {"cost", "no-match", "not-assessed"}, id : IDs \cup {"none"},
               subject : {"bucket/key/version-7", "none", ""}, evidence : {"s3-delete-event-17", "none"},
               period : -1..1000, daysShort : 0..180, quantityUnit : {"GBMonth", "none"},
               amount : 0..54000, reason : {"none", "duplicate-evidence", "not-assessed", "protected-or-retained", "missing-subject"}])
           /\ publicResult \in Seq([status : {"cost", "no-match", "not-assessed"}, id : IDs \cup {"none"},
               subject : {"bucket/key/version-7", "none", ""}, evidence : {"s3-delete-event-17", "none"},
               period : -1..1000, daysShort : 0..180, quantityUnit : {"GBMonth", "none"},
               amount : 0..54000, reason : {"none", "duplicate-evidence", "not-assessed", "protected-or-retained", "missing-subject"}])
           /\ consumerResult \in Seq([status : {"cost", "no-match", "not-assessed"}, id : IDs \cup {"none"},
               subject : {"bucket/key/version-7", "none", ""}, evidence : {"s3-delete-event-17", "none"},
               period : -1..1000, daysShort : 0..180, quantityUnit : {"GBMonth", "none"},
               amount : 0..54000, reason : {"none", "duplicate-evidence", "not-assessed", "protected-or-retained", "missing-subject"}])
EligibilityIsolatesCheck == OnlyEligibleID
ThresholdEitherSide == IF Scenario = "threshold" THEN ThresholdNoMatch
                      ELSE (Scenario = "happy") =>
                          \A id \in IDs: GoodItems[id].status = "cost" /\ GoodItems[id].daysShort = 1
PublishedIDsMatchInput == Scenario = "happy" /\ phase = "published" =>
    Len(consumerResult) = Len(IDSequence) /\
    \A i \in 1..Len(IDSequence):
        consumerResult[i].id = IDSequence[i] /\ consumerResult[i].status = "cost"
NotAssessedHasNoSavings == MissingUnknown /\ ScopeUnknown
ActiveCounterexampleHasNoMatch == CounterexampleNoMatch /\ ClassMismatchIsNoMatch
UnpricedIsUnknown == UnpricedNoAssessment /\ StaleRateIsUnknown
PricedCostsHaveProvenSubjectAndEvidence == \A i \in 1..Len(result):
    result[i].status = "cost" => (result[i].subject = "bucket/key/version-7" /\ result[i].evidence = "s3-delete-event-17")
NoUnverifiedPublication == Scenario \in {"missing", "scope", "retained", "missing-field", "missing-deleted", "invalid-interval", "empty-subject"} =>
    (\A i \in 1..Len(consumerResult): consumerResult[i].status # "cost")
NoDoubleCount == Scenario = "duplicate" /\ phase = "published" => DuplicateEvidenceCannotDoubleCount
PublicationCoherent == consumerResult = publicResult /\ publicResult = result
====
