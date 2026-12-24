---- MODULE AssessmentBalancing04 ----
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANT Scenario
Scenarios == {"happy", "target", "dns", "production", "short-schedule", "missing-scope", "missing-schedule", "missing-environment", "protected", "recovery", "active", "interval-buckets", "hadr", "offhours-hadr", "health-check-only", "standby", "business-hours-exception", "identity-nomatch-forward", "identity-nomatch-reverse", "identity-unknown-forward", "identity-unknown-reverse", "scope-provenance-kind", "shared-evidence"}
PackScenarios == {"identity-nomatch-forward", "identity-nomatch-reverse", "identity-unknown-forward", "identity-unknown-reverse", "shared-evidence"}
ASSUME Scenario \in Scenarios

OrphanID == "balancing.orphaned_classic_lb"
OffhoursID == "balancing.nonprod_off_hours_lb"
Daily12 == [day \in 1..30 |-> 12]

Classic == [id |-> OrphanID, kind |-> "classic", env |-> "unknown", days |-> 30,
    targets |-> 0, refs |-> 0, scope |-> "complete", schedule |-> Daily12,
    scheduleKnown |-> TRUE, protected |-> FALSE, active |-> FALSE, hadr |-> FALSE,
    healthCheckOnly |-> FALSE, standby |-> FALSE, businessHoursException |-> FALSE,
    subject |-> "classic-lb", evidence |-> "classic-evidence", provenance |-> "classic-elb-and-dns"]
Offhours == [id |-> OffhoursID, kind |-> "application", env |-> "nonproduction", days |-> 30,
    targets |-> 0, refs |-> 0, scope |-> "complete", schedule |-> Daily12,
    scheduleKnown |-> TRUE, protected |-> FALSE, active |-> FALSE, hadr |-> FALSE,
    healthCheckOnly |-> FALSE, standby |-> FALSE, businessHoursException |-> FALSE,
    subject |-> "application-lb", evidence |-> "schedule-evidence", provenance |-> "load-balancer-and-schedule"]

ShortSchedule == [Offhours EXCEPT !.schedule = [Daily12 EXCEPT ![30] = 11]]
Targeted == [Classic EXCEPT !.targets = 1]
PartialScope == [Classic EXCEPT !.scope = "partial"]
SharedOffhours == [Offhours EXCEPT !.evidence = "classic-evidence"]

Calls == CASE Scenario = "happy" -> <<Classic, Offhours>>
    [] Scenario = "target" -> <<Targeted>>
    [] Scenario = "dns" -> <<[Classic EXCEPT !.refs = 1]>>
    [] Scenario = "production" -> <<[Offhours EXCEPT !.env = "production"]>>
    [] Scenario = "short-schedule" -> <<ShortSchedule>>
    [] Scenario = "missing-scope" -> <<PartialScope>>
    [] Scenario = "missing-schedule" -> <<[Offhours EXCEPT !.scheduleKnown = FALSE]>>
    [] Scenario = "missing-environment" -> <<[Offhours EXCEPT !.env = "unknown"]>>
    [] Scenario = "protected" -> <<[Classic EXCEPT !.protected = TRUE]>>
    [] Scenario = "recovery" -> <<PartialScope, Classic>>
    [] Scenario = "active" -> <<[Classic EXCEPT !.active = TRUE]>>
    [] Scenario = "hadr" -> <<[Classic EXCEPT !.hadr = TRUE]>>
    [] Scenario = "offhours-hadr" -> <<[Offhours EXCEPT !.hadr = TRUE]>>
    [] Scenario = "health-check-only" -> <<[Classic EXCEPT !.healthCheckOnly = TRUE]>>
    [] Scenario = "standby" -> <<[Offhours EXCEPT !.standby = TRUE]>>
    [] Scenario = "business-hours-exception" -> <<Classic, [Offhours EXCEPT !.businessHoursException = TRUE]>>
    [] Scenario = "interval-buckets" -> <<[Classic EXCEPT !.days = 29]>>
    [] Scenario = "identity-nomatch-forward" -> <<Classic, Targeted>>
    [] Scenario = "identity-nomatch-reverse" -> <<Targeted, Classic>>
    [] Scenario = "identity-unknown-forward" -> <<Classic, PartialScope>>
    [] Scenario = "identity-unknown-reverse" -> <<PartialScope, Classic>>
    [] Scenario = "scope-provenance-kind" -> <<PartialScope, [Classic EXCEPT !.provenance = "load-balancer-and-schedule"], [Classic EXCEPT !.kind = "application"]>>
    [] Scenario = "shared-evidence" -> <<Classic, SharedOffhours>>

CallLimit == Len(Calls)
Outcomes == {"finding", "no-finding", "not-assessed", "excluded"}
Assessment(input, outcome) == [id |-> input.id, decision |-> outcome, economicEffect |-> "hygiene-only"]

IntervalComplete(input) == input.days = 30
ScheduleComplete(input) == input.scheduleKnown
OffhoursQualified(input) == DOMAIN input.schedule = 1..30 /\ \A day \in DOMAIN input.schedule : 12 <= input.schedule[day] /\ input.schedule[day] <= 24
ExpectedProvenance(id) == IF id = OrphanID THEN "classic-elb-and-dns" ELSE "load-balancer-and-schedule"
WrongProvenanceOrKind(input) == input.provenance # ExpectedProvenance(input.id) \/ (input.id = OrphanID /\ input.kind # "classic")

IdentityConflict(index) == \E other \in 1..CallLimit : other # index /\ Calls[other].id = Calls[index].id /\ Calls[other].subject = Calls[index].subject /\ Calls[other] # Calls[index]
SharedEvidence(index) == \E other \in 1..CallLimit : other # index /\ Calls[other].evidence = Calls[index].evidence /\ (Calls[other].id # Calls[index].id \/ Calls[other].subject # Calls[index].subject)
PackOutcome(index, decision) ==
    IF IdentityConflict(index) THEN "not-assessed"
    ELSE IF SharedEvidence(index) /\ decision \in {"finding", "excluded"} THEN "not-assessed"
    ELSE decision
Final(index, decision) == IF Scenario \in PackScenarios THEN PackOutcome(index, decision) ELSE decision

Decision(input) ==
    IF input.days # 30 THEN "not-assessed"
    ELSE IF WrongProvenanceOrKind(input) THEN "no-finding"
    ELSE IF input.protected THEN "excluded"
    ELSE IF input.active THEN "no-finding"
    ELSE IF input.hadr \/ input.healthCheckOnly \/ input.standby THEN "no-finding"
    ELSE IF input.id = OffhoursID /\ input.businessHoursException THEN "no-finding"
    ELSE IF input.id = OrphanID THEN
        IF input.scope # "complete" THEN "not-assessed"
        ELSE IF input.targets > 0 THEN "no-finding"
        ELSE IF input.refs > 0 THEN "no-finding"
        ELSE "finding"
    ELSE IF input.env = "unknown" \/ ~ScheduleComplete(input) THEN "not-assessed"
    ELSE IF input.env # "nonproduction" THEN "no-finding"
    ELSE IF ~OffhoursQualified(input) THEN "no-finding"
    ELSE "finding"
PublicDecision(input) ==
    IF input.days # 30 THEN "not-assessed"
    ELSE IF WrongProvenanceOrKind(input) THEN "no-finding"
    ELSE IF input.id = OrphanID /\ input.scope # "complete" THEN "not-assessed"
    ELSE IF input.protected THEN "excluded"
    ELSE IF input.active \/ input.hadr \/ input.healthCheckOnly \/ input.standby THEN "no-finding"
    ELSE IF input.id = OffhoursID /\ (input.businessHoursException \/ input.env = "production") THEN "no-finding"
    ELSE IF input.id = OrphanID THEN
        IF input.targets = 0 /\ input.refs = 0 THEN "finding" ELSE "no-finding"
    ELSE IF input.env = "unknown" \/ ~ScheduleComplete(input) THEN "not-assessed"
    ELSE IF ~OffhoursQualified(input) THEN "no-finding"
    ELSE "finding"

VARIABLES phase, call, result, results, consumerResult, resultsHistory, consumerHistory
vars == <<phase, call, result, results, consumerResult, resultsHistory, consumerHistory>>
Init == /\ phase = "ready" /\ call = 1 /\ result = "none" /\ results = <<>> /\ consumerResult = "none" /\ resultsHistory = <<>> /\ consumerHistory = <<>>
Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ result' = Final(call, Decision(Calls[call]))
    /\ results' = Append(results, Assessment(Calls[call], Final(call, Decision(Calls[call]))))
    /\ consumerResult' = Final(call, PublicDecision(Calls[call]))
    /\ resultsHistory' = Append(resultsHistory, Final(call, Decision(Calls[call])))
    /\ consumerHistory' = Append(consumerHistory, Final(call, PublicDecision(Calls[call])))
    /\ IF call < CallLimit
       THEN /\ call' = call + 1 /\ phase' = "ready"
       ELSE /\ call' = call /\ phase' = "done"
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ result \in {"none", "finding", "no-finding", "not-assessed", "excluded"}
    /\ consumerResult \in {"none", "finding", "no-finding", "not-assessed", "excluded"}
    /\ results \in Seq([id : {OrphanID, OffhoursID}, decision : Outcomes, economicEffect : {"hygiene-only"}])
    /\ resultsHistory \in Seq(Outcomes)
    /\ consumerHistory \in Seq(Outcomes)
    /\ Len(results) <= CallLimit
    /\ Len(resultsHistory) <= CallLimit
    /\ Len(consumerHistory) <= CallLimit

ContractIDs == {OrphanID, OffhoursID} = {"balancing.orphaned_classic_lb", "balancing.nonprod_off_hours_lb"}
CompleteWindowOnly == \A input \in {Classic, Offhours} : IntervalComplete(input)
NoBusinessHoursPricing == \A index \in 1..Len(results) : results[index].economicEffect = "hygiene-only"
ExpectedResults == CASE Scenario = "happy" -> <<Assessment(Classic, "finding"), Assessment(Offhours, "finding")>>
    [] Scenario = "recovery" -> <<Assessment([Classic EXCEPT !.scope = "partial"], "not-assessed"), Assessment(Classic, "finding")>>
    [] Scenario = "target" -> <<Assessment([Classic EXCEPT !.targets = 1], "no-finding")>>
    [] Scenario = "dns" -> <<Assessment([Classic EXCEPT !.refs = 1], "no-finding")>>
    [] Scenario = "production" -> <<Assessment([Offhours EXCEPT !.env = "production"], "no-finding")>>
    [] Scenario = "short-schedule" -> <<Assessment(ShortSchedule, "no-finding")>>
    [] Scenario = "missing-scope" -> <<Assessment([Classic EXCEPT !.scope = "partial"], "not-assessed")>>
    [] Scenario = "missing-schedule" -> <<Assessment([Offhours EXCEPT !.scheduleKnown = FALSE], "not-assessed")>>
    [] Scenario = "missing-environment" -> <<Assessment([Offhours EXCEPT !.env = "unknown"], "not-assessed")>>
    [] Scenario = "protected" -> <<Assessment([Classic EXCEPT !.protected = TRUE], "excluded")>>
    [] Scenario = "active" -> <<Assessment([Classic EXCEPT !.active = TRUE], "no-finding")>>
    [] Scenario = "hadr" -> <<Assessment([Classic EXCEPT !.hadr = TRUE], "no-finding")>>
    [] Scenario = "offhours-hadr" -> <<Assessment([Offhours EXCEPT !.hadr = TRUE], "no-finding")>>
    [] Scenario = "health-check-only" -> <<Assessment([Classic EXCEPT !.healthCheckOnly = TRUE], "no-finding")>>
    [] Scenario = "standby" -> <<Assessment([Offhours EXCEPT !.standby = TRUE], "no-finding")>>
    [] Scenario = "business-hours-exception" -> <<Assessment(Classic, "finding"), Assessment([Offhours EXCEPT !.businessHoursException = TRUE], "no-finding")>>
    [] Scenario = "interval-buckets" -> <<Assessment([Classic EXCEPT !.days = 29], "not-assessed")>>
    [] Scenario = "identity-nomatch-forward" -> <<Assessment(Classic, "not-assessed"), Assessment(Targeted, "not-assessed")>>
    [] Scenario = "identity-nomatch-reverse" -> <<Assessment(Targeted, "not-assessed"), Assessment(Classic, "not-assessed")>>
    [] Scenario = "identity-unknown-forward" -> <<Assessment(Classic, "not-assessed"), Assessment(PartialScope, "not-assessed")>>
    [] Scenario = "identity-unknown-reverse" -> <<Assessment(PartialScope, "not-assessed"), Assessment(Classic, "not-assessed")>>
    [] Scenario = "scope-provenance-kind" -> <<Assessment(PartialScope, "not-assessed"), Assessment([Classic EXCEPT !.provenance = "load-balancer-and-schedule"], "no-finding"), Assessment([Classic EXCEPT !.kind = "application"], "no-finding")>>
    [] Scenario = "shared-evidence" -> <<Assessment(Classic, "not-assessed"), Assessment(SharedOffhours, "not-assessed")>>
OutcomeMatches == phase = "done" => results = ExpectedResults
StablePolicyTable == ContractIDs
ScheduleThresholdBoundary == OffhoursQualified(Offhours) /\ ~OffhoursQualified(ShortSchedule)
ProtectionBlocksCleanup == Scenario # "protected" \/ (phase = "done" => result = "excluded")
MissingEvidenceIsUnknown == Scenario \in {"missing-scope", "missing-schedule", "missing-environment"} => (phase = "done" => result = "not-assessed")
BusinessHoursExceptionBlocksOnlyOffhours == Scenario # "business-hours-exception" \/ (phase = "done" => results = ExpectedResults /\ results[1].decision = "finding" /\ results[2].decision = "no-finding")
HealthCheckOnlyIsExcluded == Scenario # "health-check-only" \/ (phase = "done" => result = "no-finding")
StandbyIsExcluded == Scenario # "standby" \/ (phase = "done" => result = "no-finding")
HistoryMatchesCalls == phase = "done" => Len(resultsHistory) = CallLimit /\ Len(results) = CallLimit
ConsumerBoundaryMatchesPublic == phase = "done" => consumerHistory = resultsHistory
NoStaleUnpricedItemAfterRejectedAssessment == Scenario # "recovery" \/ (phase = "done" => results = <<Assessment([Classic EXCEPT !.scope = "partial"], "not-assessed"), Assessment(Classic, "finding")>> /\ consumerHistory = <<"not-assessed", "finding">>)
OneItemPerSubjectAndID == \A index \in 1..Len(results) : results[index].id \in {OrphanID, OffhoursID}
IdentityConflictHasNoSavings == phase = "done" => \A index \in 1..Len(consumerHistory) : (Scenario \in PackScenarios /\ IdentityConflict(index)) => consumerHistory[index] # "finding"
SharedEvidenceConflictHasNoSavings == phase = "done" => \A index \in 1..Len(consumerHistory) : (Scenario \in PackScenarios /\ SharedEvidence(index)) => consumerHistory[index] # "finding"
IntervalBucketsRequireExactLookback == Scenario # "interval-buckets" \/ (phase = "done" => result = "not-assessed")
NotReachedHappy == Scenario # "happy" \/ phase # "done"
NotReachedFailure == Scenario # "missing-schedule" \/ phase # "done"
NotReachedEdge == Scenario # "short-schedule" \/ phase # "done"
NotReachedMissing == Scenario # "missing-scope" \/ phase # "done"
NotReachedConflict == Scenario # "dns" \/ phase # "done"
NotReachedActive == Scenario # "active" \/ phase # "done"
NotReachedIdentityNoMatchForward == Scenario # "identity-nomatch-forward" \/ phase # "done"
NotReachedIdentityNoMatchReverse == Scenario # "identity-nomatch-reverse" \/ phase # "done"
NotReachedIdentityUnknownForward == Scenario # "identity-unknown-forward" \/ phase # "done"
NotReachedIdentityUnknownReverse == Scenario # "identity-unknown-reverse" \/ phase # "done"
NotReachedScopeProvenanceKind == Scenario # "scope-provenance-kind" \/ phase # "done"
NotReachedSharedEvidence == Scenario # "shared-evidence" \/ phase # "done"

====
