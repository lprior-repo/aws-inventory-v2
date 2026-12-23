---- MODULE AssessmentWs304 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "conflict", "duplicate", "lookback", "recovery"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiws304"
ColdLookback == 30
ColdLogWindow == 90
ArchiveMinimumDays == 90

Case(check, age, logDays, accesses, oldestAccess, billedMilli, currentRate,
     candidateRate, retrievalMilli, retrievalRate, minimumCharge, costsPresent,
     scopeComplete, retentionLocked) ==
    [check |-> check, age |-> age, logDays |-> logDays, accesses |-> accesses,
     oldestAccess |-> oldestAccess, billedMilli |-> billedMilli,
     currentRate |-> currentRate, candidateRate |-> candidateRate,
     retrievalMilli |-> retrievalMilli, retrievalRate |-> retrievalRate,
     minimumCharge |-> minimumCharge, costsPresent |-> costsPresent,
     scopeComplete |-> scopeComplete, retentionLocked |-> retentionLocked]

ColdPositive == Case("cold", 30, 90, 0, 0, 1000, 20000, 12000, 0, 10000, 0, TRUE, TRUE, FALSE)
ColdAdverse == Case("cold", 30, 90, 1, 1, 1000, 20000, 12000, 0, 10000, 0, TRUE, TRUE, FALSE)
ColdIncomplete == Case("cold", 30, 89, 0, 0, 1000, 20000, 12000, 0, 10000, 0, TRUE, TRUE, FALSE)
ColdTooYoung == Case("cold", 29, 90, 0, 0, 1000, 20000, 12000, 0, 10000, 0, TRUE, TRUE, FALSE)
ColdAboveAge == Case("cold", 31, 90, 0, 0, 1000, 20000, 12000, 0, 10000, 0, TRUE, TRUE, FALSE)
ColdMissingScope == Case("cold", 30, 90, 0, 0, 1000, 20000, 12000, 0, 10000, 0, TRUE, FALSE, FALSE)
ColdLocked == Case("cold", 30, 90, 0, 0, 1000, 20000, 12000, 0, 10000, 0, TRUE, TRUE, TRUE)
ColdRetrievalPositive == Case("cold", 30, 90, 0, 0, 1000, 20000, 12000, 100, 10000, 500, TRUE, TRUE, FALSE)
ColdRetrievalBreakEven == Case("cold", 30, 90, 0, 0, 1000, 20000, 12000, 100, 80000, 0, TRUE, TRUE, FALSE)
ColdMissingQuote == Case("cold", 30, 90, 0, 0, 1000, 20000, 12000, 100, 10000, 0, FALSE, TRUE, FALSE)
ArchivePositive == Case("archive", 91, 90, 0, 0, 1000, 20000, 4000, 100, 10000, 0, TRUE, TRUE, FALSE)
ArchiveAdverse == Case("archive", 91, 90, 0, 0, 1000, 20000, 4000, 100, 170000, 0, TRUE, TRUE, FALSE)
ArchiveIncomplete == Case("archive", 91, 89, 0, 0, 1000, 20000, 4000, 100, 10000, 0, TRUE, TRUE, FALSE)
ArchiveTooYoung == Case("archive", 89, 90, 0, 0, 1000, 20000, 4000, 100, 10000, 0, TRUE, TRUE, FALSE)
ArchiveAtAge == Case("archive", 90, 90, 0, 0, 1000, 20000, 4000, 100, 10000, 0, TRUE, TRUE, FALSE)
ArchiveMissingQuote == Case("archive", 91, 90, 0, 0, 1000, 20000, 4000, 100, 10000, 0, FALSE, TRUE, FALSE)

Cost(quantityMilli, rateMicros) == (quantityMilli * rateMicros + 999) \div 1000
CurrentCost(input) == Cost(input.billedMilli, input.currentRate)
AlternativeCost(input) ==
    Cost(input.billedMilli, input.candidateRate)
    + Cost(input.retrievalMilli, input.retrievalRate)
    + input.minimumCharge

Classify(input) ==
    IF ~input.scopeComplete
    THEN "not-assessed"
    ELSE IF input.check = "cold"
         THEN IF input.age < ColdLookback
              THEN "not-eligible"
              ELSE IF input.logDays < ColdLogWindow
                   THEN "not-assessed"
                   ELSE IF input.accesses > 0 \/ input.oldestAccess > 0
                        THEN "no-finding"
                        ELSE IF ~input.costsPresent
                             THEN "not-assessed"
                             ELSE IF CurrentCost(input) > AlternativeCost(input)
                                  THEN "finding" ELSE "no-finding"
         ELSE IF input.age < ArchiveMinimumDays
              THEN "not-eligible"
              ELSE IF input.logDays < ColdLogWindow \/ ~input.costsPresent
                   THEN "not-assessed"
                   ELSE IF CurrentCost(input) > AlternativeCost(input)
                        THEN "finding" ELSE "no-finding"

Outcome(input) ==
    LET classification == Classify(input)
        savings == IF classification = "finding" /\ ~input.retentionLocked
                   THEN CurrentCost(input) - AlternativeCost(input) ELSE 0
        economic == IF savings > 0 THEN "avoidable-savings" ELSE "no-economic-claim"
        remediation == classification = "finding" /\ ~input.retentionLocked
    IN [classification |-> classification, savings |-> savings,
        economic |-> economic, remediation |-> remediation]
NoneResult == [classification |-> "none", savings |-> 0,
               economic |-> "none", remediation |-> FALSE]

Inputs ==
    CASE Scenario = "happy" -> <<ColdPositive, ArchivePositive>>
      [] Scenario = "failure" -> <<ColdIncomplete, ArchiveMissingQuote>>
      [] Scenario = "edge" -> <<ColdTooYoung, ColdPositive, ArchiveTooYoung, ArchivePositive>>
      [] Scenario = "conflict" -> <<ColdAdverse>>
      [] Scenario = "duplicate" -> <<ColdPositive, ColdPositive>>
      [] Scenario = "lookback" ->
          <<ColdTooYoung, ColdPositive, ColdAboveAge, ArchiveTooYoung, ArchiveAtAge, ArchivePositive>>
      [] Scenario = "recovery" -> <<ColdPositive, ColdAdverse, ColdPositive>>
CallLimit == Len(Inputs)
AllCases == {ColdPositive, ColdAdverse, ColdIncomplete, ColdTooYoung, ColdAboveAge,
             ColdMissingScope, ColdLocked, ColdRetrievalPositive, ColdRetrievalBreakEven, ColdMissingQuote,
             ArchivePositive, ArchiveAdverse, ArchiveIncomplete, ArchiveTooYoung,
             ArchiveAtAge, ArchiveMissingQuote}
OutcomeDomain == {Outcome(input) : input \in AllCases}

VARIABLES phase, call, result, history, publication
vars == <<phase, call, result, history, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ result = NoneResult
    /\ history = <<>>
    /\ publication = 0

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ result' = Outcome(Inputs[call])
    /\ history' = Append(history, Outcome(Inputs[call]))
    /\ publication' = 0
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ result \in {NoneResult} \cup OutcomeDomain
    /\ history \in Seq(OutcomeDomain)
    /\ Len(history) <= CallLimit
    /\ publication = 0

EvidenceTypes ==
    /\ \A input \in AllCases :
         /\ input.check \in {"cold", "archive"}
         /\ input.age \in 0..200
         /\ input.logDays \in 0..90
         /\ input.accesses \in 0..10
         /\ input.oldestAccess \in 0..10
         /\ input.billedMilli \in 0..1000
         /\ input.currentRate \in 0..30000
         /\ input.candidateRate \in 0..30000
         /\ input.retrievalMilli \in 0..1000
         /\ input.retrievalRate \in 0..200000
         /\ input.minimumCharge \in 0..30000
         /\ input.costsPresent \in BOOLEAN
         /\ input.scopeComplete \in BOOLEAN
         /\ input.retentionLocked \in BOOLEAN

EligibilityIsolatesCheck ==
    /\ Classify(ColdPositive) = "finding"
    /\ Classify(ColdAdverse) = "no-finding"
    /\ Classify(ColdIncomplete) = "not-assessed"
    /\ Classify(ArchivePositive) = "finding"
    /\ Classify(ArchiveAdverse) = "no-finding"
    /\ Classify(ArchiveIncomplete) = "not-assessed"

NoQuoteMeansNoSavings ==
    /\ Outcome(ColdIncomplete).savings = 0
    /\ Outcome(ColdMissingQuote).savings = 0
    /\ Outcome(ArchiveMissingQuote).savings = 0
    /\ Outcome(ColdPositive).savings = 8000
    /\ Outcome(ArchivePositive).savings = 15000
    /\ Outcome(ArchiveAdverse).economic = "no-economic-claim"

MissingRequiredEvidenceIsUnknown ==
    /\ Classify(ColdIncomplete) = "not-assessed"
    /\ Classify(ColdMissingQuote) = "not-assessed"
    /\ Classify(ArchiveIncomplete) = "not-assessed"
    /\ Classify(ArchiveMissingQuote) = "not-assessed"
    /\ Classify(ColdMissingScope) = "not-assessed"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Outcome(Inputs[i])
    /\ (Len(history) = 0 => result = NoneResult)
    /\ (Len(history) > 0 => result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ publication = 0
    /\ (result = NoneResult => Len(history) = 0)
    /\ (result # NoneResult => Len(history) > 0)

NoUnverifiedPublication ==
    /\ publication = 0
    /\ \A output \in OutcomeDomain : output.savings > 0 => output.classification = "finding"

DispositionAwareEvidence ==
    /\ Outcome(ColdIncomplete).classification = "not-assessed"
    /\ Outcome(ColdAdverse).classification = "no-finding"
    /\ Outcome(ColdPositive).classification = "finding"
    /\ Outcome(ColdLocked).savings = 0
    /\ ~Outcome(ColdLocked).remediation

ThresholdPolicyValidityCoverage ==
    /\ CurrentCost(ColdPositive) = 20000
    /\ AlternativeCost(ColdPositive) = 12000
    /\ AlternativeCost(ColdRetrievalPositive) = 13500
    /\ Outcome(ColdRetrievalPositive).savings = 6500
    /\ AlternativeCost(ColdRetrievalBreakEven) = 20000
    /\ Classify(ColdRetrievalBreakEven) = "no-finding"
    /\ CurrentCost(ArchivePositive) = 20000
    /\ AlternativeCost(ArchivePositive) = 5000
    /\ CurrentCost(ArchiveAdverse) = 20000
    /\ AlternativeCost(ArchiveAdverse) = 21000

LookbackBoundaryCoverage ==
    /\ Classify(ColdTooYoung) = "not-eligible"
    /\ Classify(ColdPositive) = "finding"
    /\ Classify(ColdAboveAge) = "finding"
    /\ Classify(ArchiveTooYoung) = "not-eligible"
    /\ Classify(ArchiveAtAge) = "finding"
    /\ Classify(ArchivePositive) = "finding"

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done"
    /\ history = <<Outcome(ColdPositive), Outcome(ArchivePositive)>>
NotReachedHappy == ~HappyWitness
FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done"
    /\ history = <<Outcome(ColdIncomplete), Outcome(ArchiveMissingQuote)>>
NotReachedFailure == ~FailureWitness
EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done"
    /\ history = <<Outcome(ColdTooYoung), Outcome(ColdPositive), Outcome(ArchiveTooYoung), Outcome(ArchivePositive)>>
NotReachedEdge == ~EdgeWitness
ConflictWitness ==
    /\ Scenario = "conflict" /\ phase = "done"
    /\ history = <<Outcome(ColdAdverse)>>
NotReachedConflict == ~ConflictWitness
DuplicateWitness ==
    /\ Scenario = "duplicate" /\ phase = "done"
    /\ history = <<Outcome(ColdPositive), Outcome(ColdPositive)>>
NotReachedDuplicate == ~DuplicateWitness
LookbackWitness ==
    /\ Scenario = "lookback" /\ phase = "done"
    /\ history = <<Outcome(ColdTooYoung), Outcome(ColdPositive), Outcome(ColdAboveAge),
                   Outcome(ArchiveTooYoung), Outcome(ArchiveAtAge), Outcome(ArchivePositive)>>
NotReachedLookback == ~LookbackWitness
RecoveryWitness ==
    /\ Scenario = "recovery" /\ phase = "done"
    /\ history = <<Outcome(ColdPositive), Outcome(ColdAdverse), Outcome(ColdPositive)>>
NotReachedRecovery == ~RecoveryWitness
====
