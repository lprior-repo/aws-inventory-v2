---- MODULE AssessmentWs301 ----
EXTENDS Naturals

CONSTANT Cases
ASSUME Cases \subseteq {"positive", "both", "policyGap", "policyGapRecover", "missingPrice", "badPrice", "stale", "young", "recover"}

VARIABLES scenario, phase, abandoned, policyGap, priceAttached, priceFactsValid, reason, factMask,
    evidenceAttached, billingKind, gapEvidenceAttached, gapPriceAttached, gapBillingKind,
    resourceAttached, periodCurrent, scopeValid, gapResourceAttached, gapPeriodCurrent, gapScopeValid,
    sourceReferenceAttached, observedAtAttached, gapSourceReferenceAttached, gapObservedAtAttached
vars == <<scenario, phase, abandoned, policyGap, priceAttached, priceFactsValid, reason,
    factMask, evidenceAttached, billingKind, gapEvidenceAttached, gapPriceAttached, gapBillingKind,
    resourceAttached, periodCurrent, scopeValid, gapResourceAttached, gapPeriodCurrent, gapScopeValid,
    sourceReferenceAttached, observedAtAttached, gapSourceReferenceAttached, gapObservedAtAttached>>

Phases == {"ready", "unpriced", "published", "rejected", "noFinding", "accepted", "missing", "recovered"}
AbandonedOutcomes == {"None", "Priced", "NotAssessed", "NotEligible"}
GapOutcomes == {"None", "PolicyGap", "NotAssessed", "NotEligible"}
Reasons == {"none", "missingPrice", "invalidPrice", "stalePeriod", "missingPolicy"}
BillingKinds == {"none", "monthlySavings", "policyGapHygiene", "unassessed"}

Init ==
    /\ scenario \in Cases
    /\ phase = "ready"
    /\ abandoned = "None"
    /\ policyGap = "None"
    /\ priceAttached = FALSE
    /\ priceFactsValid = FALSE
    /\ factMask = 0
    /\ reason = "none"
    /\ evidenceAttached = FALSE
    /\ billingKind = "none"
    /\ gapEvidenceAttached = FALSE
    /\ gapPriceAttached = FALSE
    /\ gapBillingKind = "none"
    /\ resourceAttached = FALSE
    /\ periodCurrent = FALSE
    /\ scopeValid = FALSE
    /\ gapResourceAttached = FALSE
    /\ gapPeriodCurrent = FALSE
    /\ gapScopeValid = FALSE
    /\ sourceReferenceAttached = FALSE
    /\ observedAtAttached = FALSE
    /\ gapSourceReferenceAttached = FALSE
    /\ gapObservedAtAttached = FALSE

AssessPositive ==
    /\ scenario \in {"positive", "recover"}
    /\ phase = "ready"
    /\ abandoned' = "Priced"
    /\ policyGap' = "NotEligible"
    /\ priceAttached' = TRUE
    /\ priceFactsValid' = TRUE
    /\ reason' = "none"
    /\ phase' = "published"
    /\ factMask' = 2047
    /\ evidenceAttached' = TRUE
    /\ billingKind' = "monthlySavings"
    /\ resourceAttached' = TRUE
    /\ periodCurrent' = TRUE
    /\ scopeValid' = TRUE
    /\ sourceReferenceAttached' = TRUE
    /\ observedAtAttached' = TRUE
    /\ gapEvidenceAttached' = FALSE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "none"
    /\ gapResourceAttached' = FALSE
    /\ gapPeriodCurrent' = FALSE
    /\ gapScopeValid' = FALSE
    /\ gapSourceReferenceAttached' = FALSE
    /\ gapObservedAtAttached' = FALSE
    /\ UNCHANGED scenario

AssessBoth ==
    /\ scenario = "both"
    /\ phase = "ready"
    /\ abandoned' = "Priced"
    /\ policyGap' = "PolicyGap"
    /\ priceAttached' = TRUE
    /\ priceFactsValid' = TRUE
    /\ reason' = "none"
    /\ phase' = "published"
    /\ factMask' = 2047
    /\ evidenceAttached' = TRUE
    /\ billingKind' = "monthlySavings"
    /\ resourceAttached' = TRUE
    /\ periodCurrent' = TRUE
    /\ scopeValid' = TRUE
    /\ sourceReferenceAttached' = TRUE
    /\ observedAtAttached' = TRUE
    /\ gapEvidenceAttached' = TRUE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "policyGapHygiene"
    /\ gapResourceAttached' = TRUE
    /\ gapPeriodCurrent' = TRUE
    /\ gapScopeValid' = TRUE
    /\ gapSourceReferenceAttached' = TRUE
    /\ gapObservedAtAttached' = TRUE
    /\ UNCHANGED scenario

AssessPolicyGap ==
    /\ scenario = "policyGap"
    /\ phase = "ready"
    /\ abandoned' = "NotEligible"
    /\ policyGap' = "PolicyGap"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "none"
    /\ phase' = "published"
    /\ factMask' = 0
    /\ evidenceAttached' = FALSE
    /\ billingKind' = "none"
    /\ resourceAttached' = FALSE
    /\ periodCurrent' = FALSE
    /\ scopeValid' = FALSE
    /\ sourceReferenceAttached' = FALSE
    /\ observedAtAttached' = FALSE
    /\ gapEvidenceAttached' = TRUE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "policyGapHygiene"
    /\ gapResourceAttached' = TRUE
    /\ gapPeriodCurrent' = TRUE
    /\ gapScopeValid' = TRUE
    /\ gapSourceReferenceAttached' = TRUE
    /\ gapObservedAtAttached' = TRUE
    /\ UNCHANGED scenario

AssessGapRecoveryAccepted ==
    /\ scenario = "policyGapRecover"
    /\ phase = "ready"
    /\ abandoned' = "NotEligible"
    /\ policyGap' = "PolicyGap"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "none"
    /\ phase' = "accepted"
    /\ factMask' = 0
    /\ evidenceAttached' = FALSE
    /\ billingKind' = "none"
    /\ resourceAttached' = FALSE
    /\ periodCurrent' = FALSE
    /\ scopeValid' = FALSE
    /\ sourceReferenceAttached' = FALSE
    /\ observedAtAttached' = FALSE
    /\ gapEvidenceAttached' = TRUE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "policyGapHygiene"
    /\ gapResourceAttached' = TRUE
    /\ gapPeriodCurrent' = TRUE
    /\ gapScopeValid' = TRUE
    /\ gapSourceReferenceAttached' = TRUE
    /\ gapObservedAtAttached' = TRUE
    /\ UNCHANGED scenario

AssessGapRecoveryMissingEvidence ==
    /\ scenario = "policyGapRecover"
    /\ phase = "accepted"
    /\ abandoned' = "NotEligible"
    /\ policyGap' = "NotAssessed"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "missingPolicy"
    /\ phase' = "missing"
    /\ factMask' = 0
    /\ evidenceAttached' = FALSE
    /\ billingKind' = "none"
    /\ resourceAttached' = FALSE
    /\ periodCurrent' = FALSE
    /\ scopeValid' = FALSE
    /\ sourceReferenceAttached' = FALSE
    /\ observedAtAttached' = FALSE
    /\ gapEvidenceAttached' = TRUE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "unassessed"
    /\ gapResourceAttached' = TRUE
    /\ gapPeriodCurrent' = TRUE
    /\ gapScopeValid' = TRUE
    /\ gapSourceReferenceAttached' = TRUE
    /\ gapObservedAtAttached' = TRUE
    /\ UNCHANGED scenario

AssessGapRecoveryRestored ==
    /\ scenario = "policyGapRecover"
    /\ phase = "missing"
    /\ abandoned' = "NotEligible"
    /\ policyGap' = "PolicyGap"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "none"
    /\ phase' = "recovered"
    /\ factMask' = 0
    /\ evidenceAttached' = FALSE
    /\ billingKind' = "none"
    /\ resourceAttached' = FALSE
    /\ periodCurrent' = FALSE
    /\ scopeValid' = FALSE
    /\ sourceReferenceAttached' = FALSE
    /\ observedAtAttached' = FALSE
    /\ gapEvidenceAttached' = TRUE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "policyGapHygiene"
    /\ gapResourceAttached' = TRUE
    /\ gapPeriodCurrent' = TRUE
    /\ gapScopeValid' = TRUE
    /\ gapSourceReferenceAttached' = TRUE
    /\ gapObservedAtAttached' = TRUE
    /\ UNCHANGED scenario

AssessBadPrice ==
    /\ scenario = "badPrice"
    /\ phase = "ready"
    /\ abandoned' = "NotAssessed"
    /\ policyGap' = "NotEligible"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "invalidPrice"
    /\ phase' = "unpriced"
    /\ factMask' = 2043
    /\ evidenceAttached' = TRUE
    /\ billingKind' = "unassessed"
    /\ resourceAttached' = TRUE
    /\ periodCurrent' = TRUE
    /\ scopeValid' = TRUE
    /\ sourceReferenceAttached' = TRUE
    /\ observedAtAttached' = TRUE
    /\ gapEvidenceAttached' = FALSE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "none"
    /\ gapResourceAttached' = FALSE
    /\ gapPeriodCurrent' = FALSE
    /\ gapScopeValid' = FALSE
    /\ gapSourceReferenceAttached' = FALSE
    /\ gapObservedAtAttached' = FALSE
    /\ UNCHANGED scenario

RejectAfterSuccess ==
    /\ scenario = "recover"
    /\ phase = "published"
    /\ abandoned' = "None"
    /\ policyGap' = "None"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "stalePeriod"
    /\ phase' = "rejected"
    /\ factMask' = 0
    /\ evidenceAttached' = FALSE
    /\ billingKind' = "none"
    /\ resourceAttached' = FALSE
    /\ periodCurrent' = FALSE
    /\ scopeValid' = FALSE
    /\ sourceReferenceAttached' = FALSE
    /\ observedAtAttached' = FALSE
    /\ gapEvidenceAttached' = FALSE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "none"
    /\ gapResourceAttached' = FALSE
    /\ gapPeriodCurrent' = FALSE
    /\ gapScopeValid' = FALSE
    /\ gapSourceReferenceAttached' = FALSE
    /\ gapObservedAtAttached' = FALSE
    /\ UNCHANGED scenario

RetryAcceptedInput ==
    /\ scenario = "recover"
    /\ phase = "rejected"
    /\ abandoned' = "None"
    /\ policyGap' = "None"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "none"
    /\ phase' = "ready"
    /\ factMask' = 0
    /\ evidenceAttached' = FALSE
    /\ billingKind' = "none"
    /\ resourceAttached' = FALSE
    /\ periodCurrent' = FALSE
    /\ scopeValid' = FALSE
    /\ sourceReferenceAttached' = FALSE
    /\ observedAtAttached' = FALSE
    /\ gapEvidenceAttached' = FALSE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "none"
    /\ gapResourceAttached' = FALSE
    /\ gapPeriodCurrent' = FALSE
    /\ gapScopeValid' = FALSE
    /\ gapSourceReferenceAttached' = FALSE
    /\ gapObservedAtAttached' = FALSE
    /\ UNCHANGED scenario

AssessMissingPrice ==
    /\ scenario = "missingPrice"
    /\ phase = "ready"
    /\ abandoned' = "NotAssessed"
    /\ policyGap' = "NotEligible"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "missingPrice"
    /\ phase' = "unpriced"
    /\ factMask' = 0
    /\ evidenceAttached' = TRUE
    /\ billingKind' = "unassessed"
    /\ resourceAttached' = TRUE
    /\ periodCurrent' = TRUE
    /\ scopeValid' = TRUE
    /\ sourceReferenceAttached' = TRUE
    /\ observedAtAttached' = TRUE
    /\ gapEvidenceAttached' = FALSE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "none"
    /\ gapResourceAttached' = FALSE
    /\ gapPeriodCurrent' = FALSE
    /\ gapScopeValid' = FALSE
    /\ gapSourceReferenceAttached' = FALSE
    /\ gapObservedAtAttached' = FALSE
    /\ UNCHANGED scenario

RejectStalePeriod ==
    /\ scenario = "stale"
    /\ phase = "ready"
    /\ abandoned' = abandoned
    /\ policyGap' = policyGap
    /\ priceAttached' = priceAttached
    /\ priceFactsValid' = priceFactsValid
    /\ reason' = "stalePeriod"
    /\ phase' = "rejected"
    /\ factMask' = factMask
    /\ evidenceAttached' = evidenceAttached
    /\ billingKind' = billingKind
    /\ resourceAttached' = resourceAttached
    /\ periodCurrent' = periodCurrent
    /\ scopeValid' = scopeValid
    /\ gapEvidenceAttached' = gapEvidenceAttached
    /\ gapPriceAttached' = gapPriceAttached
    /\ gapBillingKind' = gapBillingKind
    /\ gapResourceAttached' = gapResourceAttached
    /\ gapPeriodCurrent' = gapPeriodCurrent
    /\ gapScopeValid' = gapScopeValid
    /\ sourceReferenceAttached' = sourceReferenceAttached
    /\ observedAtAttached' = observedAtAttached
    /\ gapSourceReferenceAttached' = gapSourceReferenceAttached
    /\ gapObservedAtAttached' = gapObservedAtAttached
    /\ UNCHANGED scenario

RejectYoungEvidence ==
    /\ scenario = "young"
    /\ phase = "ready"
    /\ abandoned' = "NotEligible"
    /\ policyGap' = "NotEligible"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "none"
    /\ phase' = "noFinding"
    /\ factMask' = 0
    /\ evidenceAttached' = FALSE
    /\ billingKind' = "none"
    /\ resourceAttached' = FALSE
    /\ periodCurrent' = FALSE
    /\ scopeValid' = FALSE
    /\ sourceReferenceAttached' = FALSE
    /\ observedAtAttached' = FALSE
    /\ gapEvidenceAttached' = FALSE
    /\ gapPriceAttached' = FALSE
    /\ gapBillingKind' = "none"
    /\ gapResourceAttached' = FALSE
    /\ gapPeriodCurrent' = FALSE
    /\ gapScopeValid' = FALSE
    /\ gapSourceReferenceAttached' = FALSE
    /\ gapObservedAtAttached' = FALSE
    /\ UNCHANGED scenario

Next == AssessPositive \/ AssessBoth \/ AssessPolicyGap \/ AssessGapRecoveryAccepted \/ AssessGapRecoveryMissingEvidence \/ AssessGapRecoveryRestored \/ RejectAfterSuccess \/ RetryAcceptedInput \/ AssessMissingPrice \/ AssessBadPrice \/ RejectStalePeriod \/ RejectYoungEvidence
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ scenario \in Cases
    /\ phase \in Phases
    /\ abandoned \in AbandonedOutcomes
    /\ policyGap \in GapOutcomes
    /\ priceAttached \in BOOLEAN
    /\ priceFactsValid \in BOOLEAN
    /\ factMask \in 0..2047
    /\ reason \in Reasons
    /\ evidenceAttached \in BOOLEAN
    /\ billingKind \in BillingKinds
    /\ gapEvidenceAttached \in BOOLEAN
    /\ gapPriceAttached \in BOOLEAN
    /\ gapBillingKind \in BillingKinds
    /\ resourceAttached \in BOOLEAN
    /\ periodCurrent \in BOOLEAN
    /\ scopeValid \in BOOLEAN
    /\ gapResourceAttached \in BOOLEAN
    /\ gapPeriodCurrent \in BOOLEAN
    /\ gapScopeValid \in BOOLEAN
    /\ sourceReferenceAttached \in BOOLEAN
    /\ observedAtAttached \in BOOLEAN
    /\ gapSourceReferenceAttached \in BOOLEAN
    /\ gapObservedAtAttached \in BOOLEAN

\* Bits 0..10 abstract the eleven production facts in ResolvedRateFacts.
AllSelectedFactsValid == priceFactsValid = (factMask = 2047)
NoUnprovenSavings == abandoned = "Priced" => priceAttached /\ priceFactsValid /\ factMask = 2047
GapNeverBills == ~gapPriceAttached /\ gapBillingKind # "monthlySavings" /\ (policyGap = "PolicyGap" => gapBillingKind = "policyGapHygiene")
ConfirmedGapRetainsEvidenceWithoutBilling == policyGap = "PolicyGap" => gapEvidenceAttached /\ gapBillingKind = "policyGapHygiene" /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
GapNotAssessedRetainsEvidenceWithoutBilling == policyGap = "NotAssessed" => gapEvidenceAttached /\ gapBillingKind = "unassessed" /\ ~gapPriceAttached /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
GapUnassessedNeverBills == gapBillingKind = "unassessed" => policyGap = "NotAssessed" /\ ~gapPriceAttached /\ gapEvidenceAttached /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
SavingsRequireBillingFinding == billingKind = "monthlySavings" => abandoned = "Priced" /\ priceAttached /\ priceFactsValid
UnassessedNeverBills == billingKind = "unassessed" => abandoned = "NotAssessed" /\ ~priceAttached /\ evidenceAttached /\ resourceAttached /\ periodCurrent /\ scopeValid /\ sourceReferenceAttached /\ observedAtAttached
NoNonFindingReport == (phase = "rejected" \/ phase = "ready") => ~priceAttached /\ ~priceFactsValid /\ factMask = 0 /\ ~evidenceAttached /\ billingKind = "none" /\ ~gapEvidenceAttached /\ ~gapPriceAttached /\ gapBillingKind = "none" /\ ~resourceAttached /\ ~periodCurrent /\ ~scopeValid /\ ~sourceReferenceAttached /\ ~observedAtAttached /\ ~gapResourceAttached /\ ~gapPeriodCurrent /\ ~gapScopeValid /\ ~gapSourceReferenceAttached /\ ~gapObservedAtAttached
OnlyFindingsPublished == phase \in {"published", "accepted", "missing", "recovered"} => abandoned # "None" /\ policyGap # "None"
RejectedHasNoPublication == phase = "rejected" => abandoned = "None" /\ policyGap = "None" /\ ~priceAttached
RecoveryPreservesUnpricedBoundary == phase = "unpriced" => abandoned = "NotAssessed" /\ ~priceAttached /\ reason \in {"missingPrice", "invalidPrice"}
RejectedCallClearsPriorOutput == scenario = "recover" /\ phase = "rejected" => abandoned = "None" /\ policyGap = "None" /\ ~priceAttached /\ ~priceFactsValid

RecoveryCallAcceptsFreshInput == scenario = "recover" /\ phase = "ready" => abandoned = "None" /\ policyGap = "None" /\ ~priceAttached /\ ~priceFactsValid

NoFindingHasNoPrice == phase = "noFinding" => ~priceAttached /\ ~priceFactsValid /\ abandoned = "NotEligible" /\ policyGap = "NotEligible" /\ ~evidenceAttached /\ billingKind = "none" /\ ~gapEvidenceAttached /\ ~gapPriceAttached /\ gapBillingKind = "none" /\ ~resourceAttached /\ ~periodCurrent /\ ~scopeValid /\ ~sourceReferenceAttached /\ ~observedAtAttached /\ ~gapResourceAttached /\ ~gapPeriodCurrent /\ ~gapScopeValid /\ ~gapSourceReferenceAttached /\ ~gapObservedAtAttached

ReachedGapAccepted == scenario = "policyGapRecover" /\ phase = "accepted" /\ abandoned = "NotEligible" /\ policyGap = "PolicyGap" /\ ~priceAttached /\ ~evidenceAttached /\ billingKind = "none" /\ gapEvidenceAttached /\ gapBillingKind = "policyGapHygiene" /\ ~gapPriceAttached /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
ReachedGapMissingEvidence == scenario = "policyGapRecover" /\ phase = "missing" /\ abandoned = "NotEligible" /\ policyGap = "NotAssessed" /\ reason = "missingPolicy" /\ ~priceAttached /\ ~evidenceAttached /\ billingKind = "none" /\ gapEvidenceAttached /\ gapBillingKind = "unassessed" /\ ~gapPriceAttached /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
ReachedGapRecovered == scenario = "policyGapRecover" /\ phase = "recovered" /\ abandoned = "NotEligible" /\ policyGap = "PolicyGap" /\ ~priceAttached /\ ~evidenceAttached /\ billingKind = "none" /\ gapEvidenceAttached /\ gapBillingKind = "policyGapHygiene" /\ ~gapPriceAttached /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
NotReachedGapAccepted == ~ReachedGapAccepted
NotReachedGapMissingEvidence == ~ReachedGapMissingEvidence
NotReachedGapRecovered == ~ReachedGapRecovered
PolicyGapRecoveryScenario == scenario = "policyGapRecover"

====
