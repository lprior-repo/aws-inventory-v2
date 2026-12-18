---- MODULE AssessmentAio09 ----
EXTENDS Naturals, Integers

CONSTANTS RateHalfHourThousandths, Scenario
ASSUME RateHalfHourThousandths = 625
ASSUME Scenario \in {"happy", "failure", "edge", "partial", "recovery"}
UnknownRate == 0 - 1

VARIABLES periodStart, periodEnd, supportStart, supportEnd, rateKnown,
          regionMatches, coverageComplete, result, retried
vars == <<periodStart, periodEnd, supportStart, supportEnd, rateKnown,
          regionMatches, coverageComplete, result, retried>>

NoCharge == [state |-> "noCharge", minor |-> 0, billableHalfHours |-> 0]
Unknown == [state |-> "unknown", minor |-> UnknownRate, billableHalfHours |-> UnknownRate]
Init ==
    /\ periodStart = IF Scenario = "edge" THEN 144
                     ELSE IF Scenario = "partial" THEN 48 ELSE 0
    /\ periodEnd = IF Scenario = "edge" THEN 192
                   ELSE IF Scenario = "partial" THEN 49 ELSE 96
    /\ supportStart = 48
    /\ supportEnd = 144
    /\ rateKnown = (Scenario \in {"happy", "edge", "partial", "recovery"})
    /\ regionMatches = TRUE
    /\ coverageComplete = TRUE
    /\ result = [state |-> "pending", minor |-> UnknownRate, billableHalfHours |-> UnknownRate]
    /\ retried = FALSE

OverlapStart == IF periodStart > supportStart THEN periodStart ELSE supportStart
OverlapEnd == IF periodEnd < supportEnd THEN periodEnd ELSE supportEnd
OverlapHalfHours == OverlapEnd - OverlapStart
EligibleHalfHours == IF OverlapEnd <= supportStart THEN 0
                      ELSE IF OverlapStart < supportStart THEN OverlapEnd - supportStart
                      ELSE OverlapHalfHours
GoodRate == rateKnown /\ regionMatches /\ coverageComplete
MayEstimate == Scenario \in {"happy", "partial", "recovery"}
Calculate ==
    /\ result.state = "pending"
    /\ result' = IF ~rateKnown \/ ~regionMatches \/ ~coverageComplete THEN Unknown
        ELSE IF OverlapStart >= OverlapEnd \/ EligibleHalfHours <= 0 THEN NoCharge
        ELSE IF ~MayEstimate THEN Unknown
        ELSE [state |-> "estimated",
              minor |-> RateHalfHourThousandths * EligibleHalfHours,
              billableHalfHours |-> EligibleHalfHours]
    /\ UNCHANGED <<periodStart, periodEnd, supportStart, supportEnd,
                    rateKnown, regionMatches, coverageComplete, retried>>

WithdrawRate ==
    /\ Scenario = "recovery" /\ result.state = "estimated" /\ ~retried
    /\ rateKnown' = FALSE
    /\ result' = Unknown
    /\ retried' = TRUE
    /\ UNCHANGED <<periodStart, periodEnd, supportStart, supportEnd,
                    regionMatches, coverageComplete>>

Reprice ==
    /\ Scenario = "recovery" /\ result.state = "unknown" /\ retried
    /\ rateKnown' = TRUE /\ regionMatches' = TRUE /\ coverageComplete' = TRUE
    /\ result' = [state |-> "pending", minor |-> UnknownRate, billableHalfHours |-> UnknownRate]
    /\ retried' = TRUE
    /\ UNCHANGED <<periodStart, periodEnd, supportStart, supportEnd>>

Next == Calculate \/ WithdrawRate \/ Reprice \/ (result.state # "pending" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

PublishedSound ==
    result.state = "pending"
    \/ result = Unknown
    \/ result = NoCharge
    \/ (result.state = "estimated" /\ GoodRate
        /\ OverlapStart < OverlapEnd
        /\ result.billableHalfHours = EligibleHalfHours
        /\ result.minor = RateHalfHourThousandths * EligibleHalfHours)
HalfOpen == result.state # "estimated" \/ OverlapStart < OverlapEnd
NoUnknownPrice == result.state # "estimated" \/ GoodRate
Recovered == Scenario # "recovery" \/ ~retried \/ result.state = "unknown"
          \/ result.state = "pending"
          \/ (result.state = "estimated" /\ GoodRate)
TypeOK == periodStart \in Nat /\ periodEnd \in Nat
          /\ supportStart \in Nat /\ supportEnd \in Nat
          /\ rateKnown \in BOOLEAN /\ regionMatches \in BOOLEAN
          /\ coverageComplete \in BOOLEAN /\ retried \in BOOLEAN
          /\ result \in [state : {"pending", "unknown", "noCharge", "estimated"},
                         minor : {-1} \cup Nat, billableHalfHours : {-1} \cup Nat]
NotReachedHappy == ~(result.state = "estimated" /\ result.minor = 30000
                           /\ result.billableHalfHours = 48)
NotReachedFailure == ~(result = Unknown /\ Scenario = "failure")
NotReachedEdge == ~(result = NoCharge /\ periodStart = 144)
NotReachedPartial == ~(result.state = "estimated" /\ result.minor = 625
                            /\ result.billableHalfHours = 1)
NotReachedRecovery == ~(Scenario = "recovery" /\ retried /\ result.state = "estimated"
                        /\ result.minor = 30000 /\ result.billableHalfHours = 48)
====
