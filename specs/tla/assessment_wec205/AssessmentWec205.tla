---- MODULE AssessmentWec205 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"reservation", "asg", "asg-evidence", "failure", "edge", "scope-recovery", "active", "same-evidence-repeat", "invalid-quantity", "exclusions"}
ASSUME Scenario \in Scenarios

ReservationID == "ec2.unused_capacity_reservation"
AsgID == "ec2.overprovisioned_asg_floor"
Missing == -2
RequiredDays == 30
CompleteCoverage == 1073741823
ThresholdUnits == 1
SubjectId == 101

ReservationInput == [subject |-> SubjectId, id |-> ReservationID, kind |-> "reservation", reserved |-> 4,
                     used |-> 0, minSize |-> Missing, peak |-> Missing,
                     days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                     scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                     scope |-> TRUE, exclusion |-> "none"]
AsgInput == [subject |-> SubjectId, id |-> AsgID, kind |-> "asg", reserved |-> Missing,
             used |-> Missing, minSize |-> 4, peak |-> 2,
             days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
             scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
             scope |-> TRUE, exclusion |-> "none"]
ReservationEdgeInput == [subject |-> SubjectId, id |-> ReservationID, kind |-> "reservation", reserved |-> 1,
                          used |-> 0, minSize |-> Missing, peak |-> Missing,
                          days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                          scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                          scope |-> TRUE, exclusion |-> "none"]
AsgEdgeInput == [subject |-> SubjectId, id |-> AsgID, kind |-> "asg", reserved |-> Missing,
                 used |-> Missing, minSize |-> 4, peak |-> 3,
                 days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                 scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                 scope |-> TRUE, exclusion |-> "none"]
ActiveReservationInput == [subject |-> SubjectId, id |-> ReservationID, kind |-> "reservation", reserved |-> 4,
                           used |-> 1, minSize |-> Missing, peak |-> Missing,
                           days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                           scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                           scope |-> TRUE, exclusion |-> "none"]
ActiveAsgInput == [subject |-> SubjectId, id |-> AsgID, kind |-> "asg", reserved |-> Missing,
                   used |-> Missing, minSize |-> 4, peak |-> 3,
                   days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                   scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                   scope |-> TRUE, exclusion |-> "none"]
MissingInput == [subject |-> SubjectId, id |-> ReservationID, kind |-> "reservation", reserved |-> 4,
                 used |-> 0, minSize |-> Missing, peak |-> Missing,
                 days |-> Missing, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                 scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                 scope |-> TRUE, exclusion |-> "none"]
IncompleteScopeInput == [subject |-> SubjectId, id |-> ReservationID, kind |-> "reservation", reserved |-> 4,
                         used |-> 0, minSize |-> Missing, peak |-> Missing,
                         days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                         scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                         scope |-> FALSE, exclusion |-> "none"]
IncompleteAsgScopeInput == [subject |-> SubjectId, id |-> AsgID, kind |-> "asg", reserved |-> Missing,
                            used |-> Missing, minSize |-> 6, peak |-> 2,
                            days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                            scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                            scope |-> FALSE, exclusion |-> "none"]
InvalidReservationInput == [subject |-> SubjectId, id |-> ReservationID, kind |-> "reservation", reserved |-> 4,
                            used |-> 0, minSize |-> Missing, peak |-> Missing,
                            days |-> -1, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                            scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                            scope |-> TRUE, exclusion |-> "none"]
MissingAsgScheduleInput == [subject |-> SubjectId, id |-> AsgID, kind |-> "asg", reserved |-> Missing,
                            used |-> Missing, minSize |-> 4, peak |-> 2,
                            days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                            scheduleCoverage |-> 0, health |-> TRUE, failover |-> FALSE,
                            scope |-> TRUE, exclusion |-> "none"]
MissingAsgHealthInput == [subject |-> SubjectId, id |-> AsgID, kind |-> "asg", reserved |-> Missing,
                           used |-> Missing, minSize |-> 4, peak |-> 2,
                           days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                           scheduleCoverage |-> CompleteCoverage, health |-> FALSE, failover |-> FALSE,
                           scope |-> TRUE, exclusion |-> "none"]
FailoverAsgInput == [subject |-> SubjectId, id |-> AsgID, kind |-> "asg", reserved |-> Missing,
                     used |-> Missing, minSize |-> 4, peak |-> 2,
                     days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                     scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> TRUE,
                     scope |-> TRUE, exclusion |-> "none"]

ProtectedReservationInput == [subject |-> SubjectId, id |-> ReservationID, kind |-> "reservation", reserved |-> 4,
                               used |-> 0, minSize |-> Missing, peak |-> Missing,
                               days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                               scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                               scope |-> TRUE, exclusion |-> "protection"]
RetainedAsgInput == [subject |-> SubjectId, id |-> AsgID, kind |-> "asg", reserved |-> Missing,
                     used |-> Missing, minSize |-> 6, peak |-> 2,
                     days |-> 30, covered |-> CompleteCoverage, usageCoverage |-> CompleteCoverage,
                     scheduleCoverage |-> CompleteCoverage, health |-> TRUE, failover |-> FALSE,
                     scope |-> TRUE, exclusion |-> "retention"]

ExpectedKind(id) == IF id = ReservationID THEN "reservation" ELSE "asg"
Excess(i) == IF i.id = ReservationID THEN i.reserved ELSE i.minSize - i.peak
InvalidQuantity(i) ==
    IF i.id = ReservationID
    THEN i.reserved <= 0 \/ i.used < 0 \/ i.used > i.reserved \/ i.days < 0
    ELSE i.minSize < 0 \/ i.peak < 0 \/ i.days < 0
QualifyingSignal(i) ==
    IF i.id = ReservationID
    THEN i.used = 0
    ELSE i.minSize >= 4 /\ i.peak <= 2

Classify(i) ==
    IF i.kind # ExpectedKind(i.id) THEN "not-eligible"
    ELSE IF i.exclusion = "protection" THEN "excluded-protection"
    ELSE IF i.exclusion = "retention" THEN "excluded-retention"
    ELSE IF i.exclusion = "scheduled" THEN "excluded-scheduled"
    ELSE IF i.exclusion = "failover" THEN "excluded-failover"
    ELSE IF i.days = Missing THEN "not-assessed"
    ELSE IF i.days < 0 THEN "not-assessed-invalid"
    ELSE IF i.covered > CompleteCoverage \/ i.usageCoverage > CompleteCoverage \/ i.scheduleCoverage > CompleteCoverage
         THEN "not-assessed-invalid"
    ELSE IF i.days # RequiredDays \/ i.covered # CompleteCoverage THEN "not-assessed-short"
    ELSE IF ~i.scope THEN "not-assessed"
    ELSE IF i.id = ReservationID /\ (i.reserved = Missing \/ i.used = Missing \/ i.usageCoverage = Missing)
         THEN "not-assessed"
    ELSE IF i.id = ReservationID /\ i.usageCoverage # CompleteCoverage THEN "not-assessed-short"
    ELSE IF InvalidQuantity(i) THEN "not-assessed-invalid"
    ELSE IF i.id = ReservationID /\ i.used # 0 THEN "no-match"
    ELSE IF i.id = ReservationID /\ i.reserved < ThresholdUnits THEN "no-match"
    ELSE IF i.id = AsgID /\ (i.minSize = Missing \/ i.peak = Missing)
         THEN "not-assessed"
    ELSE IF i.id = AsgID /\ i.failover THEN "excluded-failover"
    ELSE IF i.id = AsgID /\ i.scheduleCoverage = Missing THEN "not-assessed"
    ELSE IF i.id = AsgID /\ i.scheduleCoverage # CompleteCoverage THEN "not-assessed-short"
    ELSE IF InvalidQuantity(i) THEN "not-assessed-invalid"
    ELSE IF i.id = AsgID /\ ~i.health THEN "not-assessed"
    ELSE IF i.id = AsgID /\ (i.minSize < ThresholdUnits \/ i.minSize < 4 \/ i.peak > 2) THEN "no-match"
    ELSE IF Excess(i) < ThresholdUnits THEN "no-match"
    ELSE "unpriced"

PolicyIds == <<ReservationID, AsgID>>
PolicyIdSet == {ReservationID, AsgID}
SubjectOf(row) == row.subject
ClassificationFor(i, id) ==
    IF i.kind # ExpectedKind(id) THEN "not-eligible" ELSE Classify(i)
ResultForPolicy(i, id) ==
    [subject |-> SubjectOf(i),
     id |-> id,
     classification |-> ClassificationFor(i, id),
     excess |-> IF ClassificationFor(i, id) = "unpriced" THEN Excess(i) ELSE 0]
Result(i) == ResultForPolicy(i, i.id)
NoResult == [subject |-> 0, id |-> "", classification |-> "none", excess |-> 0]
Calls ==
    CASE Scenario = "reservation" -> <<ReservationInput>>
      [] Scenario = "asg" -> <<AsgInput>>
      [] Scenario = "failure" -> <<ReservationInput, MissingInput>>
      [] Scenario = "edge" -> <<ReservationEdgeInput, AsgEdgeInput>>
      [] Scenario = "scope-recovery" -> <<IncompleteScopeInput, ReservationInput,
                                             IncompleteAsgScopeInput, AsgInput>>
      [] Scenario = "active" -> <<ActiveReservationInput, ActiveAsgInput>>
      [] Scenario = "asg-evidence" -> <<MissingAsgScheduleInput, MissingAsgHealthInput, FailoverAsgInput>>
      [] Scenario = "same-evidence-repeat" -> <<ReservationInput, ReservationInput>>
      [] Scenario = "invalid-quantity" -> <<InvalidReservationInput>>
      [] Scenario = "exclusions" -> <<ProtectedReservationInput, RetainedAsgInput>>
CallLimit == Len(Calls)
InputDomain == {ReservationInput, AsgInput, MissingInput, IncompleteScopeInput,
                IncompleteAsgScopeInput, ReservationEdgeInput, AsgEdgeInput,
                ActiveReservationInput, ActiveAsgInput, InvalidReservationInput,
                MissingAsgScheduleInput, MissingAsgHealthInput, FailoverAsgInput,
                ProtectedReservationInput, RetainedAsgInput}
ResultDomain == {NoResult} \cup
    {ResultForPolicy(i, id) : i \in InputDomain, id \in PolicyIdSet}

VARIABLES phase, call, publicResult, consumedResult, history, evidenceRows
vars == <<phase, call, publicResult, consumedResult, history, evidenceRows>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ publicResult = NoResult
    /\ consumedResult = NoResult
    /\ history = <<>>
    /\ evidenceRows = <<>>

UniqueRows(rows) == {rows[i] : i \in 1..Len(rows)}
PolicyForInput(row) == IF row.kind = "reservation" THEN ReservationID ELSE AsgID
UniqueSubjectPolicyKeys(rows) ==
    {<<SubjectOf(rows[i]), PolicyForInput(rows[i])>> : i \in 1..Len(rows)}
UniqueResultKeys(rows) ==
    {<<SubjectOf(rows[i]), id>> : id \in PolicyIdSet, i \in 1..Len(rows)}
DuplicateEvidenceResults(rows) ==
    LET oneRow == CHOOSE row \in UniqueRows(rows) : row = rows[1]
    IN <<ResultForPolicy(oneRow, PolicyIds[1]),
        ResultForPolicy(oneRow, PolicyIds[2])>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ IF Scenario = "same-evidence-repeat"
       THEN /\ evidenceRows' = Append(evidenceRows, Calls[call])
            /\ publicResult' = NoResult
            /\ consumedResult' = NoResult
            /\ history' = history
            /\ IF call < CallLimit
               THEN /\ phase' = "ready" /\ call' = call + 1
               ELSE /\ phase' = "aggregating" /\ call' = call
       ELSE /\ LET r == Result(Calls[call])
                 IN /\ publicResult' = r
                    /\ consumedResult' = r
                    /\ history' = Append(history, r)
                    /\ evidenceRows' = evidenceRows
            /\ IF call < CallLimit
               THEN /\ phase' = "ready" /\ call' = call + 1
               ELSE /\ phase' = "done" /\ call' = call

AggregateDuplicates ==
    /\ Scenario = "same-evidence-repeat"
    /\ phase = "aggregating"
    /\ Len(evidenceRows) = 2
    /\ evidenceRows[1] = evidenceRows[2]
    /\ Cardinality(UniqueSubjectPolicyKeys(evidenceRows)) = 1
    /\ Cardinality(UniqueResultKeys(evidenceRows)) = 2
    /\ LET results == DuplicateEvidenceResults(evidenceRows)
       IN /\ publicResult' = results[2]
          /\ consumedResult' = results[2]
          /\ history' = Append(Append(history, results[1]), results[2])
    /\ evidenceRows' = evidenceRows
    /\ phase' = "done"
    /\ UNCHANGED call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ AggregateDuplicates \/ Terminal
Spec == Init /\ [][Next]_vars /\ WF_vars(Evaluate \/ AggregateDuplicates)


TypeOK ==
    /\ phase \in {"ready", "aggregating", "done"}
    /\ call \in 1..CallLimit
    /\ publicResult \in ResultDomain
    /\ consumedResult \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ evidenceRows \in Seq(InputDomain)
    /\ Len(evidenceRows) <= CallLimit

HistoryMatchesCalls ==
    /\ IF Scenario = "same-evidence-repeat"
       THEN /\ (phase = "ready" => Len(history) = 0)
            /\ (phase = "aggregating" => Len(history) = 0)
            /\ (phase = "done" => Len(history) = 2)
            /\ (phase = "ready" => Len(evidenceRows) = call - 1)
            /\ (phase \in {"aggregating", "done"} => Len(evidenceRows) = CallLimit)
            /\ (Len(history) = 0 => publicResult = NoResult)
            /\ (Len(history) = 2 => publicResult = history[2]
                 /\ history[1] = DuplicateEvidenceResults(evidenceRows)[1]
                 /\ history[2] = DuplicateEvidenceResults(evidenceRows)[2])
       ELSE /\ (phase = "ready" => Len(history) = call - 1)
            /\ (phase = "done" => Len(history) = call)
            /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
            /\ (Len(history) = 0 => publicResult = NoResult)
            /\ (Len(history) > 0 => publicResult = history[Len(history)])
    /\ consumedResult = publicResult

NoMonetaryFields ==
    \A r \in ResultDomain :
        /\ "price" \notin DOMAIN r
        /\ "savings" \notin DOMAIN r
        /\ "currency" \notin DOMAIN r
        /\ "unitRate" \notin DOMAIN r

NoPricedClassification ==
    \A r \in ResultDomain : r.classification # "priced"

RejectedResultHasNoExcess ==
    publicResult.classification \in {"not-assessed", "not-assessed-invalid"} => publicResult.excess = 0

ReservationWitness ==
    Scenario = "reservation" /\ phase = "done" /\ Len(history) = 1
    /\ history[1].id = ReservationID /\ history[1].classification = "unpriced"
    /\ history[1].excess = 4

AsgWitness ==
    Scenario = "asg" /\ phase = "done" /\ Len(history) = 1
    /\ history[1].id = AsgID /\ history[1].classification = "unpriced"
    /\ history[1].excess = 2

EdgeWitness ==
    Scenario = "edge" /\ phase = "done" /\ Len(history) = 2
    /\ history[1].classification = "unpriced" /\ history[1].excess = 1
    /\ history[2].classification = "no-match" /\ history[2].excess = 0
    /\ history[1].id = ReservationID /\ history[2].id = AsgID
    /\ publicResult = history[2] /\ consumedResult = history[2]

FailureWitness ==
    Scenario = "failure" /\ phase = "done" /\ Len(history) = 2
    /\ history[1].classification = "unpriced"
    /\ history[2].id = ReservationID
    /\ history[2].classification = "not-assessed"

ExclusionWitness ==
    Scenario = "exclusions" /\ phase = "done" /\ Len(history) = 2
    /\ history[1].id = ReservationID /\ history[1].classification = "excluded-protection"
    /\ history[1].excess = 0
    /\ history[2].id = AsgID /\ history[2].classification = "excluded-retention"
    /\ history[2].excess = 0
    /\ publicResult = history[2] /\ consumedResult = history[2]

ActiveCounterexampleWitness ==
    Scenario = "active" /\ phase = "done" /\ Len(history) = 2
    /\ history[1].id = ReservationID /\ history[1].classification = "no-match"
    /\ history[1].excess = 0
    /\ history[2].id = AsgID /\ history[2].classification = "no-match"
    /\ history[2].excess = 0
    /\ publicResult = history[2] /\ consumedResult = history[2]

ScopeRecoveryWitness ==
    Scenario = "scope-recovery" /\ phase = "done" /\ Len(history) = 4
    /\ history[1].id = ReservationID /\ history[1].classification = "not-assessed"
    /\ history[2].id = ReservationID /\ history[2].classification = "unpriced"
    /\ history[2].excess = 4
    /\ history[3].id = AsgID /\ history[3].classification = "not-assessed"
    /\ history[4].id = AsgID /\ history[4].classification = "unpriced"
    /\ history[4].excess = 2
    /\ publicResult = history[4] /\ consumedResult = history[4]

InvalidQuantityWitness ==
    Scenario = "invalid-quantity" /\ phase = "done" /\ Len(history) = 1
    /\ history[1].id = ReservationID
    /\ history[1].classification = "not-assessed-invalid" /\ history[1].excess = 0
InvalidQuantityReached == <>InvalidQuantityWitness
NotReachedInvalidQuantity == ~InvalidQuantityWitness
NotReachedExclusion == ~ExclusionWitness
ReservationReached == <>ReservationWitness
EdgeReached == <>EdgeWitness
RepeatedEvidenceRemainsUnpricedWitness ==
    Scenario = "same-evidence-repeat" /\ phase = "done" /\ Len(evidenceRows) = 2
    /\ evidenceRows[1] = ReservationInput /\ evidenceRows[2] = ReservationInput
    /\ Cardinality(UniqueRows(evidenceRows)) = 1
    /\ Cardinality(UniqueSubjectPolicyKeys(evidenceRows)) = 1
    /\ Cardinality(UniqueResultKeys(evidenceRows)) = 2
    /\ Len(history) = 2
    /\ history[1].subject = SubjectId /\ history[1].id = ReservationID
    /\ history[1].classification = "unpriced" /\ history[1].excess = 4
    /\ history[2].subject = SubjectId /\ history[2].id = AsgID
    /\ history[2].classification = "not-eligible" /\ history[2].excess = 0
    /\ publicResult = history[2] /\ consumedResult = history[2]
    /\ <<history[1].subject, history[1].id>> # <<history[2].subject, history[2].id>>
RepeatedEvidenceRemainsUnpricedReached == <>RepeatedEvidenceRemainsUnpricedWitness

ScopeRecoveryRemainsUnitOnlyWitness ==
    Scenario = "scope-recovery" /\ phase = "done" /\ Len(history) = 4
    /\ history[1].classification = "not-assessed"
    /\ history[2].classification = "unpriced"
    /\ history[3].classification = "not-assessed"
    /\ history[4].classification = "unpriced"
    /\ history[4].excess = 2
    /\ "price" \notin DOMAIN history[4]
    /\ "savings" \notin DOMAIN history[4]
ScopeRecoveryRemainsUnitOnlyReached == <>ScopeRecoveryRemainsUnitOnlyWitness
AsgReached == <>AsgWitness
AsgEvidenceWitness ==
    Scenario = "asg-evidence" /\ phase = "done" /\ Len(history) = 3
    /\ history[1].classification = "not-assessed-short" /\ history[1].excess = 0
    /\ history[2].classification = "not-assessed" /\ history[2].excess = 0
    /\ history[3].classification = "excluded-failover" /\ history[3].excess = 0
AsgEvidenceReached == <>AsgEvidenceWitness
FailureReached == <>FailureWitness
ScopeRecoveryReached == <>ScopeRecoveryWitness
ActiveCounterexampleReached == <>ActiveCounterexampleWitness
ExclusionReached == <>ExclusionWitness
NotReachedFailure == ~FailureWitness
NotReachedScopeRecovery == ~ScopeRecoveryWitness
NotReachedRepeatedEvidence == ~RepeatedEvidenceRemainsUnpricedWitness

====
