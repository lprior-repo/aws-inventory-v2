---- MODULE AiwBalancing01 ----
EXTENDS Integers

CONSTANT Scenario

NoTargets == "balancing.lb_no_targets"
EmptyListeners == "balancing.empty_listener_set"
IDs == {NoTargets, EmptyListeners}
NoAmount == -1
\* Time is modelled in seconds: the millisecond values (2592000000, 86400000)
\* exceed TLC's integer range. Scaling by 1000 preserves every comparison,
\* difference and modulus used by IntervalFault.
LOOKBACK_SECS == 2592000
DAY_SECS == 86400
InitialClassification == [
    kind |-> "none", id |-> "", amount |-> NoAmount,
    decision |-> "not_assessed", unpricedReason |-> "none"
]
Scenarios == {
    "no_targets", "empty_listeners", "empty_listeners_unpriced",
    "excluded_failover", "excluded_warm_target", "excluded_health_check_listener",
    "excluded_shared_listener", "excluded_no_targets_unpriced", "invalid_exclusion", "short_interval",
    "dependency_recovery", "source_swap", "bad_source_pair",
    "no_targets_missing_signal", "empty_listeners_missing_signal", "no_targets_missing_count",
    "rate_as_total"
}
AdverseScenarios == {"no_targets", "empty_listeners"}
NoTargetsScenarios == {"no_targets", "bad_source_pair", "no_targets_missing_signal", "no_targets_missing_count", "excluded_failover", "excluded_warm_target", "excluded_no_targets_unpriced", "invalid_exclusion"}

ScenarioRole ==
    IF Scenario = "excluded_failover" THEN "failover"
    ELSE IF Scenario = "excluded_warm_target" THEN "warm_target"
    ELSE IF Scenario = "excluded_health_check_listener" THEN "health_check_listener"
    ELSE IF Scenario = "excluded_shared_listener" THEN "shared_listener"
    ELSE IF Scenario = "excluded_no_targets_unpriced" THEN "failover"
    ELSE IF Scenario = "invalid_exclusion" THEN "shared_listener"
    ELSE "applicable"
NoPublication == [
    kind |-> "none", id |-> "", amount |-> NoAmount,
    decision |-> "not_assessed", unpricedReason |-> "none"
]

VARIABLES evidence, price, classification, publication, step
vars == <<evidence, price, classification, publication, step>>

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
    intervalComplete |-> TRUE,
    intervalStart |-> 0,
    intervalEnd |-> LOOKBACK_SECS,
    scopeComplete |-> TRUE,
    registeredTargetsPresent |-> TRUE,
    signalPresent |-> TRUE,
    signalUnit |-> ExpectedUnit(id),
    count |-> 0,
    roleEvidence |-> "applicable"
]

RequiredEvidence(e) ==
    /\ e.sourcePresent
    /\ e.dependencySourcePresent
    /\ e.provenancePresent

IntervalFault(e) ==
    IF ~e.intervalPresent THEN "missing_interval"
    ELSE IF ~e.intervalComplete THEN "incomplete_interval"
    ELSE IF e.intervalStart < 0 \/ e.intervalEnd <= e.intervalStart THEN "invalid_interval"
    ELSE IF e.intervalEnd - e.intervalStart < LOOKBACK_SECS THEN "insufficient_lookback"
    ELSE IF (e.intervalEnd - e.intervalStart # LOOKBACK_SECS) \/ (e.intervalStart % DAY_SECS # 0) THEN "invalid_interval"
    ELSE "none"

Eligible(e) ==
    /\ e.signalPresent
    /\ e.signalUnit = ExpectedUnit(e.id)

Priced(p) == p.present /\ p.bound

PublishedAmount(p) == IF Scenario = "rate_as_total" THEN p.hourlyRate ELSE p.amount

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

ValidRole(e) ==
    \/ e.roleEvidence = "applicable"
    \/ (e.id = NoTargets /\ e.roleEvidence \in {"failover", "warm_target"})
    \/ (e.id = EmptyListeners /\ e.roleEvidence \in {"health_check_listener", "shared_listener"})

DecisionFor(e, p) ==
    IF e.roleEvidence = "failover" THEN "excluded_failover"
    ELSE IF e.roleEvidence = "warm_target" THEN "excluded_warm_target"
    ELSE IF e.roleEvidence = "health_check_listener" THEN "excluded_health_check_listener"
    ELSE IF e.roleEvidence = "shared_listener" THEN "excluded_shared_listener"
    ELSE IF ~Priced(p) THEN "not_assessed"
    ELSE IF p.amount = 0 THEN "no_savings"
    ELSE "remediation_recommended"

Classify(e, p) ==
    IF ~RequiredEvidence(e) THEN [
        kind |-> "unknown", id |-> e.id, amount |-> NoAmount,
        decision |-> "not_assessed", unpricedReason |-> "evidence_unknown"
    ] ELSE IF IntervalFault(e) # "none" THEN [
        kind |-> "unknown", id |-> e.id, amount |-> NoAmount,
        decision |-> "not_assessed", unpricedReason |-> IntervalFault(e)
    ] ELSE IF ~e.scopeComplete THEN [
        kind |-> "unknown", id |-> e.id, amount |-> NoAmount,
        decision |-> "not_assessed", unpricedReason |-> "incomplete_scope"
    ] ELSE IF ~e.signalPresent THEN [
        kind |-> "unknown", id |-> e.id, amount |-> NoAmount,
        decision |-> "not_assessed", unpricedReason |-> "missing_signal"
    ] ELSE IF ~ValidRole(e) THEN [
        kind |-> "unknown", id |-> e.id, amount |-> NoAmount,
        decision |-> "not_assessed", unpricedReason |-> "invalid_exclusion"
    ] ELSE IF ~Eligible(e) \/ ~PolicySourcePair(e) \/ e.count # 0 THEN [
        kind |-> "no_match", id |-> "", amount |-> NoAmount,
        decision |-> "not_assessed", unpricedReason |-> "none"
    ] ELSE [
        kind |-> "match",
        id |-> e.id,
        amount |-> IF Priced(p) THEN PublishedAmount(p) ELSE NoAmount,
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
    /\ evidence = [BaseEvidence(
        IF Scenario \in NoTargetsScenarios THEN NoTargets ELSE EmptyListeners)
        EXCEPT !.roleEvidence = ScenarioRole]
    /\ price = [present |-> Scenario \notin {"empty_listeners_unpriced", "excluded_no_targets_unpriced"}, bound |-> TRUE,
        subject |-> 41, resource |-> "lb-a", period |-> 17, evidenceRef |-> 17,
        provenanceRef |-> 17, quantity |-> 3, hourlyRate |-> 200, amount |-> 600]
    /\ classification = InitialClassification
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

ShortenInterval ==
    /\ Scenario = "short_interval"
    /\ step = 1
    /\ evidence' = [evidence EXCEPT !.intervalEnd = 1]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 2
    /\ UNCHANGED price

RemoveTargetCount ==
    /\ Scenario = "no_targets_missing_count"
    /\ step = 1
    /\ evidence' = [evidence EXCEPT
        !.registeredTargetsPresent = FALSE,
        !.scopeComplete = FALSE,
        !.signalPresent = FALSE]
    /\ classification' = Classify(evidence', price)
    /\ publication' = ScopedPublication(evidence', price)
    /\ step' = 2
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
    /\ step = IF Scenario \in {"empty_listeners_unpriced", "excluded_failover", "excluded_warm_target", "excluded_health_check_listener", "excluded_shared_listener", "excluded_no_targets_unpriced", "invalid_exclusion", "rate_as_total"} THEN 1
        ELSE IF Scenario = "short_interval" THEN 2
        ELSE IF Scenario = "no_targets_missing_count" THEN 2
        ELSE IF Scenario \in {"dependency_recovery", "source_swap", "no_targets_missing_signal", "empty_listeners_missing_signal"} THEN 3
        ELSE IF Scenario = "bad_source_pair" THEN 2
        ELSE 10
    /\ UNCHANGED vars

Next ==
    (CASE Scenario \in {"empty_listeners_unpriced", "excluded_failover", "excluded_warm_target", "excluded_health_check_listener", "excluded_shared_listener", "excluded_no_targets_unpriced", "invalid_exclusion", "rate_as_total"} -> PublishAt(0)
       [] Scenario = "dependency_recovery" ->
             PublishAt(0) \/ RemoveDependencySource \/ RestoreDependencySource
       [] Scenario = "source_swap" -> PublishAt(0) \/ SwapPolicySources \/ RestorePolicySources
       [] Scenario = "bad_source_pair" -> PublishAt(0) \/ BreakSourcePair
       [] Scenario = "short_interval" -> PublishAt(0) \/ ShortenInterval
       [] Scenario = "no_targets_missing_count" -> PublishAt(0) \/ RemoveTargetCount
       [] Scenario \in {"no_targets_missing_signal", "empty_listeners_missing_signal"} ->
             PublishAt(0) \/ RemoveSignal \/ RecoverSignal
       [] Scenario \in AdverseScenarios ->
             PublishAt(0) \/ RemoveInterval \/ RecoverInterval \/ CrossResource
             \/ CrossPeriod \/ RecoverIdentity \/ ReplaceEvidence
             \/ DuplicateResources \/ RecoverExactEvidence \/ ActivateCounterexample
       [] OTHER -> FALSE)
    \/ Terminal

Spec == Init /\ [][Next]_vars

ExpectedExclusion ==
    IF Scenario = "excluded_failover" THEN "excluded_failover"
    ELSE IF Scenario = "excluded_warm_target" THEN "excluded_warm_target"
    ELSE IF Scenario = "excluded_health_check_listener" THEN "excluded_health_check_listener"
    ELSE "excluded_shared_listener"

RoleExclusionSafety ==
    (Scenario \in {"excluded_failover", "excluded_warm_target", "excluded_health_check_listener", "excluded_shared_listener"} /\ step = 1) =>
        /\ classification.kind = "match"
        /\ classification.decision = ExpectedExclusion
        /\ classification.unpricedReason = "none"
        /\ classification.amount = 600
        /\ publication = classification

ExcludedWithoutPriceSafety ==
    (Scenario = "excluded_no_targets_unpriced" /\ step = 1) =>
        /\ evidence.roleEvidence = "failover"
        /\ classification.kind = "match"
        /\ classification.amount = NoAmount
        /\ classification.decision = "excluded_failover"
        /\ classification.unpricedReason = "missing_price"
        /\ publication = classification

InvalidExclusionSafety ==
    (Scenario = "invalid_exclusion" /\ step = 1) =>
        /\ evidence.roleEvidence = "shared_listener"
        /\ classification.kind = "unknown"
        /\ classification.amount = NoAmount
        /\ classification.decision = "not_assessed"
        /\ classification.unpricedReason = "invalid_exclusion"
        /\ publication = classification

TypeOK ==
    /\ evidence.id \in IDs
    /\ evidence.count \in Int
    /\ evidence.source \in AllSources
    /\ evidence.dependencySource \in AllSources
    /\ evidence.sourcePresent \in BOOLEAN
    /\ evidence.roleEvidence \in {"applicable", "failover", "warm_target", "health_check_listener", "shared_listener", "unknown"}
    /\ evidence.dependencySourcePresent \in BOOLEAN
    /\ evidence.registeredTargetsPresent \in BOOLEAN
    /\ evidence.signalPresent \in BOOLEAN
    /\ evidence.intervalPresent \in BOOLEAN
    /\ evidence.intervalComplete \in BOOLEAN
    /\ evidence.intervalStart \in Int
    /\ evidence.intervalEnd \in Int
    /\ evidence.period \in Int
    /\ evidence.evidenceRef \in Int
    /\ evidence.provenanceRef \in Int
    /\ evidence.viewCopies \in {1, 2}
    /\ evidence.resourceOrder \in {"ab", "ba"}
    /\ classification.kind \in {"none", "match", "unknown", "no_match"}
    /\ classification.id \in IDs \union {""}
    /\ (classification.amount = NoAmount \/ classification.amount >= 0)
    /\ classification.decision \in {"not_assessed", "no_savings", "excluded_failover", "excluded_warm_target", "excluded_health_check_listener", "excluded_shared_listener", "remediation_recommended"}
    /\ classification.unpricedReason \in {"none", "evidence_unknown", "missing_price", "missing_signal", "missing_interval", "incomplete_interval", "invalid_interval", "insufficient_lookback", "incomplete_scope", "invalid_exclusion"}
    /\ publication.kind \in {"none", "match", "unknown", "no_match"}
    /\ publication.id \in IDs \union {""}
    /\ (publication.amount = NoAmount \/ publication.amount >= 0)
    /\ publication.decision \in {"not_assessed", "no_savings", "excluded_failover", "excluded_warm_target", "excluded_health_check_listener", "excluded_shared_listener", "remediation_recommended"}
    /\ publication.unpricedReason \in {"none", "evidence_unknown", "missing_price", "missing_signal", "missing_interval", "incomplete_interval", "invalid_interval", "insufficient_lookback", "incomplete_scope", "invalid_exclusion"}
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
        /\ classification.amount = NoAmount
        /\ classification.decision = "not_assessed"
        /\ classification.unpricedReason = "missing_signal"
        /\ publication.kind = "unknown"
        /\ publication.amount = NoAmount
        /\ publication.decision = "not_assessed"
        /\ publication.unpricedReason = "missing_signal"
    /\ (Scenario \in {"no_targets_missing_signal", "empty_listeners_missing_signal"} /\ step = 3) =>
        /\ evidence.signalPresent
        /\ classification.kind = "match"
        /\ publication.kind = "match"
    /\ (Scenario = "no_targets_missing_count" /\ step = 1) =>
        /\ classification.kind = "match"
        /\ publication.kind = "match"
    /\ (Scenario = "no_targets_missing_count" /\ step = 2) =>
        /\ ~evidence.scopeComplete
        /\ ~evidence.registeredTargetsPresent
        /\ ~evidence.signalPresent
        /\ classification.kind = "unknown"
        /\ classification.amount = NoAmount
        /\ classification.unpricedReason = "incomplete_scope"
        /\ publication = classification

DependencyRecoverySafety ==
    /\ ((Scenario = "dependency_recovery" /\ step = 1) =>
        /\ classification.kind = "match"
        /\ publication.kind = "match")
    /\ ((Scenario = "dependency_recovery" /\ step = 2) =>
        /\ ~evidence.dependencySourcePresent
        /\ classification.kind = "unknown"
        /\ classification.amount = NoAmount
        /\ classification.decision = "not_assessed"
        /\ publication.kind = "unknown"
        /\ publication.amount = NoAmount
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
        /\ classification.amount = NoAmount
        /\ publication = classification

SourceSwapSafety ==
    /\ ((Scenario = "source_swap" /\ step = 1) =>
        /\ PolicySourcePair(evidence)
        /\ classification.kind = "match")
    /\ ((Scenario = "source_swap" /\ step = 2) =>
        /\ ~PolicySourcePair(evidence)
        /\ classification.kind = "no_match"
        /\ classification.id = ""
        /\ classification.amount = NoAmount
        /\ publication = classification)
    /\ ((Scenario = "source_swap" /\ step = 3) =>
        /\ PolicySourcePair(evidence)
        /\ classification.kind = "match"
        /\ publication.kind = "match")

CompleteAdverseNoTargets ==
    /\ evidence.id = NoTargets
    /\ IntervalFault(evidence) = "none"
    /\ RequiredEvidence(evidence)
    /\ Eligible(evidence)
    /\ PolicySourcePair(evidence)
    /\ evidence.count = 0
    /\ IdentityBound(evidence, price)
    /\ Priced(price)
    /\ classification.kind = "match"
    /\ classification.id = NoTargets
    /\ classification.amount = 600
    /\ classification.decision = "remediation_recommended"
    /\ publication.kind = "match"
    /\ publication.id = NoTargets
    /\ publication.amount = 600
    /\ publication.decision = "remediation_recommended"
NotReachedAdverseNoTargets == ~(Scenario = "no_targets" /\ step = 1 /\ CompleteAdverseNoTargets)
CompleteAdverseNoTargetsSafety == (Scenario = "no_targets" /\ step = 1) => CompleteAdverseNoTargets

CompleteAdverseEmptyListeners ==
    /\ evidence.id = EmptyListeners
    /\ IntervalFault(evidence) = "none"
    /\ RequiredEvidence(evidence)
    /\ Eligible(evidence)
    /\ PolicySourcePair(evidence)
    /\ evidence.count = 0
    /\ IdentityBound(evidence, price)
    /\ Priced(price)
    /\ classification.kind = "match"
    /\ classification.id = EmptyListeners
    /\ classification.amount = 600
    /\ classification.decision = "remediation_recommended"
    /\ publication.kind = "match"
    /\ publication.id = EmptyListeners
    /\ publication.amount = 600
    /\ publication.decision = "remediation_recommended"
NotReachedAdverseEmptyListeners == ~(Scenario = "empty_listeners" /\ step = 1 /\ CompleteAdverseEmptyListeners)
CompleteAdverseEmptyListenersSafety == (Scenario = "empty_listeners" /\ step = 1) => CompleteAdverseEmptyListeners

CompleteHappyEmptyListeners ==
    /\ evidence.id = EmptyListeners
    /\ IntervalFault(evidence) = "none"
    /\ RequiredEvidence(evidence)
    /\ Eligible(evidence)
    /\ PolicySourcePair(evidence)
    /\ evidence.count = 0
    /\ ~Priced(price)
    /\ classification.kind = "match"
    /\ classification.id = EmptyListeners
    /\ classification.amount = NoAmount
    /\ classification.unpricedReason = "missing_price"
    /\ classification.decision = "not_assessed"
    /\ publication = classification
NotReachedHappyEmptyListeners == ~(Scenario = "empty_listeners_unpriced" /\ step = 1 /\ CompleteHappyEmptyListeners)
CompleteHappyEmptyListenersSafety == (Scenario = "empty_listeners_unpriced" /\ step = 1) => CompleteHappyEmptyListeners
EmptyListenersUnpricedSafety ==
    (Scenario = "empty_listeners_unpriced" /\ step = 1) => CompleteHappyEmptyListeners

CompleteCrossResource ==
    /\ evidence.id = NoTargets
    /\ evidence.resource = "lb-b"
    /\ evidence.period = 17
    /\ evidence.evidenceRef = 17
    /\ evidence.provenanceRef = 17
    /\ classification.kind = "match"
    /\ classification.id = NoTargets
    /\ classification.amount = 600
    /\ publication = NoPublication
NotReachedCrossResource == ~(Scenario = "no_targets" /\ step = 4 /\ CompleteCrossResource)
CompleteCrossResourceSafety == (Scenario = "no_targets" /\ step = 4) => CompleteCrossResource

CompleteCrossPeriod ==
    /\ evidence.id = NoTargets
    /\ evidence.resource = "lb-a"
    /\ evidence.period = 18
    /\ evidence.evidenceRef = 17
    /\ evidence.provenanceRef = 17
    /\ classification.kind = "match"
    /\ classification.id = NoTargets
    /\ classification.amount = 600
    /\ publication = NoPublication
NotReachedCrossPeriod == ~(Scenario = "no_targets" /\ step = 5 /\ CompleteCrossPeriod)
CompleteCrossPeriodSafety == (Scenario = "no_targets" /\ step = 5) => CompleteCrossPeriod

CompleteReplacement ==
    /\ evidence.id = NoTargets
    /\ evidence.period = 17
    /\ evidence.evidenceRef = 18
    /\ evidence.provenanceRef = 18
    /\ classification.kind = "match"
    /\ classification.id = NoTargets
    /\ classification.amount = 600
    /\ publication = NoPublication
NotReachedReplacement == ~(Scenario = "no_targets" /\ step = 7 /\ CompleteReplacement)
CompleteReplacementSafety == (Scenario = "no_targets" /\ step = 7) => CompleteReplacement

CompleteDuplicate ==
    /\ evidence.id = NoTargets
    /\ evidence.viewCopies = 2
    /\ evidence.resourceOrder \in {"ab", "ba"}
    /\ classification.kind = "match"
    /\ classification.id = NoTargets
    /\ classification.amount = 600
    /\ publication = NoPublication
NotReachedDuplicate == ~(Scenario = "no_targets" /\ step = 8 /\ CompleteDuplicate)
CompleteDuplicateSafety == (Scenario = "no_targets" /\ step = 8) => CompleteDuplicate

CompleteDependencyRemoval ==
    /\ ~evidence.dependencySourcePresent
    /\ classification.kind = "unknown"
    /\ classification.id = evidence.id
    /\ classification.amount = NoAmount
    /\ classification.decision = "not_assessed"
    /\ classification.unpricedReason = "evidence_unknown"
    /\ publication = classification
NotReachedDependencyRemoval == ~(Scenario = "dependency_recovery" /\ step = 2 /\ CompleteDependencyRemoval)
CompleteDependencyRemovalSafety == (Scenario = "dependency_recovery" /\ step = 2) => CompleteDependencyRemoval

CompleteDependencyRecovery ==
    /\ evidence.dependencySourcePresent
    /\ classification.kind = "match"
    /\ classification.id = evidence.id
    /\ classification.amount = 600
    /\ classification.decision = "remediation_recommended"
    /\ publication = classification
NotReachedDependencyRecovery == ~(Scenario = "dependency_recovery" /\ step = 3 /\ CompleteDependencyRecovery)
CompleteDependencyRecoverySafety == (Scenario = "dependency_recovery" /\ step = 3) => CompleteDependencyRecovery

CompleteSourceSwap ==
    /\ ~PolicySourcePair(evidence)
    /\ classification.kind = "no_match"
    /\ classification.id = ""
    /\ classification.amount = NoAmount
    /\ publication = classification
NotReachedSourceSwap == ~(Scenario = "source_swap" /\ step = 2 /\ CompleteSourceSwap)
CompleteSourceSwapSafety == (Scenario = "source_swap" /\ step = 2) => CompleteSourceSwap

CompleteSourceRecovery ==
    /\ PolicySourcePair(evidence)
    /\ classification.kind = "match"
    /\ classification.id = evidence.id
    /\ classification.amount = 600
    /\ classification.decision = "remediation_recommended"
    /\ publication = classification
NotReachedSourceRecovery == ~(Scenario = "source_swap" /\ step = 3 /\ CompleteSourceRecovery)
CompleteSourceRecoverySafety == (Scenario = "source_swap" /\ step = 3) => CompleteSourceRecovery

CompleteBrokenSourcePair ==
    /\ evidence.id = NoTargets
    /\ evidence.source = "Other"
    /\ classification.kind = "no_match"
    /\ classification.id = ""
    /\ classification.amount = NoAmount
    /\ classification.decision = "not_assessed"
    /\ publication = classification
NotReachedBrokenSourcePair == ~(Scenario = "bad_source_pair" /\ step = 2 /\ CompleteBrokenSourcePair)
CompleteBrokenSourcePairSafety == (Scenario = "bad_source_pair" /\ step = 2) => CompleteBrokenSourcePair

CompleteNoTargetsMissingSignal ==
    /\ evidence.id = NoTargets
    /\ ~evidence.signalPresent
    /\ RequiredEvidence(evidence)
    /\ classification.kind = "unknown"
    /\ classification.id = NoTargets
    /\ classification.amount = NoAmount
    /\ classification.decision = "not_assessed"
    /\ classification.unpricedReason = "missing_signal"
    /\ publication = classification
NotReachedNoTargetsMissingSignal == ~(Scenario = "no_targets_missing_signal" /\ step = 2 /\ CompleteNoTargetsMissingSignal)
CompleteNoTargetsMissingSignalSafety == (Scenario = "no_targets_missing_signal" /\ step = 2) => CompleteNoTargetsMissingSignal

CompleteEmptyListenersMissingSignal ==
    /\ evidence.id = EmptyListeners
    /\ ~evidence.signalPresent
    /\ RequiredEvidence(evidence)
    /\ classification.kind = "unknown"
    /\ classification.id = EmptyListeners
    /\ classification.amount = NoAmount
    /\ classification.decision = "not_assessed"
    /\ classification.unpricedReason = "missing_signal"
    /\ publication = classification
NotReachedEmptyListenersMissingSignal == ~(Scenario = "empty_listeners_missing_signal" /\ step = 2 /\ CompleteEmptyListenersMissingSignal)
CompleteEmptyListenersMissingSignalSafety == (Scenario = "empty_listeners_missing_signal" /\ step = 2) => CompleteEmptyListenersMissingSignal

CompleteShortInterval ==
    /\ Scenario = "short_interval"
    /\ step = 2
    /\ evidence.id = EmptyListeners
    /\ evidence.intervalPresent
    /\ evidence.intervalComplete
    /\ evidence.intervalStart = 0
    /\ evidence.intervalEnd = 1
    /\ IntervalFault(evidence) = "insufficient_lookback"
    /\ classification.kind = "unknown"
    /\ classification.id = EmptyListeners
    /\ classification.amount = NoAmount
    /\ classification.decision = "not_assessed"
    /\ classification.unpricedReason = "insufficient_lookback"
    /\ publication = classification
NotReachedShortInterval == ~(Scenario = "short_interval" /\ step = 2 /\ CompleteShortInterval)
CompleteShortIntervalSafety == (Scenario = "short_interval" /\ step = 2) => CompleteShortInterval
CompleteMissingTargetCount ==
    /\ Scenario = "no_targets_missing_count"
    /\ evidence.id = NoTargets
    /\ ~evidence.scopeComplete
    /\ ~evidence.registeredTargetsPresent
    /\ ~evidence.signalPresent
    /\ classification.kind = "unknown"
    /\ classification.id = NoTargets
    /\ classification.amount = NoAmount
    /\ classification.decision = "not_assessed"
    /\ classification.unpricedReason = "incomplete_scope"
    /\ publication = classification
NotReachedMissingTargetCount == ~(Scenario = "no_targets_missing_count" /\ step = 2 /\ CompleteMissingTargetCount)
CompleteMissingTargetCountSafety == (Scenario = "no_targets_missing_count" /\ step = 2) => CompleteMissingTargetCount

CompleteShortIntervalScenarioSafety == Scenario = "short_interval" => evidence.id = EmptyListeners
SuccessfulMatchRequiresValidInterval ==
    classification.kind = "match" => IntervalFault(evidence) = "none"

NormalizedHourlyRate ==
    /\ price.quantity = 3
    /\ price.hourlyRate = 200
    /\ price.amount = 600

PublishedAmountIsBilledTotal ==
    publication.kind = "match" /\ Priced(price) =>
        /\ price.amount = price.quantity * price.hourlyRate
        /\ publication.amount = price.amount

UnknownHasNoSavings ==
    classification.kind = "unknown" =>
        /\ classification.amount = NoAmount
        /\ classification.decision = "not_assessed"

NoMatchDecisionIsNotAssessed ==
    classification.kind = "no_match" =>
        classification.decision = "not_assessed"

NoMatchHasNoSubjectOrSavings ==
    classification.kind = "no_match" =>
        /\ classification.id = ""
        /\ classification.amount = NoAmount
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
        /\ classification.amount = 600
        /\ publication.kind = "match"
        /\ publication.id = evidence.id
        /\ publication.amount = 600
        /\ publication.decision = "remediation_recommended"

MissingIntervalSafety ==
    (Scenario \in AdverseScenarios) /\ step = 2 =>
        /\ classification.kind = "unknown"
        /\ classification.id = evidence.id
        /\ classification.amount = NoAmount
        /\ classification.decision = "not_assessed"
        /\ publication.kind = "unknown"
        /\ publication.id = evidence.id
        /\ publication.amount = NoAmount
        /\ publication.decision = "not_assessed"

RecoverySafety ==
    (Scenario \in AdverseScenarios) /\ step = 3 =>
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ classification.amount = 600
        /\ publication.kind = "match"
        /\ publication.id = evidence.id
        /\ publication.amount = 600
        /\ publication.decision = "remediation_recommended"

IdentityRecoverySafety ==
    (Scenario \in AdverseScenarios) /\ step = 6 =>
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ classification.amount = 600
        /\ publication.kind = "match"
        /\ publication.id = evidence.id
        /\ publication.amount = 600
        /\ publication.decision = "remediation_recommended"

ExactRecoverySafety ==
    (Scenario \in AdverseScenarios) /\ step = 9 =>
        /\ evidence.viewCopies = 1
        /\ classification.kind = "match"
        /\ classification.id = evidence.id
        /\ classification.amount = 600
        /\ publication.kind = "match"
        /\ publication.amount = 600
        /\ publication.decision = "remediation_recommended"

AdverseSafety ==
    InitialAdverseSafety /\ MissingIntervalSafety /\ RecoverySafety
    /\ IdentityRecoverySafety /\ ExactRecoverySafety

====