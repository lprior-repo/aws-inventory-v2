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
MissingSentinel == -1000001
NoQuoteReason == "no-authoritative-catalog-quote"

ColdIaLookback == 30
ArchiveLookback == 90
ThresholdPolicySamplesUSDHundredths == {-1, 0, 1, 2, 10}

CheckClass(check) ==
    IF check = "cold-ia"
    THEN {"standard-ia", "onezone-ia"}
    ELSE {"glacier", "deep-archive"}
CheckLookback(check) ==
    IF check = "cold-ia" THEN ColdIaLookback ELSE ArchiveLookback
ThresholdPolicyValidity(input) ==
    IF input.obj.threshold < 0
    THEN "not-assessed-invalid-policy"
    ELSE "not-assessed-unpriced"
ThresholdPolicyValidityCoverage ==
    /\ ThresholdPolicySamplesUSDHundredths = {-1, 0, 1, 2, 10}
    /\ \A threshold \in ThresholdPolicySamplesUSDHundredths :
         /\ ThresholdPolicyValidity([check |-> "cold-ia", obj |-> [subject |-> 1, threshold |-> threshold]])
              = IF threshold < 0 THEN "not-assessed-invalid-policy" ELSE "not-assessed-unpriced"
         /\ ThresholdPolicyValidity([check |-> "archive-breakeven", obj |-> [subject |-> 4, threshold |-> threshold]])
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
     duplicateSubject |-> subject, kind |-> kind, duplicateKind |-> kind,
     scope |-> scope, duplicateScope |-> scope,
     class |-> class, duplicateClass |-> class,
     gib |-> gib, duplicateGib |-> IF conflict THEN gib + 1 ELSE gib,
     days |-> days, duplicateDays |-> days,
     retrieval |-> retrieval, duplicateRetrieval |-> retrieval,
     retentionLocked |-> FALSE, duplicateRetentionLocked |-> FALSE,
     threshold |-> threshold]
Ws304Input(check, obj) == [check |-> check, obj |-> obj]

ObjectEvidence(obj) ==
     [subjectId |-> obj.subject, resourceKind |-> obj.kind,
     storageClass |-> obj.class, scopeComplete |-> obj.scope,
     storedGib |-> obj.gib, accessDays |-> obj.days,
     retrievalCost |-> obj.retrieval, retentionLocked |-> obj.retentionLocked]
DuplicateEvidence(obj) ==
    [subjectId |-> obj.duplicateSubject, resourceKind |-> obj.duplicateKind,
     storageClass |-> obj.duplicateClass, scopeComplete |-> obj.duplicateScope,
     storedGib |-> obj.duplicateGib, accessDays |-> obj.duplicateDays,
     retrievalCost |-> obj.duplicateRetrieval, retentionLocked |-> obj.duplicateRetentionLocked]

IaInput == Ws304Input("cold-ia", Object(1, "standard-ia", 100, 60, MissingSentinel, TRUE, "object", 10, FALSE, FALSE))
BoundaryIaInput == Ws304Input("cold-ia", Object(2, "onezone-ia", 100, 30, MissingSentinel, TRUE, "object", 0, FALSE, FALSE))
BelowIaInput == Ws304Input("cold-ia", Object(3, "standard-ia", 100, 60, MissingSentinel, TRUE, "object", -1, FALSE, FALSE))
IaAboveThresholdInput == Ws304Input("cold-ia", Object(16, "standard-ia", 100, 60, MissingSentinel, TRUE, "object", 1, FALSE, FALSE))
ArchiveInput == Ws304Input("archive-breakeven", Object(4, "deep-archive", 500, 120, 120, TRUE, "object", 1, FALSE, FALSE))
ArchiveBelowThresholdInput == Ws304Input("archive-breakeven", Object(13, "deep-archive", 500, 120, 120, TRUE, "object", -1, FALSE, FALSE))
ArchiveThresholdInput == Ws304Input("archive-breakeven", Object(14, "deep-archive", 500, 120, 120, TRUE, "object", 1, FALSE, FALSE))
ArchiveAboveThresholdInput == Ws304Input("archive-breakeven", Object(15, "deep-archive", 500, 120, 120, TRUE, "object", 2, FALSE, FALSE))
IaBelowLookbackInput == Ws304Input("cold-ia", Object(18, "standard-ia", 100, 29, MissingSentinel, TRUE, "object", 10, FALSE, FALSE))
IaAtLookbackInput == Ws304Input("cold-ia", Object(19, "standard-ia", 100, 30, MissingSentinel, TRUE, "object", 10, FALSE, FALSE))
IaAboveLookbackInput == Ws304Input("cold-ia", Object(20, "standard-ia", 100, 31, MissingSentinel, TRUE, "object", 10, FALSE, FALSE))
ArchiveBelowLookbackInput == Ws304Input("archive-breakeven", Object(21, "deep-archive", 500, 89, 120, TRUE, "object", 1, FALSE, FALSE))
ArchiveAtLookbackInput == Ws304Input("archive-breakeven", Object(22, "deep-archive", 500, 90, 120, TRUE, "object", 1, FALSE, FALSE))
ArchiveAboveLookbackInput == Ws304Input("archive-breakeven", Object(23, "deep-archive", 500, 91, 120, TRUE, "object", 1, FALSE, FALSE))
NegativeObservationIaInput == Ws304Input("cold-ia", Object(24, "standard-ia", 100, -1, MissingSentinel, TRUE, "object", 10, FALSE, FALSE))
NegativeObservationArchiveInput == Ws304Input("archive-breakeven", Object(27, "deep-archive", 500, -1, 120, TRUE, "object", 1, FALSE, FALSE))
NegativeQuantityIaInput == Ws304Input("cold-ia", Object(25, "standard-ia", -1, 60, MissingSentinel, TRUE, "object", 10, FALSE, FALSE))
NegativeRetrievalArchiveInput == Ws304Input("archive-breakeven", Object(26, "deep-archive", 500, 120, -1, TRUE, "object", 1, FALSE, FALSE))
NoRetrievalArchiveInput == Ws304Input("archive-breakeven", Object(5, "deep-archive", 500, 120, MissingSentinel, TRUE, "object", 10, FALSE, FALSE))
MissingObservationIaInput == Ws304Input("cold-ia", Object(6, "standard-ia", 100, MissingSentinel, MissingSentinel, TRUE, "object", 10, FALSE, FALSE))
MissingQuantityIaInput == Ws304Input("cold-ia", Object(11, "standard-ia", MissingSentinel, 60, MissingSentinel, TRUE, "object", 10, FALSE, FALSE))
IncompleteScopeArchiveInput == Ws304Input("archive-breakeven", Object(7, "deep-archive", 500, 120, 120, FALSE, "object", 10, FALSE, FALSE))
WrongClassIaInput == Ws304Input("cold-ia", Object(8, "standard", 100, 60, MissingSentinel, TRUE, "object", 10, FALSE, FALSE))
WrongClassArchiveInput == Ws304Input("archive-breakeven", Object(9, "standard-ia", 500, 120, 120, TRUE, "object", 10, FALSE, FALSE))
NonObjectInput == Ws304Input("cold-ia", Object(10, "standard-ia", 100, 60, MissingSentinel, TRUE, "bucket", 10, FALSE, FALSE))
ConflictDuplicateIaInput == Ws304Input("cold-ia", Object(1, "standard-ia", 100, 60, MissingSentinel, TRUE, "object", 10, TRUE, TRUE))
BatchEvidence(input) ==
    IF input.obj.duplicatePresent
    THEN <<ObjectEvidence(input.obj), DuplicateEvidence(input.obj)>>
    ELSE <<ObjectEvidence(input.obj)>>
CanonicalBatchEvidence(evidence) == evidence[1]
ConflictingBatchEvidence(evidence) ==
    \E i, j \in 1..Len(evidence) :
        i < j
        /\ evidence[i].subjectId = evidence[j].subjectId
        /\ evidence[i] # evidence[j]
HasConflictingDuplicate(input) == ConflictingBatchEvidence(BatchEvidence(input))

SameDuplicate(input) ==
    input.obj.duplicatePresent
        /\ input.obj.subject = input.obj.duplicateSubject
        /\ ObjectEvidence(input.obj) = DuplicateEvidence(input.obj)
IdenticalDuplicateIaInput == Ws304Input("cold-ia", Object(1, "standard-ia", 100, 60, MissingSentinel, TRUE, "object", 10, TRUE, FALSE))
AllInputs == {IaInput, BoundaryIaInput, BelowIaInput, ArchiveInput,
              NoRetrievalArchiveInput, MissingObservationIaInput,
              MissingQuantityIaInput, IncompleteScopeArchiveInput, WrongClassIaInput,
              WrongClassArchiveInput, NonObjectInput, ConflictDuplicateIaInput,
              ArchiveBelowThresholdInput, ArchiveThresholdInput, ArchiveAboveThresholdInput,
              IaAboveThresholdInput, IdenticalDuplicateIaInput,
              IaBelowLookbackInput, IaAtLookbackInput, IaAboveLookbackInput,
              ArchiveBelowLookbackInput, ArchiveAtLookbackInput, ArchiveAboveLookbackInput,
              NegativeObservationIaInput, NegativeObservationArchiveInput,
              NegativeQuantityIaInput, NegativeRetrievalArchiveInput}

ObjectKindEligible(input) == input.obj.kind = "object"
EligibleClass(input) == input.obj.class \in CheckClass(input.check)

ClassifyOne(check, evidence, threshold) ==
    IF evidence.resourceKind # "object"
    THEN "not-eligible"
    ELSE IF ~evidence.scopeComplete
         THEN "not-assessed"
         ELSE IF ~(evidence.storageClass \in CheckClass(check))
              THEN "not-eligible"
              ELSE IF evidence.accessDays = MissingSentinel
                   THEN "not-assessed"
                   ELSE IF evidence.accessDays < 0
                        THEN "not-assessed"
                        ELSE IF CheckLookback(check) <= 0
                             THEN "not-assessed-invalid-policy"
                             ELSE IF evidence.accessDays < CheckLookback(check)
                                  THEN "not-eligible"
                                  ELSE IF evidence.storedGib = MissingSentinel
                                       THEN "not-assessed"
                                       ELSE IF evidence.storedGib < 0
                                            THEN "not-assessed"
                                            ELSE IF check = "archive-breakeven"
                                                 /\ evidence.retrievalCost = MissingSentinel
                                                 THEN "not-assessed"
                                                 ELSE IF check = "archive-breakeven"
                                                      /\ evidence.retrievalCost < 0
                                                      THEN "not-assessed"
                                                      ELSE IF threshold < 0
                                                           THEN "not-assessed-invalid-policy"
                                                           ELSE "not-assessed-unpriced"
ClassifyBatchCheck(check, evidence, threshold) ==
    IF ConflictingBatchEvidence(evidence)
    THEN "error"
    ELSE ClassifyOne(check, CanonicalBatchEvidence(evidence), threshold)
Classify(input) == ClassifyBatchCheck(input.check, BatchEvidence(input), input.obj.threshold)

EvidenceReasonFor(check, evidence, threshold) ==
    IF evidence.resourceKind # "object"
    THEN "not-applicable"
    ELSE IF ~evidence.scopeComplete
         THEN "missing-dependency-scope"
         ELSE IF ~(evidence.storageClass \in CheckClass(check))
              THEN "not-applicable"
              ELSE IF evidence.accessDays = MissingSentinel
                   THEN "missing-observation"
                   ELSE IF evidence.accessDays < 0
                        THEN "invalid-quantity"
                        ELSE IF CheckLookback(check) <= 0
                             THEN "invalid-policy"
                             ELSE IF evidence.accessDays < CheckLookback(check)
                                  THEN "not-applicable"
                                  ELSE IF evidence.storedGib = MissingSentinel
                                       THEN "missing-quantity"
                                       ELSE IF evidence.storedGib < 0
                                            THEN "invalid-quantity"
                                            ELSE IF check = "archive-breakeven"
                                                 /\ evidence.retrievalCost = MissingSentinel
                                                 THEN "missing-retrieval-cost"
                                                 ELSE IF check = "archive-breakeven"
                                                      /\ evidence.retrievalCost < 0
                                                      THEN "invalid-quantity"
                                                      ELSE IF threshold < 0
                                                           THEN "invalid-policy"
                                                           ELSE NoQuoteReason

EvaluateWs304Item(check, evidence, threshold) == ClassifyBatchCheck(check, evidence, threshold)
OutputItems(evidence, input) ==
    IF ConflictingBatchEvidence(evidence)
    THEN <<>>
    ELSE LET canonical == CanonicalBatchEvidence(evidence)
             coldClassification == EvaluateWs304Item("cold-ia", evidence, input.obj.threshold)
             archiveClassification == EvaluateWs304Item("archive-breakeven", evidence, input.obj.threshold)
         IN <<[subjectId |-> canonical.subjectId, checkId |-> "cold-ia",
               classification |-> coldClassification,
               pricingEvidence |-> IF coldClassification = "not-assessed-unpriced"
                                   THEN NoQuoteReason ELSE "not-required"],
             [subjectId |-> canonical.subjectId, checkId |-> "archive-breakeven",
               classification |-> archiveClassification,
               pricingEvidence |-> IF archiveClassification = "not-assessed-unpriced"
                                   THEN NoQuoteReason ELSE "not-required"]>>
BatchFindingItems(evidence, input) == OutputItems(evidence, input)

OutputRecordDomain ==
    [subjectId : 1..27, checkId : Checks, period : 7..19,
     classification : Classifications]
FindingRecords(items, period) ==
    [index \in 1..Len(items) |->
        [subjectId |-> items[index].subjectId,
         checkId |-> items[index].checkId,
         period |-> period,
         classification |-> items[index].classification]]
HasExactlyOneOutputPerCheck(input) ==
    LET evidence == BatchEvidence(input)
        outputs == OutputItems(evidence, input)
    IN  /\ Len(outputs) = 2
        /\ \A check \in Checks :
             Cardinality({index \in 1..Len(outputs) :
                          outputs[index].checkId = check
                          /\ outputs[index].subjectId = evidence[1].subjectId}) = 1
Records == {record \in OutputRecordDomain : TRUE}
RecordKey(record) == <<record.subjectId, record.checkId, record.period>>
UniqueFindingKeys(records) ==
    \A i, j \in 1..Len(records) : i # j => RecordKey(records[i]) # RecordKey(records[j])
UpsertFindings(existing, incoming) ==
    LET retained == SelectSeq(existing,
                      LAMBDA prior : ~\E index \in 1..Len(incoming) : RecordKey(prior) = RecordKey(incoming[index]))
    IN retained \o incoming
EvaluateWs304Batch(evidence, input) ==
    [classification |-> ClassifyBatchCheck(input.check, evidence, input.obj.threshold), savings |-> 0,
     outputItems |-> OutputItems(evidence, input),
     findingItems |-> BatchFindingItems(evidence, input),
     itemCount |-> Len(OutputItems(evidence, input)),
     pricing |-> IF ClassifyBatchCheck(input.check, evidence, input.obj.threshold) = "not-assessed-unpriced"
                 THEN NoQuoteReason ELSE "not-required",
     evaluationError |-> ConflictingBatchEvidence(evidence),
     reason |-> IF ConflictingBatchEvidence(evidence)
                 THEN "conflicting-duplicate-evidence"
                 ELSE EvidenceReasonFor(input.check, CanonicalBatchEvidence(evidence), input.obj.threshold),
     subjectId |-> CanonicalBatchEvidence(evidence).subjectId,
     checkId |-> input.check,
     input |-> input]
Result(input) == EvaluateWs304Batch(BatchEvidence(input), input)
ConsumerResult(batch) ==
    [evaluationError |-> batch.evaluationError,
     findingItems |-> batch.findingItems,
     itemCount |-> batch.itemCount,
     savings |-> batch.savings,
     publishedSavings |-> 0]
NoResult == Result(WrongClassIaInput)
NoConsumerResult == ConsumerResult(NoResult)
ConsumerResultDomain == {ConsumerResult(Result(input)) : input \in AllInputs}
Calls ==
    CASE Scenario = "happy" -> <<IaInput, ArchiveInput>>
      [] Scenario = "failure" -> <<IaInput, MissingObservationIaInput,
                                    MissingQuantityIaInput, IncompleteScopeArchiveInput,
                                    NoRetrievalArchiveInput, WrongClassIaInput,
                                    NonObjectInput, ConflictDuplicateIaInput,
                                    ArchiveInput, NegativeObservationArchiveInput>>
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
    /\ consumer_result = NoConsumerResult
    /\ history = <<>>
    /\ findings = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
           result == EvaluateWs304Batch(BatchEvidence(input), input)
       IN /\ public_result' = result
          /\ consumer_result' = ConsumerResult(result)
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
    /\ consumer_result \in ConsumerResultDomain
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
         /\ input.obj.gib \in {MissingSentinel} \cup -1000..1000
         /\ input.obj.days \in {MissingSentinel} \cup -1000..1000
         /\ input.obj.retrieval \in {MissingSentinel} \cup -10000..10000
         /\ input.obj.threshold \in ThresholdPolicySamplesUSDHundredths
         /\ input.obj.duplicateSubject \in 1..27
         /\ input.obj.duplicatePresent \in BOOLEAN
         /\ input.obj.duplicateClass \in StorageClasses
         /\ input.obj.duplicateKind \in {"object", "bucket"}
         /\ input.obj.duplicateScope \in BOOLEAN
         /\ input.obj.duplicateDays \in {MissingSentinel} \cup -1000..1000
         /\ input.obj.duplicateRetrieval \in {MissingSentinel} \cup -10000..10000
         /\ input.obj.duplicateGib \in {MissingSentinel} \cup -1000..1000
         /\ input.obj.duplicateRetentionLocked \in BOOLEAN

EligibilityIsolatesCheck ==
    /\ ThresholdPolicyValidityCoverage
    /\ LookbackBoundaryCoverage
    /\ \A input \in AllInputs :
         SameDuplicate(input) => HasExactlyOneOutputPerCheck(input)
    /\ \A input \in AllInputs :
        ((input.obj.kind # "object" \/ input.obj.class \notin CheckClass(input.check))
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
    /\ ConflictDuplicateIaInput.obj.duplicateClass = "standard-ia"
    /\ ConflictDuplicateIaInput.obj.gib = 100
    /\ ConflictDuplicateIaInput.obj.duplicateGib = 101
    /\ ObjectEvidence(ConflictDuplicateIaInput.obj).storedGib = 100
    /\ DuplicateEvidence(ConflictDuplicateIaInput.obj).storedGib = 101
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
    /\ public_result = NoResult => consumer_result = NoConsumerResult
    /\ (Len(history) > 0 => consumer_result = ConsumerResult(history[Len(history)]))

NoUnverifiedPublication ==
    /\ publication = <<>>
    /\ (public_result.classification \in Classifications
        => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

DispositionAwareEvidence ==
    /\ \A input \in AllInputs : Result(input).savings = 0
    /\ Result(NegativeObservationIaInput).classification = "not-assessed"
    /\ Result(NegativeObservationIaInput).reason = "invalid-quantity"
    /\ Result(NegativeObservationIaInput).savings = 0
    /\ Result(NegativeObservationArchiveInput).classification = "not-assessed"
    /\ Result(NegativeObservationArchiveInput).reason = "invalid-quantity"
    /\ Result(NegativeObservationArchiveInput).savings = 0
    /\ Result(NegativeQuantityIaInput).classification = "not-assessed"
    /\ Result(NegativeQuantityIaInput).reason = "invalid-quantity"
    /\ Result(NegativeQuantityIaInput).savings = 0
    /\ Result(NegativeRetrievalArchiveInput).classification = "not-assessed"
    /\ Result(NegativeRetrievalArchiveInput).reason = "invalid-quantity"
    /\ Result(NegativeRetrievalArchiveInput).savings = 0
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
    /\ consumer_result = ConsumerResult(history[2])
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 10
    /\ history[1] = Result(IaInput)
    /\ history[1].classification = "not-assessed-unpriced"
    /\ history[1].savings = 0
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
    /\ history[9] = Result(ArchiveInput)
    /\ history[9].classification = "not-assessed-unpriced"
    /\ history[9].savings = 0
    /\ history[10] = Result(NegativeObservationArchiveInput)
    /\ history[10].checkId = "archive-breakeven"
    /\ history[10].classification = "not-assessed"
    /\ history[10].reason = "invalid-quantity"
    /\ history[10].savings = 0
    /\ history[10].itemCount = 2
    /\ history[10].findingItems[1].subjectId = NegativeObservationArchiveInput.obj.subject
    /\ history[10].findingItems[1].checkId = "cold-ia"
    /\ history[10].findingItems[1].classification = "not-eligible"
    /\ history[10].findingItems[2].subjectId = NegativeObservationArchiveInput.obj.subject
    /\ history[10].findingItems[2].checkId = "archive-breakeven"
    /\ history[10].findingItems[2].classification = "not-assessed"
    /\ history[10].findingItems[2].pricingEvidence = "not-required"
    /\ public_result = history[10]
    /\ consumer_result = ConsumerResult(history[10])
    /\ consumer_result.evaluationError = FALSE
    /\ consumer_result.findingItems = history[10].findingItems
    /\ consumer_result.itemCount = 2
    /\ consumer_result.savings = 0
    /\ consumer_result.publishedSavings = 0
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
    /\ consumer_result = ConsumerResult(history[12])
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
    /\ history[2].outputItems = <<>>
    /\ history[2].findingItems = <<>>
    /\ history[2].savings = 0
    /\ consumer_result = ConsumerResult(history[2])
    /\ consumer_result.evaluationError
    /\ consumer_result.itemCount = 0
    /\ consumer_result.findingItems = <<>>
    /\ consumer_result.publishedSavings = 0
    /\ public_result = history[2]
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
    /\ consumer_result = ConsumerResult(history[2])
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
    /\ consumer_result = ConsumerResult(history[6])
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
    /\ history[3].outputItems = history[1].outputItems
    /\ history[3].findingItems = history[1].findingItems
    /\ consumer_result = ConsumerResult(history[3])
    /\ consumer_result.itemCount = 2
    /\ consumer_result.findingItems = history[3].findingItems
    /\ consumer_result.publishedSavings = 0
    /\ findings = UpsertFindings(priorFindings, FindingRecords(history[3].findingItems, 8))
    /\ UniqueFindingKeys(findings)
    /\ Len(findings) = 4
    /\ findings[1].period = 7
    /\ findings[2].period = 7
    /\ findings[3].period = 8
    /\ findings[4].period = 8
    /\ public_result = history[3]
    /\ consumer_result = ConsumerResult(history[3])
    /\ publication = <<>>

NotReachedRecovery == ~RecoveryWitness
====
