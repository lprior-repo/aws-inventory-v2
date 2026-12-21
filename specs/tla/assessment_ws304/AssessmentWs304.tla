---- MODULE AssessmentWs304 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiws304"
CurInputID == "aws-inventory-v2-aiws304"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"cold-ia", "archive-breakeven"}
StorageClasses == {"standard", "standard-ia", "onezone-ia", "glacier", "deep-archive"}
Classifications == {"not-assessed", "not-eligible"}
Missing == -1
NoQuoteReason == "no-authoritative-catalog-quote"

ColdIaLookback == 30
ArchiveLookback == 90
CheckClass(check) ==
    IF check = "cold-ia"
    THEN {"standard-ia", "onezone-ia"}
    ELSE {"glacier", "deep-archive"}
CheckLookback(check) ==
    IF check = "cold-ia" THEN ColdIaLookback ELSE ArchiveLookback

Object(subject, class, gib, days, retrieval, scope, kind) ==
    [subject |-> subject, kind |-> kind, scope |-> scope,
     class |-> class, gib |-> gib, days |-> days, retrieval |-> retrieval]
Input(check, obj) == [check |-> check, obj |-> obj]

IaInput == Input("cold-ia", Object(1, "standard-ia", 100, 60, Missing, TRUE, "object"))
BoundaryIaInput == Input("cold-ia", Object(2, "onezone-ia", 10, 30, Missing, TRUE, "object"))
BelowIaInput == Input("cold-ia", Object(3, "standard-ia", 9, 60, Missing, TRUE, "object"))
ArchiveInput == Input("archive-breakeven", Object(4, "deep-archive", 500, 120, 120, TRUE, "object"))
NoRetrievalArchiveInput == Input("archive-breakeven", Object(5, "deep-archive", 500, 120, Missing, TRUE, "object"))
MissingObservationIaInput == Input("cold-ia", Object(6, "standard-ia", 100, Missing, Missing, TRUE, "object"))
MissingQuantityIaInput == Input("cold-ia", Object(11, "standard-ia", Missing, 60, Missing, TRUE, "object"))
IncompleteScopeArchiveInput == Input("archive-breakeven", Object(7, "deep-archive", 500, 120, 120, FALSE, "object"))
WrongClassIaInput == Input("cold-ia", Object(8, "standard", 100, 60, Missing, TRUE, "object"))
WrongClassArchiveInput == Input("archive-breakeven", Object(9, "standard-ia", 500, 120, 120, TRUE, "object"))
NonObjectInput == Input("cold-ia", Object(10, "standard-ia", 100, 60, Missing, TRUE, "bucket"))
AllInputs == {IaInput, BoundaryIaInput, BelowIaInput, ArchiveInput,
              NoRetrievalArchiveInput, MissingObservationIaInput,
              MissingQuantityIaInput, IncompleteScopeArchiveInput, WrongClassIaInput,
              WrongClassArchiveInput, NonObjectInput}

ObjectKindEligible(input) == input.obj.kind = "object"
EligibleClass(input) == input.obj.class \in CheckClass(input.check)
ObservationPresent(input) == input.obj.days # Missing /\ input.obj.days >= 0
Cold(input) == input.obj.days # Missing /\ input.obj.days >= CheckLookback(input.check)
QuantityValid(input) == input.obj.gib # Missing /\ input.obj.gib >= 0
RetrievalPresent(input) == input.check = "cold-ia" \/ input.obj.retrieval >= 0

Classify(input) ==
    IF ~ObjectKindEligible(input)
    THEN "not-eligible"
    ELSE IF ~input.obj.scope
         THEN "not-assessed"
         ELSE IF ~EligibleClass(input)
              THEN "not-eligible"
              ELSE IF ~ObservationPresent(input)
                   THEN "not-assessed"
                   ELSE IF ~Cold(input)
                        THEN "not-eligible"
                        ELSE IF ~QuantityValid(input) \/ ~RetrievalPresent(input)
                             THEN "not-assessed"
                             ELSE "not-assessed"

EvidenceReason(input) ==
    IF ~ObjectKindEligible(input)
    THEN "not-applicable"
    ELSE IF ~input.obj.scope
         THEN "missing-dependency-scope"
         ELSE IF ~EligibleClass(input)
              THEN "not-applicable"
              ELSE IF ~ObservationPresent(input)
                   THEN "missing-observation"
                   ELSE IF ~Cold(input)
                        THEN "not-applicable"
                        ELSE IF input.obj.gib = Missing
                             THEN "missing-quantity"
                             ELSE IF ~QuantityValid(input)
                                  THEN "missing-or-invalid-quantity"
                                  ELSE IF ~RetrievalPresent(input)
                                       THEN "missing-retrieval-cost"
                                       ELSE NoQuoteReason

Result(input) ==
    [classification |-> Classify(input), savings |-> 0,
     reason |-> EvidenceReason(input), input |-> input]
NoResult == Result(WrongClassIaInput)
Calls ==
    CASE Scenario = "happy" -> <<IaInput, ArchiveInput>>
      [] Scenario = "failure" -> <<IaInput, MissingObservationIaInput,
                                    MissingQuantityIaInput, IncompleteScopeArchiveInput,
                                    NoRetrievalArchiveInput,
                                    WrongClassIaInput, NonObjectInput>>
      [] Scenario = "edge" -> <<BelowIaInput, BoundaryIaInput>>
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
    /\ Len(history) <= CallLimit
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

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
        (~ObjectKindEligible(input) \/ ~EligibleClass(input))
            => Classify(input) = "not-eligible"
    /\ Classify(WrongClassIaInput) = "not-eligible"
    /\ Classify(WrongClassArchiveInput) = "not-eligible"
    /\ Classify(NonObjectInput) = "not-eligible"
    /\ Classify(IaInput) = "not-assessed"
    /\ Classify(ArchiveInput) = "not-assessed"

NoQuoteMeansNoSavings ==
    /\ \A input \in AllInputs :
        Classify(input) = "not-assessed" => Result(input).savings = 0
    /\ Result(IaInput).reason = NoQuoteReason
    /\ Result(ArchiveInput).reason = NoQuoteReason
    /\ Result(MissingObservationIaInput).reason = "missing-observation"
    /\ Result(IncompleteScopeArchiveInput).reason = "missing-dependency-scope"
    /\ Result(NoRetrievalArchiveInput).reason = "missing-retrieval-cost"
    /\ Result(MissingQuantityIaInput).reason = "missing-quantity"
    /\ Result(BelowIaInput).reason = NoQuoteReason
    /\ Result(BoundaryIaInput).reason = NoQuoteReason
    /\ Classify(IaInput) = "not-assessed"
    /\ Classify(BoundaryIaInput) = "not-assessed"
    /\ Classify(BelowIaInput) = "not-assessed"
    /\ Classify(ArchiveInput) = "not-assessed"
    /\ Classify(NoRetrievalArchiveInput) = "not-assessed"
    /\ Result(IaInput).savings = 0
    /\ Result(ArchiveInput).savings = 0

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
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

DispositionAwareEvidence ==
    /\ \A input \in AllInputs :
        (Classify(input) = "not-assessed" => Result(input).savings = 0)
    /\ Result(BelowIaInput).reason = NoQuoteReason
    /\ Result(BoundaryIaInput).reason = NoQuoteReason
    /\ publication = <<>>

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(IaInput)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[2] = Result(ArchiveInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 7
    /\ history[1] = Result(IaInput)
    /\ history[1].classification = "not-assessed"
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
    /\ public_result = history[7]
    /\ consumer_result = history[7]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(BelowIaInput)
    /\ history[1].classification = "not-assessed"
    /\ history[2] = Result(BoundaryIaInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
