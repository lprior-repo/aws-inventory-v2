---- MODULE AssessmentWs304 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "conflict", "duplicate", "lookback", "recovery"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiws304"
CurInputID == "aws-inventory-v2-aiws304"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"cold-ia", "archive-breakeven"}
StorageClasses == {"standard", "standard-ia", "onezone-ia", "glacier", "deep-archive"}
Classifications == {"below-threshold", "error", "not-assessed", "not-assessed-invalid-policy",
                    "not-assessed-unpriced", "not-eligible", "priced"}
Missing == -1
NoQuoteReason == "no-authoritative-catalog-quote"

ColdIaLookback == 30
ArchiveLookback == 90
ThresholdPolicySamplesUSDHundredths == {-1, 0, 1, 2, 10}
(* Policy gates are USD hundredths/month. Nonnegative gates are valid but
   cannot produce priced/below-threshold outcomes without an authoritative quote. *)
CheckClass(check) ==
    IF check = "cold-ia"
    THEN {"standard-ia", "onezone-ia"}
    ELSE {"glacier", "deep-archive"}
CheckLookback(check) ==
    IF check = "cold-ia" THEN ColdIaLookback ELSE ArchiveLookback

(* Policy gates are USD hundredths/month. The production decision validates
   only that a gate is nonnegative; without an authoritative quote it does not
   compare a fabricated component price or emit priced/below-threshold savings. *)
ThresholdPolicyValidity(input) ==
    IF input.obj.threshold < 0
    THEN "not-assessed-invalid-policy"
    ELSE "not-assessed-unpriced"
ThresholdPolicyValidityCoverage ==
    /\ ThresholdPolicySamplesUSDHundredths = {-1, 0, 1, 2, 10}
    /\ \A threshold \in ThresholdPolicySamplesUSDHundredths :
         /\ ThresholdPolicyValidity(Input("cold-ia", Object(1, "standard-ia", 100, 60, Missing, TRUE, "object", threshold, FALSE, FALSE)))
              = IF threshold < 0 THEN "not-assessed-invalid-policy" ELSE "not-assessed-unpriced"
         /\ ThresholdPolicyValidity(Input("archive-breakeven", Object(4, "deep-archive", 500, 120, 120, TRUE, "object", threshold, FALSE, FALSE)))
              = IF threshold < 0 THEN "not-assessed-invalid-policy" ELSE "not-assessed-unpriced"
LookbackBoundaryCoverage ==
    /\ ~ (29 >= ColdIaLookback)
    /\ (30 >= ColdIaLookback)
    /\ (31 >= ColdIaLookback)
    /\ ~ (89 >= ArchiveLookback)
    /\ (90 >= ArchiveLookback)
    /\ (91 >= ArchiveLookback)

Object(subject, class, gib, days, retrieval, scope, kind, threshold, duplicate, conflict) ==
    [subject |-> subject, duplicatePresent |-> duplicate,
     duplicateSubject |-> subject, kind |-> kind, scope |-> scope,
     class |-> class, duplicateClass |-> IF conflict THEN "standard" ELSE class,
     gib |-> gib, days |-> days, retrieval |-> retrieval,
     threshold |-> threshold]
Input(check, obj) == [check |-> check, obj |-> obj]

IaInput == Input("cold-ia", Object(1, "standard-ia", 100, 60, Missing, TRUE, "object", 10, FALSE, FALSE))
BoundaryIaInput == Input("cold-ia", Object(2, "onezone-ia", 100, 30, Missing, TRUE, "object", 0, FALSE, FALSE))
BelowIaInput == Input("cold-ia", Object(3, "standard-ia", 100, 60, Missing, TRUE, "object", -1, FALSE, FALSE))
IaAboveThresholdInput == Input("cold-ia", Object(16, "standard-ia", 100, 60, Missing, TRUE, "object", 1, FALSE, FALSE))
ArchiveInput == Input("archive-breakeven", Object(4, "deep-archive", 500, 120, 120, TRUE, "object", 1, FALSE, FALSE))
ArchiveBelowThresholdInput == Input("archive-breakeven", Object(13, "deep-archive", 500, 120, 120, TRUE, "object", -1, FALSE, FALSE))
ArchiveThresholdInput == Input("archive-breakeven", Object(14, "deep-archive", 500, 120, 120, TRUE, "object", 1, FALSE, FALSE))
ArchiveAboveThresholdInput == Input("archive-breakeven", Object(15, "deep-archive", 500, 120, 120, TRUE, "object", 2, FALSE, FALSE))
IaBelowLookbackInput == Input("cold-ia", Object(18, "standard-ia", 100, 29, Missing, TRUE, "object", 10, FALSE, FALSE))
IaAtLookbackInput == Input("cold-ia", Object(19, "standard-ia", 100, 30, Missing, TRUE, "object", 10, FALSE, FALSE))
IaAboveLookbackInput == Input("cold-ia", Object(20, "standard-ia", 100, 31, Missing, TRUE, "object", 10, FALSE, FALSE))
ArchiveBelowLookbackInput == Input("archive-breakeven", Object(21, "deep-archive", 500, 89, 120, TRUE, "object", 1, FALSE, FALSE))
ArchiveAtLookbackInput == Input("archive-breakeven", Object(22, "deep-archive", 500, 90, 120, TRUE, "object", 1, FALSE, FALSE))
ArchiveAboveLookbackInput == Input("archive-breakeven", Object(23, "deep-archive", 500, 91, 120, TRUE, "object", 1, FALSE, FALSE))
NoRetrievalArchiveInput == Input("archive-breakeven", Object(5, "deep-archive", 500, 120, Missing, TRUE, "object", 10, FALSE, FALSE))
MissingObservationIaInput == Input("cold-ia", Object(6, "standard-ia", 100, Missing, Missing, TRUE, "object", 10, FALSE, FALSE))
MissingQuantityIaInput == Input("cold-ia", Object(11, "standard-ia", Missing, 60, Missing, TRUE, "object", 10, FALSE, FALSE))
IncompleteScopeArchiveInput == Input("archive-breakeven", Object(7, "deep-archive", 500, 120, 120, FALSE, "object", 10, FALSE, FALSE))
WrongClassIaInput == Input("cold-ia", Object(8, "standard", 100, 60, Missing, TRUE, "object", 10, FALSE, FALSE))
WrongClassArchiveInput == Input("archive-breakeven", Object(9, "standard-ia", 500, 120, 120, TRUE, "object", 10, FALSE, FALSE))
NonObjectInput == Input("cold-ia", Object(10, "standard-ia", 100, 60, Missing, TRUE, "bucket", 10, FALSE, FALSE))
ConflictDuplicateIaInput == Input("cold-ia", Object(1, "standard-ia", 100, 60, Missing, TRUE, "object", 10, TRUE, TRUE))
HasConflictingDuplicate(input) ==
    input.obj.duplicatePresent
        /\ input.obj.subject = input.obj.duplicateSubject
        /\ input.obj.class # input.obj.duplicateClass
SameDuplicate(input) ==
    input.obj.duplicatePresent
        /\ input.obj.subject = input.obj.duplicateSubject
        /\ input.obj.class = input.obj.duplicateClass
IdenticalDuplicateIaInput == Input("cold-ia", Object(1, "standard-ia", 100, 60, Missing, TRUE, "object", 10, TRUE, FALSE))
AllInputs == {IaInput, BoundaryIaInput, BelowIaInput, ArchiveInput,
              NoRetrievalArchiveInput, MissingObservationIaInput,
              MissingQuantityIaInput, IncompleteScopeArchiveInput, WrongClassIaInput,
              WrongClassArchiveInput, NonObjectInput, ConflictDuplicateIaInput,
              ArchiveBelowThresholdInput, ArchiveThresholdInput, ArchiveAboveThresholdInput,
              IaAboveThresholdInput, IdenticalDuplicateIaInput,
              IaBelowLookbackInput, IaAtLookbackInput, IaAboveLookbackInput,
              ArchiveBelowLookbackInput, ArchiveAtLookbackInput, ArchiveAboveLookbackInput}

ObjectKindEligible(input) == input.obj.kind = "object"
EligibleClass(input) == input.obj.class \in CheckClass(input.check)
ObservationPresent(input) == input.obj.days # Missing /\ input.obj.days >= 0
Cold(input) == input.obj.days # Missing /\ input.obj.days >= CheckLookback(input.check)
QuantityValid(input) == input.obj.gib # Missing /\ input.obj.gib >= 0
RetrievalPresent(input) == input.check = "cold-ia" \/ input.obj.retrieval >= 0

Classify(input) ==
    IF HasConflictingDuplicate(input)
    THEN "error"
    ELSE IF ~ObjectKindEligible(input)
    THEN "not-eligible"
    ELSE IF ~input.obj.scope
         THEN "not-assessed"
         ELSE IF ~EligibleClass(input)
              THEN "not-eligible"
              ELSE IF ~ObservationPresent(input)
                   THEN "not-assessed"
                   ELSE IF ~Cold(input)
                        THEN "not-eligible"
                        ELSE IF ~QuantityValid(input)
                             THEN "not-assessed"
                             ELSE IF input.check = "archive-breakeven"
                                  /\ input.obj.retrieval = Missing
                                  THEN "not-assessed"
                                  ELSE IF input.check = "archive-breakeven"
                                       /\ input.obj.retrieval < 0
                                       THEN "not-assessed"
                                       ELSE IF input.obj.threshold < 0
                                            THEN "not-assessed-invalid-policy"
                                            ELSE "not-assessed-unpriced"

PolicyReason(input) ==
    IF input.obj.threshold < 0 THEN "invalid-policy" ELSE NoQuoteReason

EvidenceReason(input) ==
    IF HasConflictingDuplicate(input)
    THEN "conflicting-duplicate-evidence"
    ELSE IF ~ObjectKindEligible(input)
    THEN "not-applicable"
    ELSE IF ~input.obj.scope
         THEN "missing-dependency-scope"
         ELSE IF ~EligibleClass(input)
              THEN "not-applicable"
              ELSE IF ~ObservationPresent(input)
                   THEN "missing-observation"
                   ELSE IF ~Cold(input)
                        THEN "not-applicable"
                        ELSE IF ~QuantityValid(input)
                             THEN IF input.obj.gib = Missing
                                  THEN "missing-quantity"
                                  ELSE "missing-or-invalid-quantity"
                             ELSE IF ~RetrievalPresent(input)
                                  THEN "missing-retrieval-cost"
                                  ELSE NoQuoteReason

OutputItems(input) ==
    IF HasConflictingDuplicate(input)
    THEN <<>>
    ELSE <<[subjectId |-> input.obj.subject, checkId |-> "cold-ia",
            classification |-> Classify(Input("cold-ia", input.obj))],
          [subjectId |-> input.obj.subject, checkId |-> "archive-breakeven",
            classification |-> Classify(Input("archive-breakeven", input.obj))]>>
BatchFindingItems(input) ==
    IF HasConflictingDuplicate(input)
    THEN <<>>
    ELSE OutputItems(input)

OutputRecordDomain ==
    [subjectId : 1..23, checkId : Checks, period : 7..19,
     classification : Classifications]
FindingRecords(items, period) ==
    [index \in 1..Len(items) |->
        [subjectId |-> items[index].subjectId,
         checkId |-> items[index].checkId,
         period |-> period,
         classification |-> items[index].classification]]
HasExactlyOneOutputPerCheck(input) ==
    LET outputs == OutputItems(input)
    IN  /\ Len(outputs) = 2
        /\ \A check \in Checks :
             Cardinality({output \in Range(outputs) : output.checkId = check
                          /\ output.subjectId = input.obj.subject}) = 1
Records == {record \in OutputRecordDomain : TRUE}
RecordKey(record) == <<record.subjectId, record.checkId, record.period>>
UniqueFindingKeys(records) ==
    \A i, j \in 1..Len(records) : i # j => RecordKey(records[i]) # RecordKey(records[j])
UpsertFindings(existing, incoming) ==
    LET retained == SelectSeq(existing,
                      LAMBDA prior : ~\E next \in Range(incoming) : RecordKey(prior) = RecordKey(next))
    IN retained \o incoming
Result(input) ==
    [classification |-> Classify(input), savings |-> 0,
     outputItems |-> OutputItems(input),
     findingItems |-> BatchFindingItems(input),
     itemCount |-> Len(OutputItems(input)),
     pricing |-> IF Classify(input) = "not-assessed-unpriced"
                 THEN NoQuoteReason ELSE "not-required",
     evaluationError |-> HasConflictingDuplicate(input),
     reason |-> IF EvidenceReason(input) = NoQuoteReason
                 THEN PolicyReason(input) ELSE EvidenceReason(input),
     subjectId |-> input.obj.subject,
     checkId |-> input.check,
     input |-> input]
NoResult == Result(WrongClassIaInput)
Calls ==
    CASE Scenario = "happy" -> <<IaInput, ArchiveInput>>
      [] Scenario = "failure" -> <<IaInput, MissingObservationIaInput,
                                    MissingQuantityIaInput, IncompleteScopeArchiveInput,
                                    NoRetrievalArchiveInput, WrongClassIaInput,
                                    NonObjectInput, ConflictDuplicateIaInput>>
      [] Scenario = "edge" -> <<BelowIaInput, BoundaryIaInput, IaAboveThresholdInput,
                                  ArchiveBelowThresholdInput, ArchiveThresholdInput,
                                  ArchiveAboveThresholdInput, IaBelowLookbackInput,
                                  IaAtLookbackInput, IaAboveLookbackInput,
                                  ArchiveBelowLookbackInput, ArchiveAtLookbackInput,
                                  ArchiveAboveLookbackInput>>
      [] Scenario = "conflict" -> <<IaInput, ConflictDuplicateIaInput>>
      [] Scenario = "duplicate" -> <<IaInput, IdenticalDuplicateIaInput>>
      [] Scenario = "lookback" -> <<IaBelowLookbackInput, IaAtLookbackInput,
                                     IaAboveLookbackInput, ArchiveBelowLookbackInput,
                                     ArchiveAtLookbackInput, ArchiveAboveLookbackInput>>
      [] Scenario = "recovery" -> <<IaInput, ConflictDuplicateIaInput, IaInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}

VARIABLES phase, call, callPeriod, public_result, consumer_result, history, findings, publication
vars == <<phase, call, callPeriod, public_result, consumer_result, history, findings, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ callPeriod = 7
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ findings = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ findings' = IF result.evaluationError
                         THEN findings
                         ELSE UpsertFindings(findings, FindingRecords(result.findingItems, callPeriod))
          /\ callPeriod' = IF result.evaluationError THEN callPeriod ELSE callPeriod + 1
          /\ publication' = <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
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
    /\ callPeriod \in 7..CallLimit + 7
    /\ Len(history) <= CallLimit
    /\ findings \in Seq(Records)
    /\ UniqueFindingKeys(findings)
    /\ publication = <<>>

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.obj.class \in StorageClasses
         /\ input.obj.kind \in {"object", "bucket"}
         /\ input.obj.scope \in BOOLEAN
         /\ input.obj.gib \in {Missing} \cup 0..1000
         /\ input.obj.days \in {Missing} \cup 0..1000
         /\ input.obj.retrieval \in {Missing} \cup 0..10000
         /\ input.obj.threshold \in ThresholdPolicySamplesUSDHundredths
         /\ input.obj.duplicateSubject \in 1..23
         /\ input.obj.duplicatePresent \in BOOLEAN
         /\ input.obj.duplicateClass \in StorageClasses

EligibilityIsolatesCheck ==
    /\ ThresholdPolicyValidityCoverage
    /\ LookbackBoundaryCoverage
    /\ \A input \in AllInputs :
         SameDuplicate(input) => HasExactlyOneOutputPerCheck(input)
    /\ \A input \in AllInputs :
        ((~ObjectKindEligible(input) \/ ~EligibleClass(input))
            /\ ~HasConflictingDuplicate(input))
            => Classify(input) = "not-eligible"
    /\ Classify(WrongClassIaInput) = "not-eligible"
    /\ Classify(WrongClassArchiveInput) = "not-eligible"
    /\ Classify(NonObjectInput) = "not-eligible"
    /\ Classify(IaInput) = "not-assessed-unpriced"
    /\ ~HasConflictingDuplicate(IaInput)
    /\ HasConflictingDuplicate(ConflictDuplicateIaInput)
    /\ SameDuplicate(IdenticalDuplicateIaInput)
    /\ HasExactlyOneOutputPerCheck(IdenticalDuplicateIaInput)
    /\ Result(IdenticalDuplicateIaInput).itemCount = 2
    /\ Result(IdenticalDuplicateIaInput).outputItems[1].checkId = "cold-ia"
    /\ Result(IdenticalDuplicateIaInput).outputItems[1].subjectId = 1
    /\ Result(IdenticalDuplicateIaInput).outputItems[2].checkId = "archive-breakeven"
    /\ Result(IdenticalDuplicateIaInput).outputItems[2].subjectId = 1
    /\ Result(IdenticalDuplicateIaInput).savings = 0
    /\ ~Result(IdenticalDuplicateIaInput).evaluationError
    /\ Result(ConflictDuplicateIaInput).evaluationError = TRUE
    /\ Classify(ConflictDuplicateIaInput) = "error"
    /\ ConflictDuplicateIaInput.obj.subject = ConflictDuplicateIaInput.obj.duplicateSubject
    /\ ConflictDuplicateIaInput.obj.class = "standard-ia"
    /\ ConflictDuplicateIaInput.obj.duplicateClass = "standard"
     /\ Result(ConflictDuplicateIaInput).savings = 0
     /\ Result(ConflictDuplicateIaInput).itemCount = 0
     /\ Len(Result(ConflictDuplicateIaInput).outputItems) = 0
     /\ Len(Result(ConflictDuplicateIaInput).findingItems) = 0
    /\ Classify(ArchiveInput) = "not-assessed-unpriced"

NoQuoteMeansNoSavings ==
    /\ \A input \in AllInputs : Result(input).savings = 0
    /\ Result(IaInput).reason = NoQuoteReason
    /\ Result(IaInput).pricing = NoQuoteReason
    /\ Result(ArchiveInput).reason = NoQuoteReason
    /\ Result(ArchiveInput).pricing = NoQuoteReason
    /\ Result(MissingObservationIaInput).reason = "missing-observation"
    /\ Result(IncompleteScopeArchiveInput).reason = "missing-dependency-scope"
    /\ Result(NoRetrievalArchiveInput).reason = "missing-retrieval-cost"
    /\ Result(MissingQuantityIaInput).reason = "missing-quantity"
    /\ Result(BelowIaInput).reason = "invalid-policy"
    /\ Result(BoundaryIaInput).reason = NoQuoteReason
    /\ Classify(IaInput) = "not-assessed-unpriced"
    /\ Classify(BoundaryIaInput) = "not-assessed-unpriced"
    /\ Classify(BelowIaInput) = "not-assessed-invalid-policy"
    /\ Classify(ArchiveInput) = "not-assessed-unpriced"
    /\ ~Result(IaInput).evaluationError
    /\ Classify(NoRetrievalArchiveInput) = "not-assessed"
    /\ Result(IaInput).savings = 0
    /\ Result(ArchiveInput).savings = 0
    /\ Result(BelowIaInput).savings = 0
    /\ Result(ArchiveBelowThresholdInput).reason = "invalid-policy"
    /\ Result(ArchiveThresholdInput).reason = NoQuoteReason
    /\ Result(ArchiveAboveThresholdInput).reason = NoQuoteReason
    /\ Classify(ArchiveBelowThresholdInput) = "not-assessed-invalid-policy"
    /\ Classify(ArchiveThresholdInput) = "not-assessed-unpriced"
    /\ ArchiveThresholdInput.obj.threshold = 1
    /\ Classify(ArchiveAboveThresholdInput) = "not-assessed-unpriced"
    /\ ArchiveAboveThresholdInput.obj.threshold = 2
    /\ Result(ArchiveAboveThresholdInput).savings = 0
    /\ Result(IaAboveThresholdInput).reason = NoQuoteReason
    /\ IaAboveThresholdInput.obj.threshold = 1
    /\ Result(IaAboveThresholdInput).pricing = NoQuoteReason
    /\ Classify(IaAboveThresholdInput) = "not-assessed-unpriced"
    /\ Result(IaAboveThresholdInput).savings = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

MissingRequiredEvidenceIsUnknown ==
    /\ Result(MissingObservationIaInput).classification = "not-assessed"
    /\ Result(MissingObservationIaInput).reason = "missing-observation"
    /\ Result(MissingQuantityIaInput).classification = "not-assessed"
    /\ Result(MissingQuantityIaInput).reason = "missing-quantity"
    /\ Result(IncompleteScopeArchiveInput).classification = "not-assessed"
    /\ Result(IncompleteScopeArchiveInput).reason = "missing-dependency-scope"
    /\ Result(NoRetrievalArchiveInput).classification = "not-assessed"
    /\ Result(NoRetrievalArchiveInput).reason = "missing-retrieval-cost"

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ publication = <<>>
    /\ (public_result.classification \in Classifications
        => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

DispositionAwareEvidence ==
    /\ \A input \in AllInputs : Result(input).savings = 0
    /\ Result(BelowIaInput).reason = "invalid-policy"
    /\ Result(BoundaryIaInput).reason = NoQuoteReason
    /\ Result(ConflictDuplicateIaInput).evaluationError = TRUE
    /\ Classify(ConflictDuplicateIaInput) = "error"
    /\ ~Result(IaInput).evaluationError
    /\ publication = <<>>

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(IaInput)
    /\ history[1].classification = "not-assessed-unpriced"
    /\ history[1].savings = 0
    /\ history[2] = Result(ArchiveInput)
    /\ history[2].classification = "not-assessed-unpriced"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 8
    /\ history[1] = Result(IaInput)
    /\ history[1].classification = "not-assessed-unpriced"
    /\ history[2] = Result(MissingObservationIaInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "missing-observation"
    /\ history[3] = Result(MissingQuantityIaInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].reason = "missing-quantity"
    /\ history[4] = Result(IncompleteScopeArchiveInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].reason = "missing-dependency-scope"
    /\ history[5] = Result(NoRetrievalArchiveInput)
    /\ history[5].classification = "not-assessed"
    /\ history[5].reason = "missing-retrieval-cost"
    /\ history[6] = Result(WrongClassIaInput)
    /\ history[6].classification = "not-eligible"
    /\ history[7] = Result(NonObjectInput)
    /\ history[7].classification = "not-eligible"
    /\ history[8] = Result(ConflictDuplicateIaInput)
    /\ history[8].classification = "error"
    /\ history[8].evaluationError = TRUE
    /\ history[8].savings = 0
    /\ public_result = history[8]
    /\ consumer_result = history[8]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ ThresholdPolicyValidityCoverage
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 12
    /\ history[1] = Result(BelowIaInput)
    /\ history[1].classification = "not-assessed-invalid-policy"
    /\ history[1].reason = "invalid-policy"
    /\ history[1].input.obj.threshold = -1
    /\ history[1].input.check = "cold-ia"
    /\ history[2] = Result(BoundaryIaInput)
    /\ history[2].classification = "not-assessed-unpriced"
    /\ history[2].reason = NoQuoteReason
    /\ history[2].input.obj.threshold = 0
    /\ history[2].pricing = NoQuoteReason
    /\ history[2].savings = 0
    /\ ~history[2].evaluationError
    /\ history[3] = Result(IaAboveThresholdInput)
    /\ history[3].classification = "not-assessed-unpriced"
    /\ history[3].reason = NoQuoteReason
    /\ history[3].savings = 0
    /\ history[3].input.obj.threshold = 1
    /\ history[3].pricing = NoQuoteReason
    /\ history[4] = Result(ArchiveBelowThresholdInput)
    /\ history[4].classification = "not-assessed-invalid-policy"
    /\ history[4].reason = "invalid-policy"
    /\ history[4].input.obj.threshold = -1
    /\ history[4].input.check = "archive-breakeven"
    /\ history[5] = Result(ArchiveThresholdInput)
    /\ history[5].classification = "not-assessed-unpriced"
    /\ history[5].reason = NoQuoteReason
    /\ history[5].input.obj.threshold = 1
    /\ history[5].input.check = "archive-breakeven"
    /\ history[5].pricing = NoQuoteReason
    /\ history[5].savings = 0
    /\ history[6] = Result(ArchiveAboveThresholdInput)
    /\ history[6].classification = "not-assessed-unpriced"
    /\ history[6].reason = NoQuoteReason
    /\ history[6].input.obj.threshold = 2
    /\ history[6].input.check = "archive-breakeven"
    /\ history[6].pricing = NoQuoteReason
    /\ history[6].savings = 0
    /\ ~history[6].evaluationError
    /\ history[7] = Result(IaBelowLookbackInput)
    /\ history[7].classification = "not-eligible"
    /\ history[7].input.obj.days = 29
    /\ history[7].reason = "not-applicable"
    /\ history[7].savings = 0
    /\ history[8] = Result(IaAtLookbackInput)
    /\ history[8].classification = "not-assessed-unpriced"
    /\ history[8].input.obj.days = 30
    /\ history[8].reason = NoQuoteReason
    /\ history[8].savings = 0
    /\ history[9] = Result(IaAboveLookbackInput)
    /\ history[9].classification = "not-assessed-unpriced"
    /\ history[9].input.obj.days = 31
    /\ history[9].reason = NoQuoteReason
    /\ history[9].savings = 0
    /\ history[10] = Result(ArchiveBelowLookbackInput)
    /\ history[10].classification = "not-eligible"
    /\ history[10].input.obj.days = 89
    /\ history[10].reason = "not-applicable"
    /\ history[10].savings = 0
    /\ history[11] = Result(ArchiveAtLookbackInput)
    /\ history[11].classification = "not-assessed-unpriced"
    /\ history[11].input.obj.days = 90
    /\ history[11].reason = NoQuoteReason
    /\ history[11].savings = 0
    /\ history[12] = Result(ArchiveAboveLookbackInput)
    /\ history[12].classification = "not-assessed-unpriced"
    /\ history[12].input.obj.days = 91
    /\ history[12].reason = NoQuoteReason
    /\ history[12].savings = 0
    /\ public_result = history[12]
    /\ consumer_result = history[12]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

ConflictWitness ==
    /\ Scenario = "conflict"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(IaInput)
    /\ history[1].classification = "not-assessed-unpriced"
    /\ ~history[1].evaluationError
    /\ history[2] = Result(ConflictDuplicateIaInput)
    /\ history[2].subjectId = history[1].subjectId
    /\ history[2].classification = "error"
    /\ history[2].evaluationError = TRUE
    /\ history[2].itemCount = 0
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

NotReachedConflict == ~ConflictWitness

DuplicateWitness ==
    /\ Scenario = "duplicate"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(IaInput)
    /\ ~history[1].evaluationError
    /\ history[2] = Result(IdenticalDuplicateIaInput)
    /\ history[2].classification = "not-assessed-unpriced"
    /\ ~history[2].evaluationError
    /\ history[2].itemCount = 2
    /\ history[2].outputItems[1].subjectId = history[1].subjectId
    /\ history[2].outputItems[1].checkId = "cold-ia"
    /\ history[2].outputItems[2].subjectId = history[1].subjectId
    /\ history[2].outputItems[2].checkId = "archive-breakeven"
    /\ HasExactlyOneOutputPerCheck(IdenticalDuplicateIaInput)
    /\ findings = UpsertFindings(FindingRecords(history[1].findingItems, 7),
                                FindingRecords(history[2].findingItems, 8))
    /\ UniqueFindingKeys(findings)
    /\ Len(findings) = 4
    /\ findings[1].period = 7
    /\ findings[2].period = 7
    /\ findings[3].period = 8
    /\ findings[4].period = 8
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

NotReachedDuplicate == ~DuplicateWitness

LookbackWitness ==
    /\ Scenario = "lookback"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 6
    /\ history[1] = Result(IaBelowLookbackInput)
    /\ history[1].classification = "not-eligible"
    /\ history[1].reason = "not-applicable"
    /\ history[2] = Result(IaAtLookbackInput)
    /\ history[2].classification = "not-assessed-unpriced"
    /\ history[2].reason = NoQuoteReason
    /\ history[2].savings = 0
    /\ history[3] = Result(IaAboveLookbackInput)
    /\ history[3].classification = "not-assessed-unpriced"
    /\ history[3].reason = NoQuoteReason
    /\ history[3].savings = 0
    /\ history[4] = Result(ArchiveBelowLookbackInput)
    /\ history[4].classification = "not-eligible"
    /\ history[5] = Result(ArchiveAtLookbackInput)
    /\ history[5].classification = "not-assessed-unpriced"
    /\ history[5].reason = NoQuoteReason
    /\ history[5].savings = 0
    /\ history[6] = Result(ArchiveAboveLookbackInput)
    /\ history[6].classification = "not-assessed-unpriced"
    /\ history[6].reason = NoQuoteReason
    /\ history[6].savings = 0
    /\ public_result = history[6]
    /\ consumer_result = history[6]
    /\ publication = <<>>

NotReachedLookback == ~LookbackWitness

RecoveryWitness ==
    LET priorFindings == FindingRecords(history[1].findingItems, 7)
    IN  /\ Scenario = "recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(IaInput)
    /\ history[1].classification = "not-assessed-unpriced"
    /\ history[1].itemCount = 2
    /\ history[2] = Result(ConflictDuplicateIaInput)
    /\ history[2].evaluationError = TRUE
    /\ history[2].itemCount = 0
    /\ Len(history[2].findingItems) = 0
    /\ history[2].savings = 0
    /\ UniqueFindingKeys(priorFindings)
    /\ Len(priorFindings) = 2
    /\ history[3] = Result(IaInput)
    /\ history[3].classification = "not-assessed-unpriced"
    /\ history[3].itemCount = 2
    /\ history[3].pricing = NoQuoteReason
    /\ history[3].savings = 0
    /\ findings = UpsertFindings(priorFindings, FindingRecords(history[3].findingItems, 8))
    /\ UniqueFindingKeys(findings)
    /\ Len(findings) = 4
    /\ findings[1].period = 7
    /\ findings[2].period = 7
    /\ findings[3].period = 8
    /\ findings[4].period = 8
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

NotReachedRecovery == ~RecoveryWitness
====
