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
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
MissingRate == -1
RateDomain == {MissingRate, 1, 2}

ColdIaThreshold == 10
ArchiveThreshold == 1
ColdIaLookback == 30
ArchiveLookback == 90

CheckClass(check) ==
    IF check = "cold-ia"
    THEN {"standard-ia", "onezone-ia"}
    ELSE {"glacier", "deep-archive"}

CheckThreshold(check) ==
    IF check = "cold-ia" THEN ColdIaThreshold ELSE ArchiveThreshold

Object(subject, class, gib, days, retrieval) ==
    [subject |-> subject, kind |-> "object", scope |-> TRUE,
     class |-> class, gib |-> gib, days |-> days, retrieval |-> retrieval]

Rates(ia, archive) == [ia |-> ia, archive |-> archive]
FullRates == Rates(1, 1)
NoIaRates == Rates(MissingRate, 1)
NoArchiveRates == Rates(1, MissingRate)

Input(check, obj, rates) ==
    [check |-> check, obj |-> obj, rates |-> rates,
     threshold |-> CheckThreshold(check)]

IaInput == Input("cold-ia", Object(1, "standard-ia", 100, 60, 0), FullRates)
BoundaryIaInput == Input("cold-ia", Object(1, "standard-ia", 10, 60, 0), FullRates)
BelowIaInput == Input("cold-ia", Object(1, "standard-ia", 9, 60, 0), FullRates)
NoRateIaInput == Input("cold-ia", Object(1, "standard-ia", 100, 60, 0), NoIaRates)
WrongClassIaInput == Input("cold-ia", Object(1, "standard", 100, 60, 0), FullRates)
ArchiveInput == Input("archive-breakeven", Object(2, "deep-archive", 500, 120, 120), FullRates)
NoRateArchiveInput == Input("archive-breakeven", Object(2, "deep-archive", 500, 120, 120), NoArchiveRates)
MissingRetrievalInput == Input("archive-breakeven", Object(5, "deep-archive", 500, 120, -1), FullRates)
WrongClassArchiveInput == Input("archive-breakeven", Object(2, "standard-ia", 500, 120, 120), FullRates)
MissingObservationIaInput == Input("cold-ia", Object(3, "standard-ia", 100, -1, 0), FullRates)
IncompleteScopeArchiveInput ==
    [Input("archive-breakeven", Object(4, "deep-archive", 500, 120, 120), FullRates)
        EXCEPT !.obj.scope = FALSE]
NonObjectInput ==
    [IaInput EXCEPT !.obj.kind = "bucket"]
AllInputs == {IaInput, BoundaryIaInput, BelowIaInput, NoRateIaInput, WrongClassIaInput,
              ArchiveInput, NoRateArchiveInput, WrongClassArchiveInput,
              MissingObservationIaInput, IncompleteScopeArchiveInput, NonObjectInput,
              MissingRetrievalInput}

EligibleClass(input) == input.obj.class \in CheckClass(input.check)
ObjectKindEligible(input) == input.obj.kind = "object"
ObservationPresent(input) == input.obj.days >= 0
RetrievalPresent(input) == input.check = "cold-ia" \/ input.obj.retrieval >= 0
RatesPresent(input) ==
    IF input.check = "cold-ia"
    THEN input.rates.ia # MissingRate
    ELSE input.rates.archive # MissingRate

Component(input) ==
    IF input.check = "cold-ia"
    THEN input.obj.gib * input.rates.ia
    ELSE input.obj.gib * input.rates.archive - input.obj.retrieval

Cold(input) == input.obj.days >= (IF input.check = "cold-ia" THEN ColdIaLookback ELSE ArchiveLookback)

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
         ELSE IF ~RetrievalPresent(input)
              THEN "not-assessed"
              ELSE IF ~RatesPresent(input)
                   THEN "not-assessed"
                   ELSE IF Component(input) >= input.threshold
                        THEN "priced"
                        ELSE "below-threshold"

PricedSavings(input) == IF Classify(input) = "priced" THEN Component(input) ELSE 0

Result(input) ==
    [classification |-> Classify(input),
     savings |-> PricedSavings(input),
     input |-> input]

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     input |-> Input("cold-ia", Object(0, "standard", 0, 0, 0), Rates(MissingRate, MissingRate))]

Disposition(classification) ==
    CASE classification = "priced" -> "priced"
      [] classification = "below-threshold" -> "below-threshold"
      [] OTHER -> "unspecified"

EvidenceFor(classification) ==
    [disposition |-> Disposition(classification),
     coverage |-> IF classification \in {"priced", "below-threshold"}
                  THEN "fresh" ELSE "unspecified",
     reason |-> IF classification \in {"priced", "below-threshold"}
                THEN "none" ELSE "unspecified",
     basis |-> CASE classification = "priced" -> "gross"
               [] classification = "below-threshold" -> "absent"
               [] OTHER -> "unspecified"]

NextActionFor(classification) ==
    IF classification = "below-threshold" THEN "review-eligibility" ELSE "unspecified"

PublicationFor(result) ==
    IF Disposition(result.classification) = "priced"
        /\ EvidenceFor(result.classification).basis = "gross"
        /\ result.savings > 0
    THEN <<result.savings>>
    ELSE <<>>

Calls ==
    CASE Scenario = "happy" -> <<IaInput, ArchiveInput>>
      [] Scenario = "failure" -> <<IaInput, NoRateIaInput, MissingObservationIaInput,
                                    IncompleteScopeArchiveInput, NonObjectInput,
                                    MissingRetrievalInput>>
      [] Scenario = "edge" -> <<BoundaryIaInput>>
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
          /\ publication' = PublicationFor(result)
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
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..10000} \cup {<<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.obj.class \in StorageClasses
         /\ input.obj.kind \in {"object", "bucket"}
         /\ input.obj.scope \in BOOLEAN
         /\ input.obj.gib \in 0..1000
         /\ input.obj.days \in -1..1000
         /\ input.obj.retrieval \in -1..10000
         /\ input.rates.ia \in RateDomain
         /\ input.rates.archive \in RateDomain
         /\ input.threshold = CheckThreshold(input.check)

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
        ObjectKindEligible(input) /\ input.obj.scope /\ ~EligibleClass(input)
            => Classify(input) = "not-eligible"
    /\ \A input \in AllInputs :
        ~ObjectKindEligible(input) => Classify(input) = "not-eligible"
    /\ \A input \in AllInputs :
        ObjectKindEligible(input) /\ input.obj.scope /\ EligibleClass(input)
            /\ ObservationPresent(input) /\ ~Cold(input)
            => Classify(input) = "not-eligible"
    /\ Classify(WrongClassIaInput) = "not-eligible"
    /\ Classify(WrongClassArchiveInput) = "not-eligible"
    /\ Classify(NonObjectInput) = "not-eligible"
    /\ Classify(IaInput) = "priced"
    /\ Classify(ArchiveInput) = "priced"
    /\ Classify(ArchiveInput) = "priced" => ~EligibleClass([ArchiveInput EXCEPT !.check = "cold-ia"])

ThresholdEitherSide ==
    \A input \in AllInputs :
        (EligibleClass(input) /\ ObjectKindEligible(input) /\ input.obj.scope
            /\ ObservationPresent(input) /\ Cold(input) /\ RetrievalPresent(input)
            /\ RatesPresent(input) =>
            (Classify(input) = "priced" <=> Component(input) >= input.threshold)
            /\ (Classify(input) = "below-threshold" <=> Component(input) < input.threshold))
    /\ Component(IaInput) = 100
    /\ Component(BoundaryIaInput) = ColdIaThreshold
    /\ Component(BelowIaInput) < ColdIaThreshold
    /\ Classify(BelowIaInput) = "below-threshold"
    /\ Classify(BoundaryIaInput) = "priced"
    /\ Component(ArchiveInput) = 380
    /\ Classify(ArchiveInput) = "priced"

NotAssessedHasNoSavings ==
    \A input \in AllInputs :
        Classify(input) = "not-assessed" => PricedSavings(input) = 0
    /\ Classify(NoRateIaInput) = "not-assessed"
    /\ Classify(NoRateArchiveInput) = "not-assessed"
    /\ Classify(MissingObservationIaInput) = "not-assessed"
    /\ Classify(IncompleteScopeArchiveInput) = "not-assessed"
    /\ Classify(NonObjectInput) = "not-eligible"
    /\ Classify(MissingRetrievalInput) = "not-assessed"
    /\ PricedSavings(IncompleteScopeArchiveInput) = 0
    /\ PricedSavings(NoRateIaInput) = 0
    /\ PricedSavings(MissingObservationIaInput) = 0
    /\ PricedSavings(NonObjectInput) = 0
    /\ PricedSavings(MissingRetrievalInput) = 0

PricedSavingsEqualsComponent ==
    \A input \in AllInputs :
        Classify(input) = "priced" => PricedSavings(input) = Component(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification = "not-assessed" => publication = <<>>)
    /\ (public_result.classification = "not-eligible" => publication = <<>>)
    /\ (public_result.classification = "below-threshold" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

DispositionAwareEvidence ==
    /\ \A input \in AllInputs :
        LET result == Result(input)
            evidence == EvidenceFor(result.classification)
        IN /\ evidence.disposition = Disposition(result.classification)
           /\ (result.classification = "below-threshold" =>
                /\ evidence = [disposition |-> "below-threshold", coverage |-> "fresh",
                               reason |-> "none", basis |-> "absent"]
                /\ NextActionFor(result.classification) = "review-eligibility"
                /\ PublicationFor(result) = <<>>)
           /\ (result.classification = "priced" =>
                /\ evidence.disposition = "priced"
                /\ evidence.basis = "gross"
                /\ PublicationFor(result) = <<result.savings>>)
    /\ PublicationFor(Result(IaInput)) = <<100>>
    /\ PublicationFor(Result(BelowIaInput)) = <<>>
    /\ PublicationFor(Result(BoundaryIaInput)) = <<10>>
    /\ publication = PublicationFor(public_result)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(IaInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ history[2] = Result(ArchiveInput)
    /\ history[2].classification = "priced"
    /\ history[2].savings = 380
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<380>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 6
    /\ history[1] = Result(IaInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ history[2] = Result(NoRateIaInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(MissingObservationIaInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(IncompleteScopeArchiveInput)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = Result(NonObjectInput)
    /\ history[5].classification = "not-eligible"
    /\ history[5].savings = 0
    /\ history[6] = Result(MissingRetrievalInput)
    /\ history[6].classification = "not-assessed"
    /\ history[6].savings = 0
    /\ public_result = history[6]
    /\ consumer_result = history[6]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(BoundaryIaInput)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 10
    /\ Component(BoundaryIaInput) = ColdIaThreshold
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ publication = <<10>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
