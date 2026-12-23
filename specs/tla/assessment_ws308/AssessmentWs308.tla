---- MODULE AssessmentWs308 ----
EXTENDS Naturals, Integers

CONSTANT Scenario
Scenarios == {"positive", "minimumAge", "noFee", "missingDelete", "missingCur", "incomplete", "counterexample", "invalid", "outsideLookback"}
MinimumAge == 30
LookbackDays == 366
Created == 70
Deleted == CASE Scenario = "minimumAge" -> Created + MinimumAge
             [] Scenario = "invalid" -> 101
             [] OTHER -> Created + 10
ObservedAt == IF Scenario = "outsideLookback" THEN Deleted + LookbackDays + 1 ELSE 100
DeletePresent == Scenario # "missingDelete"
ChargePresent == Scenario # "missingCur"
CompleteEvidence == Scenario # "incomplete"
Class == IF Scenario = "counterexample" THEN "standard" ELSE "standard-ia"
ChargeMinor == IF Scenario \in {"positive", "minimumAge"} THEN 1 ELSE 0

Decision ==
    IF ~CompleteEvidence THEN <<"notAssessed", "incompleteEvidence", "none">>
    ELSE IF ~DeletePresent THEN <<"notAssessed", "missingDelete", "none">>
    ELSE IF Deleted > ObservedAt THEN <<"notAssessed", "invalidObservation", "none">>
    ELSE IF ObservedAt - Deleted > LookbackDays THEN <<"notAssessed", "outsideLookback", "none">>
    ELSE IF Class = "standard" THEN <<"noFinding", "notEligible", "none">>
    ELSE IF ChargePresent /\ ChargeMinor < 0 THEN <<"notAssessed", "invalidCurCharge", "none">>
    ELSE IF ~ChargePresent THEN <<"notAssessed", "missingCurCharge", "none">>
    ELSE IF Deleted - Created >= MinimumAge THEN <<"noFinding", "minimumDurationSatisfied", "none">>
    ELSE IF ChargeMinor = 0 THEN <<"noFinding", "noObservedFee", "none">>
    ELSE <<"finding", "earlyDeletionFee", "incurredCost">>

VARIABLES phase, disposition, reason, economic
vars == <<phase, disposition, reason, economic>>

Init == /\ Scenario \in Scenarios
        /\ phase = "ready"
        /\ disposition = "none"
        /\ reason = "none"
        /\ economic = "none"

Assess == /\ phase = "ready"
         /\ phase' = "published"
         /\ disposition' = Decision[1]
         /\ reason' = Decision[2]
         /\ economic' = Decision[3]

Next == Assess \/ (phase = "published" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars /\ WF_vars(Assess)

TypeOK == /\ phase \in {"ready", "published"}
          /\ disposition \in {"none", "finding", "noFinding", "notAssessed"}
          /\ reason \in {"none", "incompleteEvidence", "missingDelete", "invalidObservation", "outsideLookback", "invalidCurCharge", "notEligible", "minimumDurationSatisfied", "missingCurCharge", "noObservedFee", "earlyDeletionFee"}
          /\ economic \in {"none", "incurredCost"}

ReadyHasNoFinding == phase = "ready" => disposition = "none" /\ economic = "none"
IncurredCostIsExactFinding == economic = "incurredCost" => disposition = "finding" /\ reason = "earlyDeletionFee" /\ Scenario = "positive"
NonFindingsDoNotClaimCost == disposition \in {"noFinding", "noMatch"} => economic = "none"
UnknownEvidenceHasNoCost == disposition = "notAssessed" => economic = "none"
PositiveIsExactCurCost == Scenario = "positive" /\ phase = "published" => disposition = "finding" /\ reason = "earlyDeletionFee" /\ economic = "incurredCost" /\ ChargeMinor = 1
MinimumAgeIsNoFinding == Scenario = "minimumAge" /\ phase = "published" => disposition = "noFinding" /\ reason = "minimumDurationSatisfied" /\ economic = "none" /\ ChargeMinor = 1
MissingEvidenceIsUnknown == Scenario \in {"missingDelete", "missingCur", "incomplete"} /\ phase = "published" => disposition = "notAssessed" /\ economic = "none"
CounterexampleIsNoMatch == Scenario = "counterexample" /\ phase = "published" => disposition = "noFinding" /\ reason = "notEligible" /\ economic = "none"
OutsideLookbackIsUnknown == Scenario = "outsideLookback" /\ phase = "published" => disposition = "notAssessed" /\ reason = "outsideLookback" /\ economic = "none"
InvalidObservationIsUnknown == Scenario = "invalid" /\ phase = "published" => disposition = "notAssessed" /\ reason = "invalidObservation" /\ economic = "none"
NoFeeIsNoFinding == Scenario = "noFee" /\ phase = "published" => disposition = "noFinding" /\ reason = "noObservedFee" /\ economic = "none"
PublicationCompletes == <> (phase = "published")

====
