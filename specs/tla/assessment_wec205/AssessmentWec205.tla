---- MODULE AssessmentWec205 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"reservation", "asg", "failure", "edge", "scope-recovery", "active", "same-evidence-repeat"}
ASSUME Scenario \in Scenarios

ReservationID == "wec205.unused_capacity_reservation"
AsgID == "wec205.overprovisioned_asg_floor"
Missing == -1
RequiredDays == 14
ThresholdUnits == 1

ReservationInput == [id |-> ReservationID, kind |-> "reservation", reserved |-> 4,
                     used |-> 0, minSize |-> Missing, peak |-> Missing,
                     days |-> 30, scope |-> TRUE]
AsgInput == [id |-> AsgID, kind |-> "asg", reserved |-> Missing,
             used |-> Missing, minSize |-> 6, peak |-> 2,
             days |-> 30, scope |-> TRUE]
ReservationEdgeInput == [id |-> ReservationID, kind |-> "reservation", reserved |-> 1,
                          used |-> 0, minSize |-> Missing, peak |-> Missing,
                          days |-> 30, scope |-> TRUE]
AsgEdgeInput == [id |-> AsgID, kind |-> "asg", reserved |-> Missing,
                 used |-> Missing, minSize |-> 3, peak |-> 2,
                 days |-> 30, scope |-> TRUE]
ActiveReservationInput == [id |-> ReservationID, kind |-> "reservation", reserved |-> 4,
                           used |-> 1, minSize |-> Missing, peak |-> Missing,
                           days |-> 30, scope |-> TRUE]
ActiveAsgInput == [id |-> AsgID, kind |-> "asg", reserved |-> Missing,
                   used |-> Missing, minSize |-> 2, peak |-> 3,
                   days |-> 30, scope |-> TRUE]
MissingInput == [id |-> ReservationID, kind |-> "reservation", reserved |-> 4,
                 used |-> 0, minSize |-> Missing, peak |-> Missing,
                 days |-> Missing, scope |-> TRUE]
IncompleteScopeInput == [id |-> ReservationID, kind |-> "reservation", reserved |-> 4,
                         used |-> 0, minSize |-> Missing, peak |-> Missing,
                         days |-> 30, scope |-> FALSE]
IncompleteAsgScopeInput == [id |-> AsgID, kind |-> "asg", reserved |-> Missing,
                            used |-> Missing, minSize |-> 6, peak |-> 2,
                            days |-> 30, scope |-> FALSE]
\* The public API supplies no quote, rate, currency, or savings authority.

ExpectedKind(id) == IF id = ReservationID THEN "reservation" ELSE "asg"
Excess(i) == IF i.id = ReservationID THEN i.reserved ELSE i.minSize - i.peak
ValidSignal(i) ==
    IF i.id = ReservationID
    THEN i.reserved > 0 /\ i.used = 0
    ELSE i.minSize > i.peak /\ i.peak >= 0

Classify(i) ==
    IF i.kind # ExpectedKind(i.id) THEN "not-eligible"
    ELSE IF i.days = Missing THEN "not-assessed"
    ELSE IF i.days < RequiredDays THEN "not-assessed"
    ELSE IF ~i.scope THEN "not-assessed"
    ELSE IF (i.id = ReservationID /\ (i.reserved = Missing \/ i.used = Missing))
         \/ (i.id = AsgID /\ (i.minSize = Missing \/ i.peak = Missing))
         THEN "not-assessed"
    ELSE IF ~ValidSignal(i) THEN "no-match"
    ELSE IF Excess(i) < ThresholdUnits THEN "no-match"
    ELSE "unpriced"

Result(i) == [id |-> i.id,
              classification |-> Classify(i),
              excess |-> IF Classify(i) = "unpriced" THEN Excess(i) ELSE 0]
NoResult == [id |-> "", classification |-> "none", excess |-> 0]
Calls ==
    CASE Scenario = "reservation" -> <<ReservationInput>>
      [] Scenario = "asg" -> <<AsgInput>>
      [] Scenario = "failure" -> <<ReservationInput, MissingInput>>
      [] Scenario = "edge" -> <<ReservationEdgeInput, AsgEdgeInput>>
      [] Scenario = "scope-recovery" -> <<IncompleteScopeInput, ReservationInput,
                                             IncompleteAsgScopeInput, AsgInput>>
      [] Scenario = "active" -> <<ActiveReservationInput, ActiveAsgInput>>
      [] Scenario = "same-evidence-repeat" -> <<ReservationInput, ReservationInput>>
CallLimit == Len(Calls)
InputDomain == {ReservationInput, AsgInput, MissingInput, IncompleteScopeInput,
                IncompleteAsgScopeInput, ReservationEdgeInput, AsgEdgeInput,
                ActiveReservationInput, ActiveAsgInput}
ResultDomain == {NoResult} \/ {Result(i) : i \in InputDomain}

VARIABLES phase, call, publicResult, consumedResult, history
vars == <<phase, call, publicResult, consumedResult, history>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ publicResult = NoResult
    /\ consumedResult = NoResult
    /\ history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET r == Result(Calls[call])
       IN /\ publicResult' = r
          /\ consumedResult' = r
          /\ history' = Append(history, r)
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars /\ WF_vars(Evaluate)

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ publicResult \in ResultDomain
    /\ consumedResult \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => publicResult = NoResult)
    /\ (Len(history) > 0 => publicResult = history[Len(history)])
    /\ consumedResult = publicResult

\* The policy model has no price-index/query input; all output is unit-evidence-only.
NoMonetaryFields ==
    \A r \in ResultDomain :
        /\ "price" \notin DOMAIN r
        /\ "savings" \notin DOMAIN r
        /\ "currency" \notin DOMAIN r
        /\ "unitRate" \notin DOMAIN r

NoPricedClassification ==
    \A r \in ResultDomain : r.classification # "priced"

RejectedResultHasNoExcess ==
    publicResult.classification = "not-assessed" => publicResult.excess = 0

ReservationWitness ==
    Scenario = "reservation" /\ phase = "done" /\ Len(history) = 1
    /\ history[1].id = ReservationID /\ history[1].classification = "unpriced"
    /\ history[1].excess = 4

AsgWitness ==
    Scenario = "asg" /\ phase = "done" /\ Len(history) = 1
    /\ history[1].id = AsgID /\ history[1].classification = "unpriced"
    /\ history[1].excess = 4

EdgeWitness ==
    Scenario = "edge" /\ phase = "done" /\ Len(history) = 2
    /\ history[1].classification = "unpriced" /\ history[1].excess = 1
    /\ history[2].classification = "unpriced" /\ history[2].excess = 1
    /\ history[1].id = ReservationID /\ history[2].id = AsgID
    /\ publicResult = history[2] /\ consumedResult = history[2]

FailureWitness ==
    Scenario = "failure" /\ phase = "done" /\ Len(history) = 2
    /\ history[1].classification = "unpriced"
    /\ history[2].id = ReservationID
    /\ history[2].classification = "not-assessed"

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
    /\ history[4].excess = 4
    /\ publicResult = history[4] /\ consumedResult = history[4]

ReservationReached == <>ReservationWitness
EdgeReached == <>EdgeWitness
RepeatedEvidenceRemainsUnpricedWitness ==
    Scenario = "same-evidence-repeat" /\ phase = "done" /\ Len(history) = 2
    /\ history[1].classification = "unpriced"
    /\ history[2].classification = "unpriced"
    /\ history[1].excess = 4 /\ history[2].excess = 4
RepeatedEvidenceRemainsUnpricedReached == <>RepeatedEvidenceRemainsUnpricedWitness

ScopeRecoveryRemainsUnitOnlyWitness ==
    Scenario = "scope-recovery" /\ phase = "done" /\ Len(history) = 4
    /\ history[1].classification = "not-assessed"
    /\ history[2].classification = "unpriced"
    /\ history[3].classification = "not-assessed"
    /\ history[4].classification = "unpriced"
    /\ history[2].excess = 4 /\ history[4].excess = 4
    /\ "price" \notin DOMAIN history[2] /\ "savings" \notin DOMAIN history[2]
    /\ "price" \notin DOMAIN history[4] /\ "savings" \notin DOMAIN history[4]
ScopeRecoveryRemainsUnitOnlyReached == <>ScopeRecoveryRemainsUnitOnlyWitness
AsgReached == <>AsgWitness
FailureReached == <>FailureWitness
ScopeRecoveryReached == <>ScopeRecoveryWitness
ActiveCounterexampleReached == <>ActiveCounterexampleWitness
NotReachedFailure == ~FailureWitness
NotReachedScopeRecovery == ~ScopeRecoveryWitness
NotReachedRepeatedEvidence == ~RepeatedEvidenceRemainsUnpricedWitness

====
