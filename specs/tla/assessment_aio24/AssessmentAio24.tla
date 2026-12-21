---- MODULE AssessmentAio24 ----
EXTENDS Naturals, FiniteSets

VARIABLES phase, scenario, enrollmentState, boundaryPassed, supportEnd, minorSupportEnd, usageEnd, minorUpgradeEnd, priced, published, lastAccepted, attempt, substep, sourceDate, rateEffectiveStart, publishedSourceDate, publishedRateEffectiveStart, hasTotal, chargeCount
vars == <<phase, scenario, enrollmentState, boundaryPassed, supportEnd, minorSupportEnd, usageEnd, minorUpgradeEnd, priced, published, lastAccepted, attempt, substep, sourceDate, rateEffectiveStart, publishedSourceDate, publishedRateEffectiveStart, hasTotal, chargeCount>>

Phases == {"ready", "checking", "priced", "published", "conditional", "not-eligible", "rejected"}
EnrollmentStates == {"none", "enrolled", "not-enrolled", "unknown"}
Scenarios == {"none", "happy", "unknown-enrollment", "not-enrolled",
              "before-boundary", "pre-boundary-no-charge", "edge", "support-end", "undercovered", "tier-gap", "rate-gap",
              "wrong-tier", "bad-item", "recovery", "disconnected", "bounded",
              "inclusive-support-end", "date-break", "minor-upgrade-edge", "minor-upgrade-boundary",
              "minor-support-end"}
InitialScenarios == {"happy", "not-enrolled", "before-boundary", "pre-boundary-no-charge", "support-end", "undercovered",
                     "tier-gap", "rate-gap", "wrong-tier", "bad-item", "edge", "disconnected", "bounded",
                     "inclusive-support-end", "date-break", "minor-upgrade-edge", "minor-upgrade-boundary",
                     "minor-support-end"}
PricableScenarios == {"happy", "recovery", "edge", "inclusive-support-end", "minor-upgrade-edge",
                     "minor-upgrade-boundary", "minor-support-end"}

Init ==
  /\ phase = "ready"
  /\ scenario = "none"
  /\ enrollmentState = "none"
  /\ boundaryPassed = TRUE
  /\ supportEnd = 20290630
  /\ minorSupportEnd = 0
  /\ usageEnd = 20290630
  /\ minorUpgradeEnd = 0
  /\ priced = FALSE
  /\ published = FALSE
  /\ lastAccepted = FALSE
  /\ attempt = 0
  /\ substep = 0
  /\ sourceDate = 20261217
  /\ rateEffectiveStart = 20260301
  /\ publishedSourceDate = 0
  /\ publishedRateEffectiveStart = 0
  /\ hasTotal = FALSE
  /\ chargeCount = 0

Begin(s) ==
  /\ phase = "ready"
  /\ s \in InitialScenarios
  /\ phase' = "checking"
  /\ scenario' = s
  /\ enrollmentState' = IF s = "not-enrolled" THEN "not-enrolled" ELSE "enrolled"
  /\ boundaryPassed' = (s # "before-boundary" /\ s # "pre-boundary-no-charge")
  /\ supportEnd' = 20290630
  /\ usageEnd' = IF s = "pre-boundary-no-charge" THEN 20271231
                 ELSE IF s = "support-end" THEN 20290701
                 ELSE IF s = "date-break" THEN 20290702
                 ELSE IF s \in {"minor-support-end", "minor-upgrade-boundary"} THEN 20290630
                 ELSE IF s = "minor-upgrade-edge" THEN 20271231
                 ELSE 20290630
  /\ minorSupportEnd' = IF s = "minor-support-end" THEN 20271230 ELSE 0
  /\ minorUpgradeEnd' = IF s \in {"minor-upgrade-edge", "minor-upgrade-boundary"} THEN 20271231 ELSE 0
  /\ priced' = FALSE
  /\ published' = FALSE
  /\ hasTotal' = FALSE
  /\ chargeCount' = 0
  /\ attempt' = 1
  /\ substep' = 1
  /\ UNCHANGED <<lastAccepted, sourceDate, rateEffectiveStart, publishedSourceDate, publishedRateEffectiveStart>>

BeginUnknownEnrollment ==
  /\ phase = "published"
  /\ scenario = "happy"
  /\ published
  /\ lastAccepted
  /\ phase' = "checking"
  /\ scenario' = "unknown-enrollment"
  /\ enrollmentState' = "unknown"
  /\ priced' = FALSE
  /\ published' = FALSE
  /\ hasTotal' = FALSE
  /\ chargeCount' = 0
  /\ attempt' = 2
  /\ substep' = 2
  /\ UNCHANGED <<boundaryPassed, supportEnd, minorSupportEnd, usageEnd, minorUpgradeEnd, lastAccepted, sourceDate, rateEffectiveStart, publishedSourceDate, publishedRateEffectiveStart>>

BeginRecovery ==
  /\ phase = "conditional"
  /\ scenario = "unknown-enrollment"
  /\ phase' = "checking"
  /\ scenario' = "recovery"
  /\ enrollmentState' = "enrolled"
  /\ priced' = FALSE
  /\ published' = FALSE
  /\ hasTotal' = FALSE
  /\ chargeCount' = 0
  /\ attempt' = 3
  /\ substep' = 3
  /\ UNCHANGED <<boundaryPassed, supportEnd, minorSupportEnd, usageEnd, minorUpgradeEnd, lastAccepted, sourceDate, rateEffectiveStart, publishedSourceDate, publishedRateEffectiveStart>>

Evaluate ==
  /\ phase = "checking"
  /\ IF enrollmentState = "unknown"
        THEN /\ phase' = "conditional"
             /\ priced' = FALSE
             /\ published' = FALSE
        ELSE IF enrollmentState = "not-enrolled"
        THEN /\ phase' = "not-eligible"
             /\ priced' = FALSE
             /\ published' = FALSE
        ELSE IF scenario \in PricableScenarios /\ boundaryPassed /\ usageEnd <= supportEnd
        THEN /\ phase' = "priced"
             /\ priced' = TRUE
             /\ published' = FALSE
      ELSE IF scenario = "bounded"
        THEN /\ phase' = "rejected"
             /\ priced' = FALSE
             /\ published' = FALSE
           ELSE /\ phase' = "conditional"
                /\ priced' = FALSE
                /\ published' = FALSE
  /\ hasTotal' = FALSE
  /\ chargeCount' = 0
  /\ UNCHANGED <<scenario, enrollmentState, boundaryPassed, supportEnd, minorSupportEnd, usageEnd, minorUpgradeEnd, lastAccepted, attempt, substep, sourceDate, rateEffectiveStart, publishedSourceDate, publishedRateEffectiveStart>>

Publish ==
  /\ phase = "priced"
  /\ priced
  /\ ~published
  /\ phase' = "published"
  /\ published' = TRUE
  /\ hasTotal' = TRUE
  /\ chargeCount' = 1
  /\ lastAccepted' = TRUE
  /\ publishedSourceDate' = sourceDate
  /\ publishedRateEffectiveStart' = rateEffectiveStart
  /\ UNCHANGED <<scenario, enrollmentState, boundaryPassed, priced, minorSupportEnd, supportEnd, usageEnd, minorUpgradeEnd, attempt, substep, sourceDate, rateEffectiveStart>>

Terminal ==
   /\ phase \in {"published", "conditional", "not-eligible", "rejected"}
   /\ UNCHANGED vars

Next == \E s \in InitialScenarios : Begin(s)
        \/ BeginUnknownEnrollment \/ BeginRecovery \/ Evaluate \/ Publish \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ scenario \in Scenarios
  /\ enrollmentState \in EnrollmentStates
  /\ boundaryPassed \in BOOLEAN
  /\ supportEnd = 20290630
  /\ usageEnd \in {20271231, 20290630, 20290701, 20290702}
  /\ minorSupportEnd \in {0, 20271230}
  /\ minorUpgradeEnd \in {0, 20271231}
  /\ priced \in BOOLEAN
  /\ published \in BOOLEAN
  /\ lastAccepted \in BOOLEAN
  /\ attempt \in 0..3
  /\ substep \in 0..3
  /\ sourceDate = 20261217
  /\ rateEffectiveStart = 20260301
  /\ publishedSourceDate \in {0, 20261217}
  /\ publishedRateEffectiveStart \in {0, 20260301}
  /\ hasTotal \in BOOLEAN
  /\ chargeCount \in 0..3

PublicationDateIsNotRateEffectiveStart ==
  published => publishedSourceDate = sourceDate
    /\ publishedRateEffectiveStart = rateEffectiveStart
    /\ publishedSourceDate # publishedRateEffectiveStart
NoChargeWithoutEvidence == priced => scenario \in PricableScenarios
EnrollmentDispositionMatchesScenario ==
  /\ (scenario = "unknown-enrollment" => enrollmentState = "unknown")
  /\ (scenario = "not-enrolled" => enrollmentState = "not-enrolled")
  /\ (scenario \in PricableScenarios => enrollmentState = "enrolled")
BoundaryEvidenceRequired == priced => boundaryPassed
NoPartialAssessmentPublication == hasTotal = (chargeCount > 0) /\ hasTotal = published
UnknownEnrollmentHasNoPublishedAmount == scenario = "unknown-enrollment" => ~hasTotal /\ chargeCount = 0 /\ ~published
UnknownEnrollmentNeverPriced == scenario = "unknown-enrollment" => ~priced /\ ~published
NotEligibleNeverPriced == scenario = "not-enrolled" => ~priced /\ ~published
NoChargeBeyondMajorFeeHorizon == priced => usageEnd <= supportEnd
MinorUpgradeDoesNotEndMajorFeeHorizon ==
  /\ (priced /\ scenario \in {"minor-upgrade-edge", "minor-upgrade-boundary", "minor-support-end"}
      => usageEnd <= supportEnd)
  /\ (scenario = "minor-upgrade-edge" =>
      minorUpgradeEnd = 20271231 /\ supportEnd = 20290630 /\ usageEnd = 20271231)
  /\ (scenario = "minor-upgrade-boundary" =>
      minorUpgradeEnd = 20271231 /\ supportEnd = 20290630 /\ usageEnd = 20290630)
  /\ (scenario = "minor-support-end" =>
      minorSupportEnd = 20271230 /\ supportEnd = 20290630 /\ usageEnd = 20290630)
NoStaleOrPartialPublication ==
  (phase = "checking" /\ attempt > 1) =>
    ~published /\ ~priced /\ ~hasTotal /\ chargeCount = 0
NoPublicationWithoutPrice == published => priced
EligiblePublicationHasRealEvidence == published => scenario \in PricableScenarios /\ priced
UnknownEnrollmentDoesNotEraseHistory == scenario = "unknown-enrollment" => lastAccepted
RecoveryClearsAdverseState == scenario = "recovery" =>
  (phase = "checking" => ~published /\ ~priced /\ ~hasTotal /\ chargeCount = 0)
NoChargeBeforeBoundary == ~boundaryPassed => ~priced /\ ~published /\ ~hasTotal /\ chargeCount = 0
NoChargeAfterSupportEnd == scenario = "support-end" => ~priced /\ ~published
NoChargeOnOrAfterRateDateGap == scenario = "rate-gap" => ~priced /\ ~published
NoChargeOnOrAfterTierGap == scenario = "tier-gap" => ~priced /\ ~published
NoChargeOnOrAfterDateBreak == scenario = "date-break" => ~priced /\ ~published
NoRepublishDuringEvidenceReplacement == substep > 1 /\ phase = "checking" =>
  ~published /\ ~priced /\ ~hasTotal /\ chargeCount = 0

InclusiveSupportEndOutcome == phase = "published" /\ scenario = "inclusive-support-end" /\ priced /\ published
NotReachedInclusiveSupportEnd == ~InclusiveSupportEndOutcome
HappyOutcome == phase = "published" /\ scenario = "happy" /\ priced /\ published
  /\ hasTotal /\ chargeCount = 1
UnknownEnrollmentOutcome == phase = "conditional" /\ scenario = "unknown-enrollment" /\ lastAccepted /\ ~priced /\ ~published /\ ~hasTotal /\ chargeCount = 0
NotEnrolledOutcome == phase = "not-eligible" /\ scenario = "not-enrolled" /\ ~priced
BeforeBoundaryOutcome == phase = "conditional" /\ scenario = "before-boundary" /\ ~boundaryPassed /\ ~priced /\ ~published
  /\ ~hasTotal /\ chargeCount = 0
NoChargeBeforeBoundaryOutcome == phase = "conditional" /\ scenario = "pre-boundary-no-charge"
  /\ enrollmentState = "enrolled" /\ ~boundaryPassed /\ ~priced /\ ~published
  /\ ~hasTotal /\ chargeCount = 0
UndercoveredOutcome == phase = "conditional" /\ scenario = "undercovered" /\ ~priced /\ ~published
WrongTierOutcome == phase = "conditional" /\ scenario = "wrong-tier" /\ ~priced /\ ~published
BadItemOutcome == phase = "conditional" /\ scenario = "bad-item" /\ ~priced /\ ~published
DisconnectedOutcome == phase = "conditional" /\ scenario = "disconnected" /\ ~priced
BoundedOutcome == phase = "rejected" /\ scenario = "bounded" /\ attempt = 1 /\ ~priced
RecoveryOutcome == phase = "published" /\ scenario = "recovery" /\ attempt = 3 /\ priced /\ published /\ lastAccepted
  /\ hasTotal /\ chargeCount = 1
EdgeOutcome == phase = "published" /\ scenario = "edge" /\ priced
MinorUpgradeEdgeOutcome == phase = "published" /\ scenario = "minor-upgrade-edge" /\ priced /\
  minorUpgradeEnd = 20271231 /\ usageEnd = 20271231
NotReachedMinorUpgradeEdge == ~MinorUpgradeEdgeOutcome
MinorUpgradeBoundaryOutcome == phase = "published" /\ scenario = "minor-upgrade-boundary" /\ priced /\
  minorUpgradeEnd = 20271231 /\ usageEnd = 20290630
NotReachedMinorUpgradeBoundary == ~MinorUpgradeBoundaryOutcome

MinorSupportEndOutcome == phase = "published" /\ scenario = "minor-support-end" /\ priced /\
  minorSupportEnd = 20271230 /\ usageEnd = 20290630 /\ supportEnd = 20290630
NotReachedMinorSupportEnd == ~MinorSupportEndOutcome

NotReachedHappy == ~HappyOutcome
NotReachedNotEnrolled == ~NotEnrolledOutcome
NotReachedBeforeBoundary == ~BeforeBoundaryOutcome
NotReachedNoChargeBeforeBoundary == ~NoChargeBeforeBoundaryOutcome

SupportEndOutcome == phase = "conditional" /\ scenario = "support-end" /\ ~priced /\ ~published
DateBreakOutcome == phase = "conditional" /\ scenario = "date-break" /\ ~priced /\ ~published
NotReachedDateBreak == ~DateBreakOutcome
NotReachedSupportEnd == ~SupportEndOutcome
NotReachedUndercovered == ~UndercoveredOutcome

TierGapOutcome == phase = "conditional" /\ scenario = "tier-gap" /\ ~priced /\ ~published
NotReachedTierGap == ~TierGapOutcome
RateGapOutcome == phase = "conditional" /\ scenario = "rate-gap" /\ ~priced /\ ~published
NotReachedRateGap == ~RateGapOutcome
NotReachedWrongTier == ~WrongTierOutcome
NotReachedBadItem == ~BadItemOutcome
NotReachedDisconnected == ~DisconnectedOutcome
NotReachedBounded == ~BoundedOutcome
NotReachedRecovery == ~RecoveryOutcome
NotReachedEdge == ~EdgeOutcome
NotReachedUnknownEnrollment == ~UnknownEnrollmentOutcome
====
