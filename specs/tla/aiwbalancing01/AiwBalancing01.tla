---- MODULE AiwBalancing01 ----
EXTENDS Integers

CONSTANT Scenario

NoTargets == "aiwbalancing01.load_balancer.no_targets"
EmptyListeners == "aiwbalancing01.load_balancer.empty_listeners"
IDs == {NoTargets, EmptyListeners}
Scenarios == {"no_targets", "empty_listeners", "empty_listeners_unpriced", "dependency_recovery", "source_swap", "bad_source_pair", "no_targets_missing_signal", "empty_listeners_missing_signal"}
AdverseScenarios == {"no_targets", "empty_listeners"}
NoPublication == [
    kind |-> "none", id |-> "", amount |-> "none",
    decision |-> "not_assessed", unpricedReason |-> "none"
]

VARIABLES evidence, price, classification, publication, step
vars == <<evidence, price, classification, publication, step>>

\* PublishAt/RecoverInterval/etc. are the policy classifier and are refined by
\* core::classify. Classify keeps NoMatch for failed policy predicates only;
\* IdentityBound models proven_price's later finding/view/log/resource join.
\* ScopedPublication models report/savings serialization after that join.

ExpectedSource(id) == IF id = NoTargets THEN "DescribeTargetGroups" ELSE "DescribeLoadBalancers"
ExpectedDependency(id) == IF id = NoTargets THEN "DescribeTargetHealth" ELSE "DescribeListeners"
AllSources == {"DescribeTargetGroups", "DescribeTargetHealth", "DescribeLoadBalancers", "DescribeListeners", "Other"}
ExpectedUnit(id) == IF id = NoTargets THEN "registered_targets" ELSE "listeners"

BaseEvidence(id) == [
    id |-> id,
    subject |-> 41,
    resource |-> "lb-a",
    period |-> 17,
    evidenceRef |-> 17,
    provenanceRef |-> 17,
    viewCopies |-> 1,
    resourceOrder |-> "ab",
    source |-> ExpectedSource(id),
    dependencySource |-> ExpectedDependency(id),
    sourcePresent |-> TRUE,
    dependencySourcePresent |-> TRUE,
    provenancePresent |-> TRUE,
    intervalPresent |-> TRUE,
    scopeComplete |-> TRUE,
    signalPresent |-> TRUE,
    signalUnit |-> ExpectedUnit(id),
    count |-> 0,
    protection |-> "none"
]

RequiredEvidence(e) ==
    /\ e.sourcePresent
    /\ e.dependencySourcePresent
    /\ e.provenancePresent
    /\ e.intervalPresent
    /\ e.scopeComplete

Eligible(e) ==
    /\ e.signalPresent
    /\ e.signalUnit = ExpectedUnit(e.id)

Priced(p) == p.present /\ p.bound

PolicySourcePair(e) ==
    /\ (e.id = NoTargets => e.source = "DescribeTargetGroups")
    /\ (e.id = NoTargets => e.dependencySource = "DescribeTargetHealth")
    /\ (e.id = EmptyListeners => e.source = "DescribeLoadBalancers")
    /\ (e.id = EmptyListeners => e.dependencySource = "DescribeListeners")

IdentityBound(e, p) ==
    /\ e.viewCopies = 1
    /\ p.subject = e.subject
    /\ p.resource = e.resource
    /\ p.period = e.period
    /\ p.evidenceRef = e.evidenceRef
    /\ p.provenanceRef = e.provenanceRef

DecisionFor(e, p) ==
    IF ~Priced(p) THEN "not_assessed"
    ELSE IF p.amount = 0 THEN "no_savings"
    ELSE IF e.protection = "protected" THEN "protected"
    ELSE IF e.protection = "retention" THEN "retention_blocked"
    ELSE "remediation_recommended"

\* Native classification decides whether current evidence still matches.
\* Scoped revalidation separately decides whether a match can be published
\* against the current finding, view/log identity, resource and period.
Classify(e, p) ==
    IF ~RequiredEvidence(e) THEN [
        kind |-> "unknown", id |-> e.id, amount |-> "none",
        decision |-> "not_assessed", unpricedReason |-> "evidence_unknown"
    ] ELSE IF ~e.signalPresent THEN [
        kind |-> "unknown", id |-> e.id, amount |-> "none",
        decision |-> "not_assessed", unpricedReason |-> "missing_signal"
    ] ELSE IF ~Eligible(e) \/ ~PolicySourcePair(e) \/ e.count # 0 THEN [
        kind |-> "no_match", id |-> "", amount |-> "none",
        decision |-> "not_assessed", unpricedReason |-> "none"
    ] ELSE [
        kind |-> "match",
        id |-> e.id,
        amount |-> IF Priced(p) THEN p.hourlyRate ELSE "none",
        decision |-> DecisionFor(e, p),
        unpricedReason |-> IF Priced(p) THEN "none" ELSE "missing_price"
    ]

ScopedPublication(e, p) ==
    IF Classify(e, p).kind = "match" /\ IdentityBound(e, p)
    THEN Classify(e, p)
    ELSE IF Classify(e, p).kind = "match" THEN NoPublication
    ELSE Classify(e, p)

Init ==
    /\ Scenario \in Scenarios
    /\ evidence = BaseEvidence(
        IF Scenario \in {"no_targets", "no_targets_missing_signal"}
        THEN NoTargets ELSE EmptyListeners)
    /\ price = [
        present |-> Scenario # "empty_listeners_unpriced",
        bound |-> TRUE,
        subject |-> 41,
        resource |-> "lb-a",
        period |-> 17,
        evidenceRef |-> 17,
        provenanceRef |-> 17,
        quantity |-> 3,
        hourlyRate |-> 200,
        amount |-> 600
    ]
    /\ classification = NoPublication
    /\ publication = NoPublication
    /\ step = 0

PublishAt(s) ==
    /\ step = s
    /\ classification' = Classify(evidence, price)
    /\ publication' = ScopedPublication(evidence, price)
    /\ step' = s + 1
    /\ UNCHANGED <<evidence, price>>

RemoveDependencySource ==
    /\ step = 1
    /\ evidence' = [evidence EXCEPT !.dependencySourcePresent = FALSE]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 2
    /\ UNCHANGED price

RestoreDependencySource ==
    /\ step = 2
    /\ evidence' = [evidence EXCEPT !.dependencySourcePresent = TRUE]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 3
    /\ UNCHANGED price

SwapPolicySources ==
    /\ step = 1
    /\ evidence' = [evidence EXCEPT
        !.source = evidence.dependencySource,
        !.dependencySource = evidence.source]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 2
    /\ UNCHANGED price

RestorePolicySources ==
    /\ step = 2
    /\ evidence' = BaseEvidence(evidence.id)
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 3
    /\ UNCHANGED price

BreakSourcePair ==
    /\ step = 1
    /\ evidence' = [evidence EXCEPT !.source = "Other"]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 2
    /\ UNCHANGED price

RemoveInterval ==
    /\ step = 1
    /\ evidence' = [evidence EXCEPT !.intervalPresent = FALSE]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 2
    /\ UNCHANGED price

RecoverInterval ==
    /\ step = 2
    /\ evidence' = [evidence EXCEPT !.intervalPresent = TRUE]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 3
    /\ UNCHANGED price

RemoveSignal ==
    /\ Scenario \in {"no_targets_missing_signal", "empty_listeners_missing_signal"}
    /\ step = 1
    /\ evidence' = [evidence EXCEPT !.signalPresent = FALSE]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 2
    /\ UNCHANGED price

RecoverSignal ==
    /\ Scenario \in {"no_targets_missing_signal", "empty_listeners_missing_signal"}
    /\ step = 2
    /\ evidence' = [evidence EXCEPT !.signalPresent = TRUE]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 3
    /\ UNCHANGED price

CrossResource ==
    /\ step = 3
    /\ evidence' = [evidence EXCEPT !.resource = "lb-b"]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 4
    /\ UNCHANGED price

CrossPeriod ==
    /\ step = 4
    /\ evidence' = [evidence EXCEPT !.resource = "lb-a", !.period = 18]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 5
    /\ UNCHANGED price

RecoverIdentity ==
    /\ step = 5
    /\ evidence' = [evidence EXCEPT !.period = 17]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 6
    /\ UNCHANGED price

ReplaceEvidence ==
    /\ step = 6
    /\ evidence' = [evidence EXCEPT !.evidenceRef = 18, !.provenanceRef = 18]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 7
    /\ UNCHANGED price

DuplicateResources ==
    /\ step = 7
    /\ \E order \in {"ab", "ba"}:
        evidence' = [evidence EXCEPT
            !.evidenceRef = 17,
            !.provenanceRef = 17,
            !.viewCopies = 2,
            !.resourceOrder = order]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 8
    /\ UNCHANGED price

RecoverExactEvidence ==
    /\ step = 8
    /\ evidence' = [evidence EXCEPT !.viewCopies = 1, !.resourceOrder = "ab"]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 9
    /\ UNCHANGED price

ActivateCounterexample ==
    /\ step = 9
    /\ evidence' = [evidence EXCEPT !.count = 1]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 10
    /\ UNCHANGED price

Terminal ==
    /\ step = IF Scenario = "empty_listeners_unpriced" THEN 1
        ELSE IF Scenario \in {"dependency_recovery", "source_swap", "no_targets_missing_signal", "empty_listeners_missing_signal"} THEN 3
        ELSE IF Scenario = "bad_source_pair" THEN 2
        ELSE 10
    /\ UNCHANGED vars

Next ==
    (CASE Scenario = "empty_listeners_unpriced" -> PublishAt(0)
       [] Scenario = "dependency_recovery" ->
             PublishAt(0) \/ RemoveDependencySource \/ RestoreDependencySource
       [] Scenario = "source_swap" -> PublishAt(0) \/ SwapPolicySources \/ RestorePolicySources
       [] Scenario = "bad_source_pair" -> PublishAt(0) \/ BreakSourcePair
       [] Scenario \in {"no_targets_missing_signal", "empty_listeners_missing_signal"} ->
             PublishAt(0) \/ RemoveSignal \/ RecoverSignal
       [] Scenario \in AdverseScenarios ->
             PublishAt(0) \/ RemoveInterval \/ RecoverInterval \/ CrossResource
             \/ CrossPeriod \/ RecoverIdentity \/ ReplaceEvidence
             \/ DuplicateResources \/ RecoverExactEvidence \/ ActivateCounterexample
       [] OTHER -> FALSE)
    \/ Terminal

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ evidence.id \in IDs
    /\ evidence.count \in Int
    /\ evidence.source \in AllSources
    /\ evidence.dependencySource \in AllSources
    /\ evidence.sourcePresent \in BOOLEAN
    /\ evidence.dependencySourcePresent \in BOOLEAN
    /\ evidence.signalPresent \in BOOLEAN
    /\ evidence.period \in Int
    /\ evidence.evidenceRef \in Int
    /\ evidence.provenanceRef \in Int
    /\ evidence.viewCopies \in {1, 2}
    /\ evidence.resourceOrder \in {"ab", "ba"}
    /\ classification.kind \in {"none", "match", "unknown", "no_match"}
    /\ classification.id \in IDs \union {""}
    /\ classification.amount \in Int \union {"none"}
    /\ classification.decision \in {"not_assessed", "no_savings", "protected", "retention_blocked", "remediation_recommended"}
    /\ classification.unpricedReason \in {"none", "evidence_unknown", "missing_price", "missing_signal"}
    /\ publication.kind \in {"none", "match", "unknown", "no_match"}
    /\ publication.id \in IDs \union {""}
    /\ publication.amount \in Int \union {"none"}
    /\ publication.decision \in {"not_assessed", "no_savings", "protected", "retention_blocked", "remediation_recommended"}
    /\ publication.unpricedReason \in {"none", "evidence_unknown", "missing_price", "missing_signal"}
    /\ step \in 0..10

PolicySourcePairSafety ==
    /\ (Scenario \in {"no_targets", "empty_listeners", "dependency_recovery"}
        /\ step \in {1, 2, 3} => PolicySourcePair(evidence))
    /\ (Scenario = "source_swap" /\ step \in {1, 3} => PolicySourcePair(evidence))

MissingSignalSafety ==
    /\ (Scenario \in {"no_targets_missing_signal", "empty_listeners_missing_signal"} /\ step = 1) =>
        /\ classification.kind = "match"
        /\ publication.kind = "match"
    /\ (Scenario \in {"no_targets_missing_signal", "empty_listeners_missing_signal"} /\ step = 2) =>
        /\ ~evidence.signalPresent
        /\ classification.kind = "unknown"
        /\ classification.amount = "none"
        /\ classification.decision = "not_assessed"
        /\ classification.unpricedReason = "missing_signal"
        /\ publication.kind = "unknown"
        /\ publication.amount = "none"
        /\ publication.decision = "not_assessed"
        /\ publication.unpricedReason = "missing_signal"
    /\ (Scenario \in {"no_targets_missing_signal", "empty_listeners_missing_signal"} /\ step = 3) =>
        /\ evidence.signalPresent
        /\ classification.kind = "match"
        /\ publication.kind = "match"

DependencyRecoverySafety ==
    /\ ((Scenario = "dependency_recovery" /\ step = 1) =>
        /\ classification.kind = "match"
        /\ publication.kind = "match")
    /\ ((Scenario = "dependency_recovery" /\ step = 2) =>
        /\ ~evidence.dependencySourcePresent
        /\ classification.kind = "unknown"
        /\ classification.amount = "none"
        /\ classification.decision = "not_assessed"
        /\ publication.kind = "unknown"
        /\ publication.amount = "none"
        /\ publication.decision = "not_assessed")
    /\ ((Scenario = "dependency_recovery" /\ step = 3) =>
        /\ evidence.dependencySourcePresent
        /\ classification.kind = "match"
        /\ publication.kind = "match")

BrokenSourcePairSafety ==
    (Scenario = "bad_source_pair" /\ step = 2) =>
        /\ evidence.source = "Other"
        /\ classification.kind = "no_match"
        /\ classification.id = ""
        /\ classification.amount = "none"
        /\ publication = classification

SourceSwapSafety ==
    /\ ((Scenario = "source_swap" /\ step = 1) =>
        /\ PolicySourcePair(evidence)
        /\ classification.kind = "match")
    /\ ((Scenario = "source_swap" /\ step = 2) =>
        /\ ~PolicySourcePair(evidence)
        /\ classification.kind = "no_match"
        /\ classification.id = ""
        /\ classification.amount = "none"
        /\ publication = classification)
    /\ ((Scenario = "source_swap" /\ step = 3) =>
        /\ PolicySourcePair(evidence)
        /\ classification.kind = "match"
        /\ publication.kind = "match")

BrokenSourcePairReached ==
    Scenario = "bad_source_pair" /\ step = 2
NotReachedBrokenSourcePair == ~BrokenSourcePairReached

NoDependencyRemovalReached ==
    Scenario = "dependency_recovery" /\ step = 2
NotReachedDependencyRemoval == ~NoDependencyRemovalReached
DependencyRecoveryReached ==
    Scenario = "dependency_recovery" /\ step = 3
NotReachedDependencyRecovery == ~DependencyRecoveryReached
SourceSwapReached ==
    Scenario = "source_swap" /\ step = 2
NotReachedSourceSwap == ~SourceSwapReached
SourceRecoveryReached ==
    Scenario = "source_swap" /\ step = 3
NotReachedSourceRecovery == ~SourceRecoveryReached
NormalizedHourlyRate ==
    /\ price.quantity = 3
    /\ price.hourlyRate = 200
    /\ price.amount = 600

UnknownHasNoSavings ==
    classification.kind = "unknown" =>
        /\ classification.amount = "none"
        /\ classification.decision = "not_assessed"

NoMatchDecisionIsNotAssessed ==
    classification.kind = "no_match" =>
        classification.decision = "not_assessed"

NoMatchHasNoSubjectOrSavings ==
    classification.kind = "no_match" =>
        /\ classification.id = ""
        /\ classification.amount = "none"
        /\ classification.decision = "not_assessed"

NoMatchNeverPublished ==
    classification.kind = "no_match" => publication = classification

ScopedBlockPreservesPolicyClassification ==
    step > 0 /\ classification.kind = "match" /\ ~IdentityBound(evidence, price) =>
        publication.kind = "none"

ScopedPublicationCarriesMatch ==
    classification.kind = "match" /\ IdentityBound(evidence, price) =>
        publication = classification

UnpricedPublicationPreservesClassification ==
    classification.kind = "match" /\ ~Priced(price) =>
        publication = classification

InitialAdverseSafety ==
    (Scenario \in AdverseScenarios) /\ step = 1 =>
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ classification.amount = 200
        /\ publication.kind = "match"
        /\ publication.id = evidence.id
        /\ publication.amount = 200
        /\ publication.decision = "remediation_recommended"

MissingIntervalSafety ==
    (Scenario \in AdverseScenarios) /\ step = 2 =>
        /\ classification.kind = "unknown"
        /\ classification.id = evidence.id
        /\ classification.amount = "none"
        /\ classification.decision = "not_assessed"
        /\ publication.kind = "unknown"
        /\ publication.id = evidence.id
        /\ publication.amount = "none"
        /\ publication.decision = "not_assessed"

RecoverySafety ==
    (Scenario \in AdverseScenarios) /\ step = 3 =>
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ classification.amount = 200
        /\ publication.kind = "match"
        /\ publication.id = evidence.id
        /\ publication.amount = 200
        /\ publication.decision = "remediation_recommended"

CrossResourceSafety ==
    (Scenario \in AdverseScenarios) /\ step = 4 =>
        /\ evidence.resource = "lb-b"
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ publication = NoPublication

CrossPeriodSafety ==
    (Scenario \in AdverseScenarios) /\ step = 5 =>
        /\ evidence.resource = "lb-a"
        /\ evidence.period = 18
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ publication = NoPublication

IdentityRecoverySafety ==
    (Scenario \in AdverseScenarios) /\ step = 6 =>
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ classification.amount = 200
        /\ publication.kind = "match"
        /\ publication.id = evidence.id
        /\ publication.amount = 200
        /\ publication.decision = "remediation_recommended"

ReplacementSafety ==
    (Scenario \in AdverseScenarios) /\ step = 7 =>
        /\ evidence.period = 17
        /\ evidence.evidenceRef = 18
        /\ evidence.provenanceRef = 18
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ publication = NoPublication

DuplicateSafety ==
    (Scenario \in AdverseScenarios) /\ step = 8 =>
        /\ evidence.viewCopies = 2
        /\ evidence.resourceOrder \in {"ab", "ba"}
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ publication = NoPublication

ExactRecoverySafety ==
    (Scenario \in AdverseScenarios) /\ step = 9 =>
        /\ evidence.viewCopies = 1
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ classification.amount = 200
        /\ publication.kind = "match"
        /\ publication.amount = 200
        /\ publication.decision = "remediation_recommended"

AdverseSafety ==
    InitialAdverseSafety /\ MissingIntervalSafety /\ RecoverySafety
    /\ CrossResourceSafety /\ CrossPeriodSafety /\ IdentityRecoverySafety
    /\ ReplacementSafety /\ DuplicateSafety /\ ExactRecoverySafety

HappyEmptyListenersReached ==
    /\ Scenario = "empty_listeners_unpriced"
    /\ step = 1
    /\ classification.kind = "match"
    /\ classification.id = EmptyListeners
    /\ classification.amount = "none"
    /\ classification.decision = "not_assessed"
    /\ classification.unpricedReason = "missing_price"
    /\ publication.kind = "match"
    /\ publication.id = EmptyListeners
    /\ publication.amount = "none"
    /\ publication.decision = "not_assessed"
    /\ publication.unpricedReason = "missing_price"
NotReachedHappyEmptyListeners == ~HappyEmptyListenersReached

CrossResourceReached ==
    /\ step = 4
    /\ evidence.resource = "lb-b"
    /\ classification.kind = "match"
    /\ publication = NoPublication
NotReachedCrossResource == ~CrossResourceReached

CrossPeriodReached ==
    /\ step = 5
    /\ evidence.period = 18
    /\ classification.kind = "match"
    /\ publication = NoPublication
NotReachedCrossPeriod == ~CrossPeriodReached

ReplacementReached ==
    /\ step = 7
    /\ evidence.period = 17
    /\ evidence.evidenceRef = 18
    /\ evidence.provenanceRef = 18
    /\ classification.kind = "match"
    /\ publication = NoPublication
NotReachedReplacement == ~ReplacementReached

DuplicateReached ==
    /\ step = 8
    /\ evidence.viewCopies = 2
    /\ evidence.resourceOrder \in {"ab", "ba"}
    /\ classification.kind = "match"
    /\ publication = NoPublication
NotReachedDuplicate == ~DuplicateReached

AdverseReached ==
    /\ step = 10
    /\ classification.kind = "no_match"
    /\ classification.id = ""
    /\ classification.amount = "none"
    /\ classification.decision = "not_assessed"
    /\ publication.kind = "no_match"
    /\ publication.id = ""
    /\ publication.amount = "none"
    /\ publication.decision = "not_assessed"

AdverseNoTargetsReached == Scenario = "no_targets" /\ AdverseReached
NotReachedAdverseNoTargets == ~AdverseNoTargetsReached
AdverseEmptyListenersReached == Scenario = "empty_listeners" /\ AdverseReached
NotReachedAdverseEmptyListeners == ~AdverseEmptyListenersReached
NoTargetsMissingSignalReached == Scenario = "no_targets_missing_signal" /\ step = 2
NotReachedNoTargetsMissingSignal == ~NoTargetsMissingSignalReached
EmptyListenersMissingSignalReached == Scenario = "empty_listeners_missing_signal" /\ step = 2
NotReachedEmptyListenersMissingSignal == ~EmptyListenersMissingSignalReached
====
