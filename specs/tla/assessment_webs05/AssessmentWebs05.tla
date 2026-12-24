---- MODULE AssessmentWebs05 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "recovery", "unclaimed-recovery", "active-recovery", "edge", "region-recovery"}
ASSUME Scenario \in Scenarios

Checks == {"stopped-instance-retention", "unclaimed-kubernetes-disk"}
MissingInt == -1
Regions == {"us-east-1", "us-west-2"}
PublicationAmounts == {500000, 5000000}

Threshold(check) ==
    IF check = "stopped-instance-retention" THEN 31 ELSE 31
Lookback(check) ==
    IF check = "stopped-instance-retention" THEN 90 ELSE 90

Ev(kind, instance, claim, window, observed, depScope, protected, retained,
   quantity, priced, rate, priceScope) ==
    [kind |-> kind,
     instance |-> instance,
     claim |-> claim,
     attached |-> IF instance = "stopped" THEN "attached" ELSE "unattached",
     kubeRefs |-> IF claim = "bound" THEN "referenced" ELSE "unreferenced",
     window |-> window,
     observed |-> observed,
     depScope |-> depScope,
     protected |-> protected,
     retained |-> retained,
     quantity |-> quantity,
     priced |-> priced,
     rate |-> rate,
     currency |-> "USD",
     resourceRegion |-> "us-east-1",
     rateRegion |-> "us-east-1",
     priceScope |-> priceScope,
     billingPeriod |-> "monthly",
     recorded |-> IF quantity = MissingInt \/ rate = MissingInt THEN 0 ELSE quantity * rate]

StoppedEv(observed) ==
    Ev("ebs-volume", "stopped", "missing", 90, observed, "complete", FALSE, FALSE,
       100, 100, 5000, "complete")
UnclaimedEv(observed) ==
    Ev("ebs-volume", "missing", "released", 90, observed, "complete", FALSE, FALSE,
       100, 100, 5000, "complete")

SignalOutcome(check, ev) ==
    IF check = "stopped-instance-retention"
    THEN IF ev.instance = "missing" THEN "missing-instance-state"
         ELSE IF ev.instance = "running" THEN "active-counterexample"
         ELSE "ok"
    ELSE IF ev.claim = "missing" THEN "missing-claim-state"
         ELSE IF ev.claim = "bound" THEN "active-counterexample"
         ELSE "ok"

AttachmentOutcome(check, ev) ==
    IF check /= "stopped-instance-retention" THEN "ok"
    ELSE IF ev.attached = "missing" THEN "missing-volume-attachment"
    ELSE IF ev.attached = "unattached" THEN "active-counterexample"
    ELSE "ok"

KubernetesReferenceOutcome(check, ev) ==
    IF check /= "unclaimed-kubernetes-disk" THEN "ok"
    ELSE IF ev.kubeRefs = "missing" THEN "missing-kubernetes-references"
    ELSE IF ev.kubeRefs = "referenced" THEN "active-counterexample"
    ELSE "ok"

IntervalOutcome(check, ev) ==
    IF ev.window = MissingInt THEN "missing-observation-window"
    ELSE IF ev.observed = MissingInt THEN "missing-observations"
    ELSE IF ev.window < 0 \/ ev.observed < 0 THEN "invalid-quantity"
    ELSE IF ev.observed > ev.window THEN "inconsistent-observation"
    ELSE IF ev.window < Lookback(check) THEN "short-lookback"
    ELSE "ok"

ScopeOutcome(ev) ==
    IF ev.depScope = "missing" THEN "missing-dependency-scope"
    ELSE IF ev.depScope = "incomplete" THEN "incomplete-dependency-scope"
    ELSE "ok"

RecordedAmountMatches(ev, savings) ==
    savings > 0 /\ ev.recorded > 0 /\ savings = ev.recorded

RegionOutcome(ev) ==
    IF ev.rate /= MissingInt /\ ev.resourceRegion /= ev.rateRegion
    THEN "price-region-mismatch"
    ELSE "ok"

PriceOutcome(ev) ==
    IF ev.quantity = MissingInt THEN "unpriced-missing-quantity"
    ELSE IF ev.quantity <= 0 THEN "invalid-quantity"
    ELSE IF ev.priceScope = "incomplete" THEN "unpriced-missing-price-scope"
    ELSE IF ev.priced = MissingInt THEN "unpriced-missing-quantity"
    ELSE IF ev.priced < 0 THEN "invalid-quantity"
    ELSE IF ev.priced /= ev.quantity THEN "unpriced-quantity-mismatch"
    ELSE IF ev.currency /= "USD" THEN "unpriced-unsupported-currency"
    ELSE IF ev.rate = MissingInt THEN "unpriced-missing-rate"
    ELSE IF ev.rate <= 0 THEN "invalid-rate"
    ELSE "priced"

Res(classification, check, reason, component, savings, observed) ==
    [classification |-> classification,
     check |-> check,
     reason |-> reason,
     component |-> component,
     savings |-> savings,
     observed |-> observed]

NoResult == Res("not-assessed", "", "none", "none", 0, MissingInt)

UnknownRes(check, reason, observed) ==
    Res("not-assessed", check, reason, "none", 0, observed)

PriceRes(check, ev) ==
    LET po == PriceOutcome(ev)
    IN IF po = "priced"
       THEN Res("match", check, "none", "priced", ev.quantity * ev.rate, ev.observed)
       ELSE IF po \in {"invalid-quantity", "invalid-rate"}
            THEN UnknownRes(check, po, ev.observed)
            ELSE Res("match", check, po, "unpriced", 0, ev.observed)

Result(check, ev) ==
    IF ev.protected
    THEN Res("no-match", check, "protected", "none", 0, ev.observed)
    ELSE IF ev.retained
         THEN Res("no-match", check, "retained", "none", 0, ev.observed)
         ELSE IF ev.kind /= "ebs-volume"
              THEN Res("no-match", check, "wrong-kind", "none", 0, ev.observed)
              ELSE IF SignalOutcome(check, ev) = "active-counterexample"
                   THEN Res("no-match", check, "active-counterexample", "none", 0, ev.observed)
                   ELSE IF SignalOutcome(check, ev) /= "ok"
                        THEN UnknownRes(check, SignalOutcome(check, ev), ev.observed)
                         ELSE IF AttachmentOutcome(check, ev) = "active-counterexample"
                              THEN Res("no-match", check, "active-counterexample", "none", 0, ev.observed)
                              ELSE IF AttachmentOutcome(check, ev) /= "ok"
                                   THEN UnknownRes(check, AttachmentOutcome(check, ev), ev.observed)
                                   ELSE IF KubernetesReferenceOutcome(check, ev) = "active-counterexample"
                                        THEN Res("no-match", check, "active-counterexample", "none", 0, ev.observed)
                                        ELSE IF KubernetesReferenceOutcome(check, ev) /= "ok"
                                             THEN UnknownRes(check, KubernetesReferenceOutcome(check, ev), ev.observed)
                                             ELSE IF IntervalOutcome(check, ev) /= "ok"
                                             THEN UnknownRes(check, IntervalOutcome(check, ev), ev.observed)
                                             ELSE IF ScopeOutcome(ev) /= "ok"
                                  THEN UnknownRes(check, ScopeOutcome(ev), ev.observed)
                                  ELSE IF ev.observed < Threshold(check)
                                       THEN Res("no-match", check, "below-threshold", "none", 0, ev.observed)
                                       ELSE IF RegionOutcome(ev) /= "ok"
                                            THEN UnknownRes(check, RegionOutcome(ev), ev.observed)
                                            ELSE PriceRes(check, ev)

Publication(r, ev) ==
    IF r.classification = "match" /\ r.component = "priced"
       /\ ev.billingPeriod = "monthly"
       /\ RecordedAmountMatches(ev, r.savings)
    THEN <<r.savings>>
    ELSE <<>>

UnclaimedInput == [check |-> "unclaimed-kubernetes-disk", ev |-> UnclaimedEv(31)]
UnclaimedRecoveryInput ==
    [check |-> "unclaimed-kubernetes-disk", ev |-> UnclaimedEv(40)]
NonUsdInput ==
    [check |-> "stopped-instance-retention",
     ev |-> [StoppedEv(40) EXCEPT !.currency = "EUR"]]
StoppedInput == [check |-> "stopped-instance-retention", ev |-> StoppedEv(31)]
RegionMismatchInput ==
    [check |-> "stopped-instance-retention",
     ev |-> [StoppedEv(31) EXCEPT !.rateRegion = "us-west-2"]]
ScopedResource(region) ==
    [account |-> "123456789012", region |-> region,
     kind |-> "AWS::EC2::Volume", id |-> "vol-0web05regional"]
ScopedObservation(resource, ev) ==
    [resource |-> resource, check |-> "stopped-instance-retention", ev |-> ev]
ScopedBatch ==
    <<ScopedObservation(ScopedResource("us-east-1"), StoppedEv(31)),
      ScopedObservation(ScopedResource("us-west-2"),
          [StoppedEv(31) EXCEPT !.quantity = 80, !.priced = 80, !.recorded = 400000]),
      ScopedObservation(ScopedResource("us-east-1"), StoppedEv(31))>>
ScopedSameEvidenceBatch ==
    <<ScopedObservation(ScopedResource("us-east-1"), StoppedEv(31)),
      ScopedObservation(ScopedResource("us-west-2"), StoppedEv(31))>>
ScopedConflictBatch ==
    <<ScopedObservation(ScopedResource("us-east-1"), StoppedEv(31)),
      ScopedObservation(ScopedResource("us-east-1"),
          [StoppedEv(31) EXCEPT !.quantity = 80, !.priced = 80, !.recorded = 400000])>>
ScopedConflictReverseBatch ==
    <<ScopedObservation(ScopedResource("us-east-1"),
          [StoppedEv(31) EXCEPT !.quantity = 80, !.priced = 80, !.recorded = 400000]),
      ScopedObservation(ScopedResource("us-east-1"), StoppedEv(31))>>
ScopedLocalIdCollisionBatch ==
    <<ScopedObservation(ScopedResource("us-east-1"), StoppedEv(31)),
      ScopedObservation(ScopedResource("us-west-2"),
          [StoppedEv(31) EXCEPT !.quantity = 80, !.priced = 80, !.recorded = 400000])>>
ScopedLocalIdCollisionReverseBatch ==
    <<ScopedObservation(ScopedResource("us-west-2"),
          [StoppedEv(31) EXCEPT !.quantity = 80, !.priced = 80, !.recorded = 400000]),
      ScopedObservation(ScopedResource("us-east-1"), StoppedEv(31))>>
ScopedPolicyBatch ==
    <<ScopedObservation(ScopedResource("us-east-1"), StoppedEv(31)),
      [resource |-> ScopedResource("us-east-1"),
       check |-> "unclaimed-kubernetes-disk", ev |-> UnclaimedEv(31)]>>
ScopedBatchKey(input) == <<input.resource, input.check>>
ScopedBatchKeys(batch) == {ScopedBatchKey(batch[i]) : i \in DOMAIN batch}
ScopedBatchEvidence(batch, key) ==
    UNION {IF ScopedBatchKey(batch[index]) = key THEN {batch[index].ev} ELSE {} : index \in DOMAIN batch}

AnnualInput ==
    [check |-> "stopped-instance-retention",
     ev |-> [StoppedEv(31) EXCEPT !.billingPeriod = "annual"]]
MispricedInput ==
    [check |-> "stopped-instance-retention",
     ev |-> [StoppedEv(31) EXCEPT !.recorded = 5000000]]
StoppedNearMissInput == [check |-> "stopped-instance-retention", ev |-> StoppedEv(30)]
RemovedWindowInput ==
    [check |-> "stopped-instance-retention",
     ev |-> Ev("ebs-volume", "stopped", "missing", MissingInt, 30, "complete",
               FALSE, FALSE, 100, 100, 5000, "complete")]
UnclaimedNearMissInput ==
    [check |-> "unclaimed-kubernetes-disk", ev |-> UnclaimedEv(30)]
MissingAttachmentInput ==
    [check |-> "stopped-instance-retention",
     ev |-> [StoppedEv(40) EXCEPT !.attached = "missing"]]
UnattachedInput ==
    [check |-> "stopped-instance-retention",
     ev |-> [StoppedEv(40) EXCEPT !.attached = "unattached"]]
MissingKubernetesReferencesInput ==
    [check |-> "unclaimed-kubernetes-disk",
     ev |-> [UnclaimedEv(40) EXCEPT !.kubeRefs = "missing"]]
ReferencedKubernetesInput ==
    [check |-> "unclaimed-kubernetes-disk",
     ev |-> [UnclaimedEv(40) EXCEPT !.kubeRefs = "referenced"]]
UnpricedInput ==
    [check |-> "stopped-instance-retention",
     ev |-> Ev("ebs-volume", "stopped", "missing", 90, 40, "complete",
               FALSE, FALSE, MissingInt, MissingInt, MissingInt, "incomplete")]
RunningInput ==
    [check |-> "stopped-instance-retention",
     ev |-> Ev("ebs-volume", "running", "missing", 90, 40, "complete",
               FALSE, FALSE, 100, 100, 5000, "complete")]
SnapshotInput ==
    [check |-> "stopped-instance-retention",
     ev |-> Ev("snapshot", "stopped", "missing", 90, 40, "complete",
               FALSE, FALSE, 100, 100, 5000, "complete")]
ProtectedInput ==
    [check |-> "stopped-instance-retention",
     ev |-> Ev("ebs-volume", "stopped", "missing", 90, 40, "complete",
               TRUE, FALSE, 100, 100, 5000, "complete")]
RetainedInput ==
    [check |-> "unclaimed-kubernetes-disk",
     ev |-> Ev("ebs-volume", "missing", "released", 30, 20, "complete",
               FALSE, TRUE, 100, 100, 5000, "complete")]

AllInputs ==
    {StoppedInput, StoppedNearMissInput, RemovedWindowInput, UnclaimedInput,
     UnpricedInput, RunningInput, SnapshotInput, ProtectedInput, RetainedInput,
     UnclaimedNearMissInput, MissingAttachmentInput, UnattachedInput, MissingKubernetesReferencesInput,
     ReferencedKubernetesInput, MispricedInput, AnnualInput, NonUsdInput,
     RegionMismatchInput,
     UnclaimedRecoveryInput}

InputResult(input) == Result(input.check, input.ev)

Calls ==
    CASE Scenario = "happy" -> <<StoppedInput, StoppedInput>>
      [] Scenario = "failure" -> <<StoppedInput, RunningInput, RemovedWindowInput>>
      [] Scenario = "recovery" ->
           <<StoppedInput, MispricedInput, AnnualInput, StoppedInput>>
      [] Scenario = "unclaimed-recovery" ->
           <<UnclaimedInput, RetainedInput, UnclaimedRecoveryInput>>
      [] Scenario = "active-recovery" ->
           <<StoppedInput, RunningInput, StoppedInput>>
      [] Scenario = "region-recovery" ->
           <<StoppedInput, RegionMismatchInput, StoppedInput>>
      [] Scenario = "edge" ->
           <<StoppedInput, StoppedNearMissInput, UnclaimedInput, UnclaimedNearMissInput>>
CallLimit == Len(Calls)
ResultDomain ==
    {NoResult} \cup {Result(c, i.ev) : c \in Checks, i \in AllInputs}

ScopedIdentityBatch ==
    LET east == ScopedBatchKey(ScopedBatch[1])
        west == ScopedBatchKey(ScopedBatch[2])
    IN /\ Len(ScopedBatch) = 3
       /\ ScopedBatch[1].resource.id = ScopedBatch[2].resource.id
       /\ ScopedBatch[1].resource.region /= ScopedBatch[2].resource.region
       /\ Cardinality(ScopedBatchKeys(ScopedBatch)) = 2
       /\ Cardinality(ScopedBatchEvidence(ScopedBatch, east)) = 1
       /\ Cardinality(ScopedBatchEvidence(ScopedBatch, west)) = 1
       /\ Cardinality(ScopedBatchKeys(ScopedSameEvidenceBatch)) = 2
       /\ Cardinality(ScopedBatchEvidence(ScopedSameEvidenceBatch,
            ScopedBatchKey(ScopedSameEvidenceBatch[1]))) = 1
       /\ Cardinality(ScopedBatchEvidence(ScopedSameEvidenceBatch,
            ScopedBatchKey(ScopedSameEvidenceBatch[2]))) = 1
       /\ Cardinality(ScopedBatchKeys(<<ScopedBatch[1], ScopedBatch[2]>>)) = 2
       /\ Cardinality(ScopedBatchKeys(<<ScopedBatch[2], ScopedBatch[1]>>)) = 2
       /\ Cardinality(ScopedBatchKeys(ScopedConflictBatch)) = 1
       /\ Cardinality(ScopedBatchEvidence(ScopedConflictBatch, east)) = 2
       /\ Cardinality(ScopedBatchEvidence(ScopedConflictReverseBatch, east)) = 2
       /\ Cardinality(ScopedBatchKeys(ScopedLocalIdCollisionBatch)) = 2
       /\ Cardinality(ScopedBatchKeys(ScopedLocalIdCollisionReverseBatch)) = 2
       /\ ScopedPolicyBatch[1].resource = ScopedPolicyBatch[2].resource
       /\ ScopedPolicyBatch[1].check /= ScopedPolicyBatch[2].check
       /\ Cardinality(ScopedBatchKeys(ScopedPolicyBatch)) = 2
       /\ Cardinality(ScopedBatchKeys(<<ScopedPolicyBatch[1], ScopedPolicyBatch[2]>>)) = 2
       /\ Cardinality(ScopedBatchKeys(<<ScopedPolicyBatch[2], ScopedPolicyBatch[1]>>)) = 2

VARIABLES phase, call, public_result, consumer_result, history, publication, publication_history, current_input
vars == <<phase, call, public_result, consumer_result, history, publication, publication_history, current_input>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ publication_history = <<>>
    /\ current_input = NoResult

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == InputResult(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = Publication(result, Calls[call].ev)
          /\ publication_history' = Append(publication_history, publication')
          /\ current_input' = Calls[call]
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
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication_history \in Seq({<<>>} \cup {<<n>> : n \in PublicationAmounts})
    /\ Len(publication_history) <= CallLimit
    /\ publication \in {<<>>} \cup {<<n>> : n \in PublicationAmounts}
    /\ current_input \in {NoResult} \cup AllInputs

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.ev.kind \in {"ebs-volume", "snapshot"}
         /\ input.ev.instance \in {"running", "stopped", "missing"}
         /\ input.ev.claim \in {"bound", "released", "unbound", "missing"}
         /\ input.ev.attached \in {"attached", "unattached", "missing"}
         /\ input.ev.kubeRefs \in {"referenced", "unreferenced", "missing"}
         /\ input.ev.window \in {-1, 30, 31, 90}
         /\ input.ev.observed \in {-1, 20, 29, 30, 31, 40}
         /\ input.ev.depScope \in {"missing", "incomplete", "complete"}
         /\ input.ev.quantity \in {-1, 100}
         /\ input.ev.priced \in {-1, 100}
         /\          input.ev.rate \in {-1, 5000}
         /\ input.ev.recorded \in {0, 500000, 5000000}
         /\          input.ev.billingPeriod \in {"monthly", "annual"}
         /\ input.ev.currency \in {"USD", "EUR"}
         /\ input.ev.resourceRegion \in Regions
         /\ input.ev.rateRegion \in Regions

EligibilityIsolatesCheck ==
    /\ (Result("stopped-instance-retention", MissingAttachmentInput.ev)).classification = "not-assessed"
    /\ (Result("stopped-instance-retention", MissingAttachmentInput.ev)).reason = "missing-volume-attachment"
    /\ (Result("stopped-instance-retention", UnattachedInput.ev)).classification = "no-match"
    /\ (Result("stopped-instance-retention", UnattachedInput.ev)).reason = "active-counterexample"
    /\ (Result("unclaimed-kubernetes-disk", MissingKubernetesReferencesInput.ev)).classification = "not-assessed"
    /\ (Result("unclaimed-kubernetes-disk", MissingKubernetesReferencesInput.ev)).reason = "missing-kubernetes-references"
    /\ (Result("unclaimed-kubernetes-disk", ReferencedKubernetesInput.ev)).classification = "no-match"
    /\ (Result("unclaimed-kubernetes-disk", ReferencedKubernetesInput.ev)).reason = "active-counterexample"
    /\ \A i \in AllInputs :
         i.ev.kind /= "ebs-volume" =>
             ((Result(i.check, i.ev)).classification = "no-match"
              /\ (Result(i.check, i.ev)).reason = "wrong-kind")
    /\ (Result("stopped-instance-retention", UnclaimedInput.ev)).classification = "not-assessed"
    /\ (Result("stopped-instance-retention", UnclaimedInput.ev)).reason = "missing-instance-state"
    /\ (Result("unclaimed-kubernetes-disk", StoppedInput.ev)).classification = "not-assessed"
    /\ (Result("unclaimed-kubernetes-disk", StoppedInput.ev)).reason = "missing-claim-state"
    /\ (Result("stopped-instance-retention", SnapshotInput.ev)).reason = "wrong-kind"
    /\ (Result("stopped-instance-retention", RunningInput.ev)).classification = "no-match"
    /\ (Result("stopped-instance-retention", RunningInput.ev)).reason = "active-counterexample"

HygieneFlagsSuppressMatch ==
    /\ \A i \in AllInputs :
         (i.ev.protected \/ i.ev.retained) =>
             (Result(i.check, i.ev)).classification = "no-match"
    /\ (InputResult(ProtectedInput)).reason = "protected"
    /\ (InputResult(RetainedInput)).reason = "retained"

ThresholdEitherSide ==
    /\ \A i \in AllInputs :
         (Result(i.check, i.ev)).classification = "match" =>
             i.ev.observed >= Threshold(i.check)
    /\ (InputResult(StoppedInput)).classification = "match"
    /\ (InputResult(StoppedInput)).observed = Threshold(StoppedInput.check)
    /\ (InputResult(StoppedNearMissInput)).classification = "no-match"
    /\ (InputResult(StoppedNearMissInput)).reason = "below-threshold"
    /\ (InputResult(UnclaimedInput)).classification = "match"
    /\ (InputResult(UnclaimedInput)).observed = Threshold(UnclaimedInput.check)
    /\ (InputResult(UnclaimedNearMissInput)).classification = "no-match"
    /\ (InputResult(UnclaimedNearMissInput)).reason = "below-threshold"

PriceRegionBinding ==
    /\ StoppedInput.ev.resourceRegion = StoppedInput.ev.rateRegion
    /\ (InputResult(StoppedInput)).classification = "match"
    /\ (InputResult(StoppedInput)).component = "priced"
    /\ (InputResult(StoppedInput)).savings = 500000
    /\ Publication(InputResult(StoppedInput), StoppedInput.ev) = <<500000>>
    /\ RegionMismatchInput.ev.resourceRegion /= RegionMismatchInput.ev.rateRegion
    /\ (InputResult(RegionMismatchInput)).classification = "not-assessed"
    /\ (InputResult(RegionMismatchInput)).reason = "price-region-mismatch"
    /\ (InputResult(RegionMismatchInput)).savings = 0
    /\ Publication(InputResult(RegionMismatchInput), RegionMismatchInput.ev) = <<>>
    /\ \A i \in AllInputs :
         (Result(i.check, i.ev)).component = "priced" =>
             i.ev.resourceRegion = i.ev.rateRegion
UnsupportedCurrencyNeverPriced ==
    /\ (InputResult(NonUsdInput)).classification = "match"
    /\ (InputResult(NonUsdInput)).component = "unpriced"
    /\ (InputResult(NonUsdInput)).reason = "unpriced-unsupported-currency"
    /\ Publication(InputResult(NonUsdInput), NonUsdInput.ev) = <<>>
    /\ \A i \in AllInputs :
         i.ev.currency /= "USD" => (Result(i.check, i.ev)).component /= "priced"

NotAssessedHasNoSavings ==
    /\ \A i \in AllInputs :
         (Result(i.check, i.ev)).classification = "not-assessed" =>
             (Result(i.check, i.ev)).savings = 0
    /\ \A i \in AllInputs :
         (Result(i.check, i.ev)).component = "unpriced" =>
             (Result(i.check, i.ev)).savings = 0
    /\ (InputResult(RemovedWindowInput)).classification = "not-assessed"
    /\ (InputResult(RemovedWindowInput)).reason = "missing-observation-window"
    /\ (InputResult(UnpricedInput)).classification = "match"
    /\ (InputResult(UnpricedInput)).component = "unpriced"
    /\ (InputResult(UnpricedInput)).reason = "unpriced-missing-quantity"
    /\ Publication(InputResult(UnpricedInput), UnpricedInput.ev) = <<>>
    /\ Publication(InputResult(RemovedWindowInput), RemovedWindowInput.ev) = <<>>

PricedSavingsEqualsProduct ==
    /\ \A i \in AllInputs :
         (Result(i.check, i.ev)).component = "priced" =>
             (Result(i.check, i.ev)).savings = i.ev.quantity * i.ev.rate
    /\ (InputResult(StoppedInput)).savings = 500000
    /\ (InputResult(UnclaimedInput)).savings = 500000

MonthlyRateRequiresMonthlyProjection ==
    /\ AnnualInput.ev.billingPeriod = "annual"
    /\ InputResult(AnnualInput).classification = "match"
    /\ Publication(InputResult(AnnualInput), AnnualInput.ev) = <<>>
    /\ Publication(InputResult(StoppedInput), StoppedInput.ev) = <<500000>>
    /\ (current_input = AnnualInput => publication = <<>>)
    /\ (current_input = StoppedInput => publication = <<500000>>)

ProvenanceMismatchRejected ==
    /\ ~RecordedAmountMatches(MispricedInput.ev, InputResult(MispricedInput).savings)
    /\ Publication(InputResult(MispricedInput), MispricedInput.ev) = <<>>
    /\ Publication(InputResult(StoppedInput), StoppedInput.ev) = <<500000>>
    /\ (current_input = MispricedInput => publication = <<>>)
    /\ (current_input = StoppedInput => publication = <<500000>>)
    /\ MonthlyRateRequiresMonthlyProjection

PublicationHistoryMatchesCalls ==
    /\ Len(publication_history) = Len(history)
    /\ \A i \in 1..Len(publication_history) :
         publication_history[i] = Publication(InputResult(Calls[i]), Calls[i].ev)
    /\ (Len(publication_history) = 0 => publication = <<>>)
    /\ (Len(publication_history) > 0 => publication = publication_history[Len(publication_history)])

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = InputResult(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ \A i \in 1..Len(history) :
         (history[i].classification = "match" /\ history[i].component = "priced")
             => history[i].check = InputResult(Calls[i]).check

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (current_input = NoResult => publication = <<>>)
    /\ (current_input \in AllInputs
        => publication = Publication(public_result, current_input.ev))
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = InputResult(StoppedInput)
    /\ history[2] = InputResult(StoppedInput)
    /\ history[1] = history[2]
    /\ history[1].classification = "match"
    /\ history[1].component = "priced"
    /\ history[1].savings = 500000
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<500000>>

HappyCompletionCorrect ==
    /\ (Scenario = "happy" => Len(history) = Len(publication_history))
    /\ (Scenario = "happy" =>
        \A index \in 1..Len(history):
            /\ history[index] = InputResult(StoppedInput)
            /\ publication_history[index] = <<500000>>)
    /\ (Scenario = "happy" /\ Len(history) > 0 =>
        /\ public_result = history[Len(history)]
        /\ consumer_result = history[Len(history)]
        /\ publication = <<500000>>)
    /\ (Scenario = "happy" /\ phase = "done" => HappyWitness)

FailureActiveTransition ==
    Scenario = "failure" /\ Len(history) >= 2
        => /\ history[2] = InputResult(RunningInput)
           /\ history[2].classification = "no-match"
           /\ history[2].reason = "active-counterexample"
           /\ publication_history[2] = <<>>

FailureWindowTransition ==
    Scenario = "failure" /\ Len(history) = 3
        => /\ history[3] = InputResult(RemovedWindowInput)
           /\ history[3].classification = "not-assessed"
           /\ history[3].reason = "missing-observation-window"

EdgeStoppedThresholdTransition ==
    Scenario = "edge" /\ Len(history) >= 2
        => /\ history[1] = InputResult(StoppedInput)
           /\ history[1].classification = "match"
           /\ history[1].observed = Threshold(StoppedInput.check)
           /\ history[2] = InputResult(StoppedNearMissInput)
           /\ history[2].classification = "no-match"
           /\ history[2].reason = "below-threshold"
           /\ publication_history[2] = <<>>

EdgeUnclaimedThresholdTransition ==
    Scenario = "edge" /\ Len(history) >= 4
        => /\ history[3] = InputResult(UnclaimedInput)
           /\ history[3].classification = "match"
           /\ history[3].observed = Threshold(UnclaimedInput.check)
           /\ history[4] = InputResult(UnclaimedNearMissInput)
           /\ history[4].classification = "no-match"
           /\ history[4].reason = "below-threshold"
           /\ publication_history[4] = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = InputResult(StoppedInput)
    /\ history[1].classification = "match"
    /\ history[1].savings = 500000
    /\ history[2] = InputResult(RunningInput)
    /\ history[2].classification = "no-match"
    /\ history[2].reason = "active-counterexample"
    /\ history[2].savings = 0
    /\ history[3] = InputResult(RemovedWindowInput)
    /\ history[3].classification = "not-assessed"
    /\ history[3].reason = "missing-observation-window"
    /\ history[3].savings = 0
    /\ publication_history = <<<<500000>>, <<>>, <<>> >>
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = InputResult(StoppedInput)
    /\ history[1].classification = "match"
    /\ history[1].observed = Threshold(StoppedInput.check)
    /\ history[1].savings = 500000
    /\ history[2] = InputResult(StoppedNearMissInput)
    /\ history[2].classification = "no-match"
    /\ history[2].reason = "below-threshold"
    /\ history[2].savings = 0
    /\ history[3] = InputResult(UnclaimedInput)
    /\ history[3].classification = "match"
    /\ history[3].observed = Threshold(UnclaimedInput.check)
    /\ history[3].savings = 500000
    /\ history[4] = InputResult(UnclaimedNearMissInput)
    /\ history[4].classification = "no-match"
    /\ history[4].reason = "below-threshold"
    /\ history[4].savings = 0
    /\ publication_history = <<<<500000>>, <<>>, <<500000>>, <<>> >>
    /\ public_result = history[4]
    /\ consumer_result = history[4]
    /\ publication = <<>>

UnclaimedRecoveryWitness ==
    /\ Scenario = "unclaimed-recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = InputResult(UnclaimedInput)
    /\ history[1].check = "unclaimed-kubernetes-disk"
    /\ history[1].classification = "match"
    /\ history[1].component = "priced"
    /\ history[1].savings = 500000
    /\ history[2] = InputResult(RetainedInput)
    /\ history[2].classification = "no-match"
    /\ history[2].reason = "retained"
    /\ history[3] = InputResult(UnclaimedRecoveryInput)
    /\ history[3].classification = "match"
    /\ history[3].component = "priced"
    /\ history[3].observed = 40
    /\ history[3].savings = 500000
    /\ publication_history = <<<<500000>>, <<>>, <<500000>>>>
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<500000>>
RegionRecoveryWitness ==
    /\ Scenario = "region-recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = InputResult(StoppedInput)
    /\ history[1].classification = "match"
    /\ history[1].component = "priced"
    /\ history[1].savings = 500000
    /\ history[2] = InputResult(RegionMismatchInput)
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "price-region-mismatch"
    /\ history[2].savings = 0
    /\ history[3] = InputResult(StoppedInput)
    /\ history[3].classification = "match"
    /\ history[3].component = "priced"
    /\ history[3].savings = 500000
    /\ publication_history = <<<<500000>>, <<>>, <<500000>>>>
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<500000>>

ActiveRecoveryWitness ==
    /\ Scenario = "active-recovery"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = InputResult(StoppedInput)
    /\ history[1].classification = "match"
    /\ history[1].component = "priced"
    /\ history[1].savings = 500000
    /\ history[2] = InputResult(RunningInput)
    /\ history[2].classification = "no-match"
    /\ history[2].reason = "active-counterexample"
    /\ history[3] = InputResult(StoppedInput)
    /\ history[3].classification = "match"
    /\ history[3].component = "priced"
    /\ history[3].savings = 500000
    /\ publication_history = <<<<500000>>, <<>>, <<500000>>>>
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<500000>>


RecoveryWitness ==
    /\ Scenario = "recovery"
    /\ ProvenanceMismatchRejected
    /\ Len(publication_history) = 4
    /\ publication_history[1] = <<500000>>
    /\ publication_history[2] = <<>>
    /\ publication_history[3] = <<>>
    /\ publication_history[4] = <<500000>>
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = InputResult(StoppedInput)
    /\ history[1].classification = "match"
    /\ history[1].component = "priced"
    /\ history[1].savings = 500000
    /\ history[2] = InputResult(MispricedInput)
    /\ history[2].classification = "match"
    /\ history[2].component = "priced"
    /\ history[2].savings = 500000
    /\ Publication(history[2], MispricedInput.ev) = <<>>
    /\ history[3] = InputResult(AnnualInput)
    /\ history[3].classification = "match"
    /\ Publication(history[3], AnnualInput.ev) = <<>>
    /\ history[4] = InputResult(StoppedInput)
    /\ history[4].classification = "match"
    /\ history[4].component = "priced"
    /\ history[4].savings = 500000
    /\ public_result = history[4]
    /\ consumer_result = history[4]
    /\ publication = <<500000>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedUnclaimedRecovery == ~UnclaimedRecoveryWitness
NotReachedActiveRecovery == ~ActiveRecoveryWitness
NotReachedEdge == ~EdgeWitness
NotReachedRegionRecovery == ~RegionRecoveryWitness
====
