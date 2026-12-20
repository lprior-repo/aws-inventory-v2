--------------------------- MODULE AssessmentWcontainers03 ---------------------------
EXTENDS Naturals, Integers, Sequences, TLC

CONSTANT Scenario

Policy == [volume_threshold |-> 10, cluster_threshold |-> 24,
           retention_days |-> 30]

FullRates == [known |-> TRUE, rate |-> 1]
NoRates == [known |-> FALSE, rate |-> 0]

VolumeResource == [account |-> "123456789012", region |-> "us-east-1",
                   kind |-> "AWS::EC2::Volume", id |-> "vol-0abc1234"]
ClusterResource == [account |-> "123456789012", region |-> "us-east-1",
                    kind |-> "AWS::EKS::Cluster", id |-> "cl-0abc1234"]
VolumeBinding == [resource |-> VolumeResource, source |-> "cur://containers",
                  period |-> 17, evidence_ref |-> "ref-volume-23",
                  stable_id |-> "stable-volume-v1"]
ClusterBinding == [resource |-> ClusterResource, source |-> "cur://containers",
                   period |-> 18, evidence_ref |-> "ref-cluster-24",
                   stable_id |-> "stable-cluster-v1"]
NoBinding == [resource |-> [account |-> "none", region |-> "none",
                            kind |-> "none", id |-> "none"],
              source |-> "none", period |-> 0, evidence_ref |-> "none",
              stable_id |-> "none"]
ExpectedBinding(check) ==
    IF check = "unattached-volume" THEN VolumeBinding ELSE ClusterBinding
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

VolumeEv(unattached, gib, age) ==
    [kind |-> "volume", unattached |-> unattached, nodes_observed |-> TRUE,
     nodes |-> 0, qty |-> gib, age |-> age]
ClusterEv(nodes_observed, nodes, cluster_hours, age) ==
    [kind |-> "cluster", unattached |-> FALSE, nodes_observed |-> nodes_observed,
     nodes |-> nodes, qty |-> cluster_hours, age |-> age]

VolumePriced == Input(VolumeEv(TRUE, 10, 45), FullRates, "unattached-volume")
ClusterPriced == Input(ClusterEv(TRUE, 0, 24, 45), FullRates, "empty-cluster")
VolumeBoundary == Input(VolumeEv(TRUE, 10, 45), FullRates, "unattached-volume")
VolumeBelow == Input(VolumeEv(TRUE, 9, 45), FullRates, "unattached-volume")
VolumeAbove == Input(VolumeEv(TRUE, 11, 45), FullRates, "unattached-volume")
VolumeNoRate == Input(VolumeEv(TRUE, 10, 0), NoRates, "unattached-volume")
VolumeInvalidQty == Input(VolumeEv(TRUE, -1, 0), FullRates, "unattached-volume")
VolumeAttached == Input(VolumeEv(FALSE, 10, 45), FullRates, "unattached-volume")
VolumeYoung == Input(VolumeEv(TRUE, 10, 29), FullRates, "unattached-volume")
ClusterRunning == Input(ClusterEv(TRUE, 3, 24, 45), FullRates, "empty-cluster")
ClusterNoObs == Input(ClusterEv(FALSE, 0, 24, 0), FullRates, "empty-cluster")
ClusterInvalidObs == Input(ClusterEv(TRUE, -1, 24, 0), FullRates, "empty-cluster")
ClusterYoung == Input(ClusterEv(TRUE, 0, 24, 29), FullRates, "empty-cluster")
VolumeAsCluster == Input(VolumeEv(TRUE, 10, 45), FullRates, "empty-cluster")
ClusterAsVolume == Input(ClusterEv(TRUE, 0, 24, 45), FullRates, "unattached-volume")

VolumeWithBinding(binding) ==
    BoundInput(VolumeEv(TRUE, 10, 45), FullRates, "unattached-volume", binding)
ClusterWithBinding(binding) ==
    BoundInput(ClusterEv(TRUE, 0, 24, 45), FullRates, "empty-cluster", binding)
VolumeOtherAccount == VolumeWithBinding(
    [VolumeBinding EXCEPT !.resource.account = "210987654321"])
VolumeOtherRegion == VolumeWithBinding(
    [VolumeBinding EXCEPT !.resource.region = "us-west-2"])
VolumeOtherKind == VolumeWithBinding(
    [VolumeBinding EXCEPT !.resource.kind = "AWS::EKS::Cluster"])
VolumeOtherId == VolumeWithBinding(
    [VolumeBinding EXCEPT !.resource.id = "vol-other"])
VolumeOtherSource == VolumeWithBinding(
    [VolumeBinding EXCEPT !.source = "cur://other",
                           !.stable_id = "stable-volume-other-source"])
VolumeOtherPeriod == VolumeWithBinding([VolumeBinding EXCEPT !.period = 18])
VolumeOtherRef == VolumeWithBinding(
    [VolumeBinding EXCEPT !.evidence_ref = "ref-volume-24"])
VolumeOtherStable == VolumeWithBinding(
    [VolumeBinding EXCEPT !.stable_id = "stable-volume-v2"])
ClusterOtherAccount == ClusterWithBinding(
    [ClusterBinding EXCEPT !.resource.account = "210987654321"])
ClusterOtherRegion == ClusterWithBinding(
    [ClusterBinding EXCEPT !.resource.region = "us-west-2"])
ClusterOtherKind == ClusterWithBinding(
    [ClusterBinding EXCEPT !.resource.kind = "AWS::EC2::Volume"])
ClusterOtherId == ClusterWithBinding(
    [ClusterBinding EXCEPT !.resource.id = "cl-other"])
ClusterOtherSource == ClusterWithBinding(
    [ClusterBinding EXCEPT !.source = "cur://other",
                            !.stable_id = "stable-cluster-other-source"])
ClusterOtherPeriod == ClusterWithBinding([ClusterBinding EXCEPT !.period = 19])
ClusterOtherRef == ClusterWithBinding(
    [ClusterBinding EXCEPT !.evidence_ref = "ref-cluster-25"])
ClusterOtherStable == ClusterWithBinding(
    [ClusterBinding EXCEPT !.stable_id = "stable-cluster-v2"])

BindingAdverseInputs ==
    {VolumeOtherAccount, VolumeOtherRegion, VolumeOtherKind, VolumeOtherId,
     VolumeOtherSource, VolumeOtherPeriod, VolumeOtherRef, VolumeOtherStable,
     ClusterOtherAccount, ClusterOtherRegion, ClusterOtherKind, ClusterOtherId,
     ClusterOtherSource, ClusterOtherPeriod, ClusterOtherRef, ClusterOtherStable}
BindingCalls ==
    <<VolumeOtherAccount, VolumeOtherRegion, VolumeOtherKind, VolumeOtherId,
      VolumeOtherSource, VolumeOtherPeriod, VolumeOtherRef, VolumeOtherStable,
      ClusterOtherAccount, ClusterOtherRegion, ClusterOtherKind, ClusterOtherId,
      ClusterOtherSource, ClusterOtherPeriod, ClusterOtherRef, ClusterOtherStable>>

AllInputs == {VolumePriced, ClusterPriced, VolumeBoundary, VolumeBelow, VolumeAbove,
              VolumeNoRate, VolumeInvalidQty, VolumeAttached, VolumeYoung,
              ClusterRunning, ClusterNoObs, ClusterInvalidObs, ClusterYoung,
              VolumeAsCluster, ClusterAsVolume} \cup BindingAdverseInputs

Threshold(input) ==
    IF input.check = "unattached-volume"
    THEN input.policy.volume_threshold
    ELSE input.policy.cluster_threshold

MonthlyCost(input) == input.ev.qty * input.rates.rate

Signal(input) ==
    IF input.check = "unattached-volume"
    THEN IF input.ev.kind # "volume" \/ ~input.ev.unattached
         THEN "not-eligible" ELSE "eligible"
    ELSE IF input.ev.kind # "cluster"
         THEN "not-eligible"
         ELSE IF ~input.ev.nodes_observed \/ input.ev.nodes < 0
         THEN "not-assessed"
         ELSE IF input.ev.nodes # 0
         THEN "not-eligible"
         ELSE "eligible"

EvidenceValid(input) ==
    /\ input.ev.age >= 0
    /\ input.ev.qty >= 0
    /\ input.rates.rate >= 0
    /\ input.policy.retention_days >= 0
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
              THEN "missing-observation" ELSE "invalid-observation"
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
    CASE Scenario = "happy" -> <<VolumePriced, ClusterPriced>>
      [] Scenario = "failure" ->
           <<VolumePriced, VolumeNoRate, ClusterNoObs, VolumeInvalidQty,
             ClusterInvalidObs, VolumeAttached, ClusterRunning>>
      [] Scenario = "binding" -> BindingCalls
      [] OTHER -> <<VolumeBoundary, VolumeAbove, VolumeBelow>>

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
            (input.check = "unattached-volume" => input.ev.kind = "volume")
            /\ (input.check = "empty-cluster" => input.ev.kind = "cluster"))
    /\ Classify(VolumeAttached) = "not-eligible"
    /\ Classify(ClusterRunning) = "not-eligible"
    /\ Classify(VolumeYoung) = "not-eligible"
    /\ Classify(ClusterYoung) = "not-eligible"
    /\ Classify(VolumeAsCluster) = "not-eligible"
    /\ Classify(ClusterAsVolume) = "not-eligible"
    /\ Classify(ClusterNoObs) = "not-assessed"
    /\ Classify(VolumePriced) = "priced"
    /\ Classify(ClusterPriced) = "priced"

ThresholdEitherSide ==
    /\ MonthlyCost(VolumePriced) = 10
    /\ MonthlyCost(ClusterPriced) = 24
    /\ Classify(VolumeBoundary) = "priced"
    /\ Classify(VolumeBelow) = "below-threshold"
    /\ Classify(VolumeAbove) = "priced"
    /\ PricedSavings(VolumeBoundary) = 10
    /\ PricedSavings(VolumeBelow) = 0
    /\ PricedSavings(VolumeAbove) = 11

NotAssessedHasNoSavings ==
    /\ Classify(VolumeNoRate) = "not-assessed"
    /\ Reason(VolumeNoRate) = "missing-rate"
    /\ PricedSavings(VolumeNoRate) = 0
    /\ Classify(ClusterNoObs) = "not-assessed"
    /\ Reason(ClusterNoObs) = "missing-observation"
    /\ PricedSavings(ClusterNoObs) = 0
    /\ Classify(VolumeInvalidQty) = "not-assessed"
    /\ PricedSavings(VolumeInvalidQty) = 0
    /\ Classify(ClusterInvalidObs) = "not-assessed"
    /\ Reason(ClusterInvalidObs) = "invalid-observation"
    /\ PricedSavings(ClusterInvalidObs) = 0

BindingIdentityIsolated ==
    /\ FullBindingMatches(VolumePriced.binding, VolumeBinding)
    /\ FullBindingMatches(ClusterPriced.binding, ClusterBinding)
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
    /\ history[1] = Result(VolumePriced)
    /\ history[2] = Result(ClusterPriced)
    /\ history[1].check = "unattached-volume"
    /\ history[1].evidence = VolumePriced.ev
    /\ history[1].binding = VolumeBinding
    /\ history[1].classification = "priced"
    /\ history[1].savings = 10
    /\ history[2].check = "empty-cluster"
    /\ history[2].evidence = ClusterPriced.ev
    /\ history[2].binding = ClusterBinding
    /\ history[2].classification = "priced"
    /\ history[2].savings = 24
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<Publication(ClusterPriced)>>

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
====
