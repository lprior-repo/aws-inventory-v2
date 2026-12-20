--------------------------- MODULE AssessmentWml03 ---------------------------
EXTENDS Naturals, Integers, Sequences, TLC

CONSTANT Scenario

Policy == [notebook_threshold |-> 10, artifact_threshold |-> 24,
           retention_days |-> 30, artifact_retention_days |-> 90]

FullRates == [known |-> TRUE, rate |-> 1]
NoRates == [known |-> FALSE, rate |-> 0]

NotebookResource == [account |-> "123456789012", region |-> "us-east-1",
                   kind |-> "AWS::SageMaker::NotebookInstance", id |-> "ml-notebook-0abc1234"]
ArtifactResource == [account |-> "123456789012", region |-> "us-east-1",
                    kind |-> "AWS::SageMaker::TrainingJobArtifact", id |-> "ml-artifact-0abc1234"]
NotebookBinding == [resource |-> NotebookResource, source |-> "cur://ml",
                  period |-> 17, evidence_ref |-> "ref-notebook-23",
                  stable_id |-> "stable-notebook-v1"]
ArtifactBinding == [resource |-> ArtifactResource, source |-> "cur://ml",
                   period |-> 18, evidence_ref |-> "ref-artifact-24",
                   stable_id |-> "stable-artifact-v1"]
NoBinding == [resource |-> [account |-> "none", region |-> "none",
                            kind |-> "none", id |-> "none"],
              source |-> "none", period |-> 0, evidence_ref |-> "none",
              stable_id |-> "none"]
ExpectedBinding(check) ==
    IF check = "unattached-notebook-storage" THEN NotebookBinding ELSE ArtifactBinding
BoundInput(ev, rates, check, binding) ==
    [ev |-> ev, rates |-> rates, check |-> check, policy |-> Policy,
     binding |-> binding]
Input(ev, rates, check) == BoundInput(ev, rates, check, ExpectedBinding(check))

FullResourceMatches(left, right) ==
    /\ left.account = right.account
    /\ left.region = right.region
    /\ left.kind = right.kind
    /\ left.id = right.id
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

NotebookEv(unattached, gib, age) ==
    [kind |-> "notebook", unattached |-> unattached, nodes_observed |-> TRUE,
     nodes |-> 0, qty |-> gib, age |-> age]
ArtifactEv(nodes_observed, artifact_age, artifact_active, byte_month, age) ==
    [kind |-> "artifact", unattached |-> FALSE, nodes_observed |-> nodes_observed,
     nodes |-> artifact_age, active |-> artifact_active, qty |-> byte_month, age |-> age]

NotebookPriced == Input(NotebookEv(TRUE, 10, 45), FullRates, "unattached-notebook-storage")
ArtifactPriced == Input(ArtifactEv(TRUE, 90, FALSE, 24, 45), FullRates, "expired-training-artifact")
NotebookBoundary == Input(NotebookEv(TRUE, 10, 45), FullRates, "unattached-notebook-storage")
NotebookBelow == Input(NotebookEv(TRUE, 9, 45), FullRates, "unattached-notebook-storage")
NotebookAbove == Input(NotebookEv(TRUE, 11, 45), FullRates, "unattached-notebook-storage")
NotebookNoRate == Input(NotebookEv(TRUE, 10, 0), NoRates, "unattached-notebook-storage")
NotebookInvalidQty == Input(NotebookEv(TRUE, -1, 0), FullRates, "unattached-notebook-storage")
NotebookUnattachedFlagOff == Input(NotebookEv(FALSE, 10, 45), FullRates, "unattached-notebook-storage")
NotebookYoung == Input(NotebookEv(TRUE, 10, 29), FullRates, "unattached-notebook-storage")
ArtifactActive == Input(ArtifactEv(TRUE, 120, TRUE, 24, 45), FullRates, "expired-training-artifact")
ArtifactNoObs == Input(ArtifactEv(FALSE, 90, FALSE, 24, 0), FullRates, "expired-training-artifact")
ArtifactInvalidObs == Input(ArtifactEv(TRUE, -1, FALSE, 24, 0), FullRates, "expired-training-artifact")
ArtifactUnderHorizon == Input(ArtifactEv(TRUE, 89, FALSE, 24, 45), FullRates, "expired-training-artifact")
ArtifactOnHorizon == Input(ArtifactEv(TRUE, 90, FALSE, 24, 45), FullRates, "expired-training-artifact")
ArtifactOverHorizon == Input(ArtifactEv(TRUE, 91, FALSE, 24, 45), FullRates, "expired-training-artifact")
ArtifactYoung == Input(ArtifactEv(TRUE, 89, FALSE, 24, 29), FullRates, "expired-training-artifact")
ArtifactAgeZero == Input(ArtifactEv(TRUE, 0, FALSE, 24, 45), FullRates, "expired-training-artifact")
ArtifactUnderObserved == Input(ArtifactEv(TRUE, 89, FALSE, 24, 45), FullRates, "expired-training-artifact")
ArtifactBadHorizon == [ArtifactOnHorizon EXCEPT !.policy.artifact_retention_days = -1]
NotebookBadArtifactHorizon ==
    [NotebookPriced EXCEPT !.policy.artifact_retention_days = -1]
NotebookAsArtifact == Input(NotebookEv(TRUE, 10, 45), FullRates, "expired-training-artifact")
ArtifactAsNotebook == Input(ArtifactEv(TRUE, 0, FALSE, 24, 45), FullRates, "unattached-notebook-storage")

NotebookWithBinding(binding) ==
    BoundInput(NotebookEv(TRUE, 10, 45), FullRates, "unattached-notebook-storage", binding)
ArtifactWithBinding(binding) ==
    BoundInput(ArtifactEv(TRUE, 90, FALSE, 24, 45), FullRates, "expired-training-artifact", binding)
NotebookOtherAccount == NotebookWithBinding(
    [NotebookBinding EXCEPT !.resource.account = "210987654321"])
NotebookOtherRegion == NotebookWithBinding(
    [NotebookBinding EXCEPT !.resource.region = "us-west-2"])
NotebookOtherKind == NotebookWithBinding(
    [NotebookBinding EXCEPT !.resource.kind = "AWS::SageMaker::TrainingJobArtifact"])
NotebookOtherId == NotebookWithBinding(
    [NotebookBinding EXCEPT !.resource.id = "ml-notebook-other"])
NotebookOtherSource == NotebookWithBinding(
    [NotebookBinding EXCEPT !.source = "cur://other",
                           !.stable_id = "stable-notebook-other-source"])
NotebookOtherPeriod == NotebookWithBinding([NotebookBinding EXCEPT !.period = 18])
NotebookOtherRef == NotebookWithBinding(
    [NotebookBinding EXCEPT !.evidence_ref = "ref-notebook-24"])
NotebookOtherStable == NotebookWithBinding(
    [NotebookBinding EXCEPT !.stable_id = "stable-notebook-v2"])
ArtifactOtherAccount == ArtifactWithBinding(
    [ArtifactBinding EXCEPT !.resource.account = "210987654321"])
ArtifactOtherRegion == ArtifactWithBinding(
    [ArtifactBinding EXCEPT !.resource.region = "us-west-2"])
ArtifactOtherKind == ArtifactWithBinding(
    [ArtifactBinding EXCEPT !.resource.kind = "AWS::SageMaker::NotebookInstance"])
ArtifactOtherId == ArtifactWithBinding(
    [ArtifactBinding EXCEPT !.resource.id = "ml-artifact-other"])
ArtifactOtherSource == ArtifactWithBinding(
    [ArtifactBinding EXCEPT !.source = "cur://other",
                            !.stable_id = "stable-artifact-other-source"])
ArtifactOtherPeriod == ArtifactWithBinding([ArtifactBinding EXCEPT !.period = 19])
ArtifactOtherRef == ArtifactWithBinding(
    [ArtifactBinding EXCEPT !.evidence_ref = "ref-artifact-25"])
ArtifactOtherStable == ArtifactWithBinding(
    [ArtifactBinding EXCEPT !.stable_id = "stable-artifact-v2"])

BindingAdverseInputs ==
    {NotebookOtherAccount, NotebookOtherRegion, NotebookOtherKind, NotebookOtherId,
     NotebookOtherSource, NotebookOtherPeriod, NotebookOtherRef, NotebookOtherStable,
     ArtifactOtherAccount, ArtifactOtherRegion, ArtifactOtherKind, ArtifactOtherId,
     ArtifactOtherSource, ArtifactOtherPeriod, ArtifactOtherRef, ArtifactOtherStable}
BindingCalls ==
    <<NotebookOtherAccount, NotebookOtherRegion, NotebookOtherKind, NotebookOtherId,
      NotebookOtherSource, NotebookOtherPeriod, NotebookOtherRef, NotebookOtherStable,
      ArtifactOtherAccount, ArtifactOtherRegion, ArtifactOtherKind, ArtifactOtherId,
      ArtifactOtherSource, ArtifactOtherPeriod, ArtifactOtherRef, ArtifactOtherStable>>

AllInputs == {NotebookPriced, ArtifactPriced, NotebookBoundary, NotebookBelow, NotebookAbove,
              NotebookNoRate, NotebookInvalidQty, NotebookUnattachedFlagOff, NotebookYoung,
              ArtifactActive, ArtifactNoObs, ArtifactInvalidObs, ArtifactYoung,
              NotebookAsArtifact, ArtifactAsNotebook,
              ArtifactUnderHorizon, ArtifactOnHorizon, ArtifactOverHorizon,
              ArtifactAgeZero, ArtifactUnderObserved, ArtifactBadHorizon,
              NotebookBadArtifactHorizon} \cup BindingAdverseInputs

Threshold(input) ==
    IF input.check = "unattached-notebook-storage"
    THEN input.policy.notebook_threshold
    ELSE input.policy.artifact_threshold

MonthlyCost(input) == input.ev.qty * input.rates.rate

Signal(input) ==
    IF input.check = "unattached-notebook-storage"
    THEN IF input.ev.kind # "notebook" \/ ~input.ev.unattached
         THEN "not-eligible" ELSE "eligible"
    ELSE IF input.ev.kind # "artifact"
         THEN "not-eligible"
         ELSE IF ~input.ev.nodes_observed \/ input.ev.nodes < 0
         THEN "not-assessed"
         ELSE IF input.policy.artifact_retention_days < 0
         THEN "not-assessed"
         ELSE IF input.ev.active
         THEN "not-eligible"
         ELSE IF input.ev.nodes < input.policy.artifact_retention_days
         THEN "not-eligible"
         ELSE "eligible"

EvidenceValid(input) ==
    /\ input.ev.age >= 0
    /\ input.ev.qty >= 0
    /\ input.rates.rate >= 0
    /\ input.policy.retention_days >= 0
    /\ (input.check = "expired-training-artifact" =>
        input.policy.artifact_retention_days >= 0)
    /\ Threshold(input) >= 0
    /\ BindingShapeValid(input.binding)

Classify(input) ==
    IF Signal(input) = "not-assessed" THEN "not-assessed"
    ELSE IF Signal(input) = "not-eligible" THEN "not-eligible"
    ELSE IF ~EvidenceValid(input) THEN "not-assessed"
    ELSE IF ~FullBindingMatches(input.binding, ExpectedBinding(input.check)) THEN "not-assessed"
    ELSE IF ~input.rates.known THEN "not-assessed"
    ELSE IF input.ev.age < input.policy.retention_days THEN "not-eligible"
    ELSE IF MonthlyCost(input) <= 0 THEN "below-threshold"
    ELSE IF MonthlyCost(input) < Threshold(input) THEN "below-threshold"
    ELSE "priced"

Reason(input) ==
    IF Classify(input) = "not-assessed"
    THEN IF Signal(input) = "not-assessed"
         THEN IF ~input.ev.nodes_observed
              THEN "missing-observation"
         ELSE IF input.policy.artifact_retention_days < 0
              THEN "invalid-policy"
              ELSE "invalid-observation"
         ELSE IF ~EvidenceValid(input)
         THEN "invalid-evidence"
         ELSE IF ~FullBindingMatches(input.binding, ExpectedBinding(input.check))
         THEN "invalid-binding"
         ELSE "missing-rate"
    ELSE IF Classify(input) = "below-threshold" THEN "below-threshold"
    ELSE IF Classify(input) = "not-eligible" THEN "not-eligible"
    ELSE "priced"

PricedSavings(input) == IF Classify(input) = "priced" THEN MonthlyCost(input) ELSE 0

Result(input) == [check |-> input.check, evidence |-> input.ev,
                  binding |-> input.binding, classification |-> Classify(input),
                  reason |-> Reason(input), savings |-> PricedSavings(input)]

Publication(input) == [check |-> input.check, evidence |-> input.ev,
                       binding |-> input.binding, savings |-> PricedSavings(input)]

NoResult == [check |-> "none", evidence |-> [kind |-> "none"],
             binding |-> NoBinding, classification |-> "none",
             reason |-> "none", savings |-> 0]

Calls ==
    CASE Scenario = "happy" -> <<NotebookPriced, ArtifactPriced>>
      [] Scenario = "failure" ->
           <<NotebookPriced, NotebookNoRate, ArtifactNoObs, NotebookInvalidQty,
             ArtifactInvalidObs, NotebookUnattachedFlagOff, ArtifactActive>>
       [] Scenario = "binding" -> BindingCalls
       [] Scenario = "expiry" -> <<ArtifactUnderHorizon, ArtifactOnHorizon,
                                    ArtifactOverHorizon, ArtifactAgeZero,
                                    ArtifactNoObs, ArtifactActive, ArtifactBadHorizon>>
       [] OTHER -> <<NotebookBoundary, NotebookAbove, NotebookBelow>>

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
       IN /\ history' = Append(history, Result(input))
          /\ public_result' = Result(input)
          /\ consumer_result' = Result(input)
          /\ publication' = IF Classify(input) = "priced"
                            THEN <<Publication(input)>> ELSE <<>>
          /\ phase' = IF call = CallLimit THEN "done" ELSE "ready"
          /\ call' = IF call = CallLimit THEN call ELSE call + 1

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Len(history) <= CallLimit
    /\ public_result \in {Result(i) : i \in AllInputs} \cup {NoResult}
    /\ consumer_result = public_result
    /\ publication \in {<<>>} \cup {<<Publication(i)>> : i \in AllInputs}

EligibilityIsolatesCheck ==
    /\ \A input \in AllInputs :
        (Classify(input) # "not-eligible" =>
            (input.check = "unattached-notebook-storage" => input.ev.kind = "notebook")
            /\ (input.check = "expired-training-artifact" => input.ev.kind = "artifact"))
    /\ Classify(NotebookUnattachedFlagOff) = "not-eligible"
    /\ Classify(ArtifactActive) = "not-eligible"
    /\ Classify(NotebookYoung) = "not-eligible"
    /\ Classify(ArtifactYoung) = "not-eligible"
    /\ Classify(NotebookAsArtifact) = "not-eligible"
    /\ Classify(ArtifactAsNotebook) = "not-eligible"
    /\ Classify(ArtifactNoObs) = "not-assessed"
    /\ Classify(ArtifactActive) = "not-eligible"
    /\ Classify(ArtifactUnderObserved) = "not-eligible"
    /\ Classify(ArtifactUnderHorizon) = "not-eligible"
    /\ Classify(ArtifactOnHorizon) = "priced"
    /\ Classify(ArtifactOverHorizon) = "priced"
    /\ Classify(ArtifactAgeZero) = "not-eligible"
    /\ Classify(ArtifactBadHorizon) = "not-assessed"
    /\ Reason(ArtifactBadHorizon) = "invalid-policy"
    /\ Classify(NotebookBadArtifactHorizon) = "priced"
    /\ Reason(NotebookBadArtifactHorizon) = "priced"
    /\ PricedSavings(NotebookBadArtifactHorizon) = 10
    /\ Classify(NotebookPriced) = "priced"
    /\ Classify(ArtifactPriced) = "priced"

ThresholdEitherSide ==
    /\ MonthlyCost(NotebookPriced) = 10
    /\ MonthlyCost(ArtifactPriced) = 24
    /\ Classify(NotebookBoundary) = "priced"
    /\ Classify(NotebookBelow) = "below-threshold"
    /\ Classify(NotebookAbove) = "priced"
    /\ PricedSavings(NotebookBoundary) = 10
    /\ PricedSavings(NotebookBelow) = 0
    /\ PricedSavings(NotebookAbove) = 11

NotAssessedHasNoSavings ==
    /\ Classify(NotebookNoRate) = "not-assessed"
    /\ Reason(NotebookNoRate) = "missing-rate"
    /\ PricedSavings(NotebookNoRate) = 0
    /\ Classify(ArtifactNoObs) = "not-assessed"
    /\ Reason(ArtifactNoObs) = "missing-observation"
    /\ PricedSavings(ArtifactNoObs) = 0
    /\ Classify(NotebookInvalidQty) = "not-assessed"
    /\ PricedSavings(NotebookInvalidQty) = 0
    /\ Classify(ArtifactInvalidObs) = "not-assessed"
    /\ Reason(ArtifactInvalidObs) = "invalid-observation"
    /\ PricedSavings(ArtifactInvalidObs) = 0

BindingIdentityIsolated ==
    /\ FullBindingMatches(NotebookPriced.binding, NotebookBinding)
    /\ FullBindingMatches(ArtifactPriced.binding, ArtifactBinding)
    /\ \A input \in BindingAdverseInputs :
        /\ EvidenceValid(input)
        /\ ~FullBindingMatches(input.binding, ExpectedBinding(input.check))
        /\ Classify(input) = "not-assessed"
        /\ Reason(input) = "invalid-binding"
        /\ PricedSavings(input) = 0
        /\ Result(input).binding = input.binding
        /\ Publication(input).binding = input.binding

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
    /\ (public_result.classification = "priced" =>
        /\ public_result.savings > 0
        /\ publication = <<[check |-> public_result.check,
                            evidence |-> public_result.evidence,
                            binding |-> public_result.binding,
                            savings |-> public_result.savings]>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(NotebookPriced)
    /\ history[2] = Result(ArtifactPriced)
    /\ history[1].check = "unattached-notebook-storage"
    /\ history[1].evidence = NotebookPriced.ev
    /\ history[1].binding = NotebookBinding
    /\ history[1].classification = "priced"
    /\ history[1].savings = 10
    /\ history[2].check = "expired-training-artifact"
    /\ history[2].evidence = ArtifactPriced.ev
    /\ history[2].binding = ArtifactBinding
    /\ history[2].classification = "priced"
    /\ history[2].savings = 24
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<Publication(ArtifactPriced)>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 7
    /\ \A i \in 1..Len(history) : history[i].binding = Calls[i].binding
    /\ history[1].classification = "priced"
    /\ history[1].savings = 10
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "missing-rate"
    /\ history[2].savings = 0
    /\ history[3].classification = "not-assessed"
    /\ history[3].reason = "missing-observation"
    /\ history[3].savings = 0
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5].classification = "not-assessed"
    /\ history[5].reason = "invalid-observation"
    /\ history[5].savings = 0
    /\ history[6].classification = "not-eligible"
    /\ history[7].classification = "not-eligible"
    /\ public_result = history[7]
    /\ consumer_result = history[7]
    /\ publication = <<>>

ExpirationWitness ==
    /\ Scenario = "expiry"
    /\ phase = "done"
    /\ Len(history) = 7
    /\ history[1].classification = "not-eligible"
    /\ history[1].evidence.nodes = 89
    /\ history[1].savings = 0
    /\ history[2].classification = "priced"
    /\ history[2].evidence.nodes = 90
    /\ history[2].savings = 24
    /\ history[3].classification = "priced"
    /\ history[3].evidence.nodes = 91
    /\ history[3].savings = 24
    /\ history[4].classification = "not-eligible"
    /\ history[4].evidence.nodes = 0
    /\ history[4].savings = 0
    /\ history[5].classification = "not-assessed"
    /\ history[5].reason = "missing-observation"
    /\ history[5].savings = 0
    /\ history[6].classification = "not-eligible"
    /\ history[6].evidence.active = TRUE
    /\ history[6].savings = 0
    /\ history[7].classification = "not-assessed"
    /\ history[7].reason = "invalid-policy"
    /\ history[7].savings = 0
    /\ public_result = history[7]
    /\ consumer_result = history[7]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ \A i \in 1..Len(history) : history[i].binding = Calls[i].binding
    /\ history[1].classification = "priced"
    /\ history[1].savings = 10
    /\ history[2].classification = "priced"
    /\ history[2].savings = 11
    /\ history[3].classification = "below-threshold"
    /\ history[3].savings = 0
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

BindingWitness ==
    /\ Scenario = "binding"
    /\ phase = "done"
    /\ Len(history) = Len(BindingCalls)
    /\ \A i \in 1..Len(BindingCalls) :
        /\ history[i] = Result(BindingCalls[i])
        /\ history[i].classification = "not-assessed"
        /\ history[i].reason = "invalid-binding"
        /\ history[i].savings = 0
        /\ history[i].binding = BindingCalls[i].binding
        /\ EvidenceValid(BindingCalls[i])
        /\ ~FullBindingMatches(history[i].binding,
                              ExpectedBinding(BindingCalls[i].check))
    /\ public_result = history[Len(history)]
    /\ consumer_result = history[Len(history)]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedBinding == ~BindingWitness
NotReachedExpiration == ~ExpirationWitness
====
