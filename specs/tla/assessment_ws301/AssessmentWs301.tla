---- MODULE AssessmentWs301 ----
EXTENDS Naturals

CONSTANT Cases
ASSUME Cases \subseteq {"positive", "both", "policyGap", "policyMissing", "policyPresent", "policyGapRecover", "policyYoung", "missingPrice", "badPrice", "stale", "young", "recover"}

VARIABLES scenario, phase, abandoned, policyGap, abortRule, priceAttached, priceFactsValid, reason, factMask,
    evidenceAttached, billingKind, gapEvidenceAttached, gapPriceAttached, gapBillingKind,
    resourceAttached, periodCurrent, scopeValid, gapResourceAttached, gapPeriodCurrent, gapScopeValid,
    sourceReferenceAttached, observedAtAttached, gapSourceReferenceAttached, gapObservedAtAttached
vars == <<scenario, phase, abandoned, policyGap, abortRule, priceAttached, priceFactsValid, reason,
    factMask, evidenceAttached, billingKind, gapEvidenceAttached, gapPriceAttached, gapBillingKind,
    resourceAttached, periodCurrent, scopeValid, gapResourceAttached, gapPeriodCurrent, gapScopeValid,
    sourceReferenceAttached, observedAtAttached, gapSourceReferenceAttached, gapObservedAtAttached>>

Phases == {"ready", "unpriced", "published", "rejected", "noFinding", "accepted", "missing", "recovered"}
AbandonedOutcomes == {"None", "Priced", "NotAssessed", "NotEligible"}
GapOutcomes == {"None", "PolicyGap", "NotAssessed", "NotEligible"}
Reasons == {"none", "missingPrice", "invalidPrice", "stalePeriod", "missingPolicy"}
BillingKinds == {"none", "monthlySavings", "policyGapHygiene", "unassessed"}
\* Abstract input: the incomplete upload is older than the 7-day policy-gap threshold.
UploadOld == scenario \in {"both", "policyGap", "policyGapRecover"}

Init ==
    /\ scenario \in Cases
    /\ phase = "ready"
    /\ abandoned = "None"
    /\ policyGap = "None"
    /\ abortRule = IF scenario \in {"both", "policyGap", "policyGapRecover", "policyYoung"} THEN "absent" ELSE IF scenario = "policyMissing" THEN "unknown" ELSE IF scenario = "policyPresent" THEN "present" ELSE "notApplicable"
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
    /\ UNCHANGED <<scenario, abortRule>>

AssessBoth ==
    /\ scenario = "both"
    /\ abortRule = "absent"
    /\ UploadOld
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
    /\ UNCHANGED <<scenario, abortRule>>

AssessPolicyGap ==
    /\ scenario = "policyGap"
    /\ abortRule = "absent"
    /\ UploadOld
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
    /\ UNCHANGED <<scenario, abortRule>>

AssessMissingPolicyEvidence ==
    /\ scenario = "policyMissing"
    /\ abortRule = "unknown"
    /\ phase = "ready"
    /\ abandoned' = "NotEligible"
    /\ policyGap' = "NotAssessed"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "missingPolicy"
    /\ phase' = "unpriced"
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
    /\ UNCHANGED <<scenario, abortRule>>

AssessPresentPolicyRule ==
    /\ scenario = "policyPresent"
    /\ abortRule = "present"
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
    /\ UNCHANGED <<scenario, abortRule>>

AssessPolicyYoungUpload ==
    /\ scenario = "policyYoung"
    /\ abortRule = "absent"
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
    /\ UNCHANGED <<scenario, abortRule>>

AssessGapRecoveryAccepted ==
    /\ scenario = "policyGapRecover"
    /\ abortRule = "absent"
    /\ UploadOld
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
    /\ UNCHANGED <<scenario, abortRule>>

AssessGapRecoveryMissingEvidence ==
    /\ scenario = "policyGapRecover"
    /\ abortRule = "absent"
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
    /\ abortRule' = "unknown"
    /\ UNCHANGED scenario

AssessGapRecoveryRestored ==
    /\ scenario = "policyGapRecover"
    /\ abortRule = "unknown"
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
    /\ abortRule' = "absent"
    /\ UNCHANGED scenario

AssessBadPrice ==
    /\ scenario = "badPrice"
    /\ phase = "ready"
    /\ abortRule = "notApplicable"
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
    /\ UNCHANGED <<scenario, abortRule>>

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
    /\ UNCHANGED <<scenario, abortRule>>

RetryAcceptedInput ==
    /\ scenario = "recover"
    /\ phase = "rejected"
    /\ abortRule = "notApplicable"
    /\ abandoned' = "None"
    /\ policyGap' = "None"
    /\ priceAttached' = FALSE
    /\ priceFactsValid' = FALSE
    /\ reason' = "none"
    /\ phase' = "ready"
    /\ abortRule' = "notApplicable"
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
    /\ UNCHANGED <<scenario, abortRule>>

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
    /\ UNCHANGED <<scenario, abortRule>>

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
    /\ UNCHANGED <<scenario, abortRule>>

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
    /\ UNCHANGED <<scenario, abortRule>>

TerminalStutter ==
    /\ phase \in {"published", "unpriced", "noFinding", "accepted", "missing", "recovered", "rejected"}
    /\ UNCHANGED vars

Next == AssessPositive \/ AssessBoth \/ AssessPolicyGap \/ AssessMissingPolicyEvidence \/ AssessPresentPolicyRule \/ AssessPolicyYoungUpload \/ AssessGapRecoveryAccepted \/ AssessGapRecoveryMissingEvidence \/ AssessGapRecoveryRestored \/ RejectAfterSuccess \/ RetryAcceptedInput \/ AssessMissingPrice \/ AssessBadPrice \/ RejectStalePeriod \/ RejectYoungEvidence \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ scenario \in Cases
    /\ phase \in Phases
    /\ abandoned \in AbandonedOutcomes
    /\ policyGap \in GapOutcomes
    /\ abortRule \in {"absent", "unknown", "present", "notApplicable"}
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

AllSelectedFactsValid == priceFactsValid = (factMask = 2047)
NoUnprovenSavings == abandoned = "Priced" => priceAttached /\ priceFactsValid /\ factMask = 2047
GapNeverBills == ~gapPriceAttached /\ gapBillingKind # "monthlySavings" /\ (policyGap = "PolicyGap" => gapBillingKind = "policyGapHygiene")
PolicyGapRequiresObservedAbsence == policyGap = "PolicyGap" => abortRule = "absent"
PolicyGapRequiresOldUpload == policyGap = "PolicyGap" => UploadOld
MissingPolicyEvidenceRemainsUnknown == policyGap = "NotAssessed" /\ reason = "missingPolicy" => abortRule = "unknown"
PresentAbortRuleHasNoGap == (scenario = "policyPresent" /\ phase = "noFinding") => policyGap = "NotEligible" /\ abortRule = "present"
ConfirmedGapRetainsEvidenceWithoutBilling == policyGap = "PolicyGap" => gapEvidenceAttached /\ gapBillingKind = "policyGapHygiene" /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
GapNotAssessedRetainsEvidenceWithoutBilling == policyGap = "NotAssessed" => gapEvidenceAttached /\ gapBillingKind = "unassessed" /\ ~gapPriceAttached /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
GapUnassessedNeverBills == gapBillingKind = "unassessed" => policyGap = "NotAssessed" /\ ~gapPriceAttached /\ gapEvidenceAttached /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
SavingsRequireBillingFinding == billingKind = "monthlySavings" => abandoned = "Priced" /\ priceAttached /\ priceFactsValid
UnassessedNeverBills == billingKind = "unassessed" => abandoned = "NotAssessed" /\ ~priceAttached /\ evidenceAttached /\ resourceAttached /\ periodCurrent /\ scopeValid /\ sourceReferenceAttached /\ observedAtAttached
NoNonFindingReport == (phase = "rejected" \/ phase = "ready") => ~priceAttached /\ ~priceFactsValid /\ factMask = 0 /\ ~evidenceAttached /\ billingKind = "none" /\ ~gapEvidenceAttached /\ ~gapPriceAttached /\ gapBillingKind = "none" /\ ~resourceAttached /\ ~periodCurrent /\ ~scopeValid /\ ~sourceReferenceAttached /\ ~observedAtAttached /\ ~gapResourceAttached /\ ~gapPeriodCurrent /\ ~gapScopeValid /\ ~gapSourceReferenceAttached /\ ~gapObservedAtAttached
OnlyFindingsPublished == phase \in {"published", "accepted", "missing", "recovered"} => abandoned # "None" /\ policyGap # "None"
RejectedHasNoPublication == phase = "rejected" => abandoned = "None" /\ policyGap = "None" /\ ~priceAttached
RecoveryPreservesUnpricedBoundary == phase = "unpriced" => ~priceAttached /\ ((abandoned = "NotAssessed" /\ reason \in {"missingPrice", "invalidPrice"}) \/ (scenario = "policyMissing" /\ abandoned = "NotEligible" /\ reason = "missingPolicy" /\ abortRule = "unknown"))
RejectedCallClearsPriorOutput == scenario = "recover" /\ phase = "rejected" => abandoned = "None" /\ policyGap = "None" /\ ~priceAttached /\ ~priceFactsValid

RecoveryCallAcceptsFreshInput == scenario = "recover" /\ phase = "ready" => abandoned = "None" /\ policyGap = "None" /\ ~priceAttached /\ ~priceFactsValid

NoFindingHasNoPrice == phase = "noFinding" => ~priceAttached /\ ~priceFactsValid /\ abandoned = "NotEligible" /\ policyGap = "NotEligible" /\ ~evidenceAttached /\ billingKind = "none" /\ ~gapEvidenceAttached /\ ~gapPriceAttached /\ gapBillingKind = "none" /\ ~resourceAttached /\ ~periodCurrent /\ ~scopeValid /\ ~sourceReferenceAttached /\ ~observedAtAttached /\ ~gapResourceAttached /\ ~gapPeriodCurrent /\ ~gapScopeValid /\ ~gapSourceReferenceAttached /\ ~gapObservedAtAttached

ReachedGapAccepted == scenario = "policyGapRecover" /\ phase = "accepted" /\ abandoned = "NotEligible" /\ policyGap = "PolicyGap" /\ ~priceAttached /\ ~evidenceAttached /\ billingKind = "none" /\ ~resourceAttached /\ ~periodCurrent /\ ~scopeValid /\ ~sourceReferenceAttached /\ ~observedAtAttached /\ gapEvidenceAttached /\ gapBillingKind = "policyGapHygiene" /\ ~gapPriceAttached /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
ReachedGapMissingEvidence == scenario = "policyGapRecover" /\ phase = "missing" /\ abandoned = "NotEligible" /\ policyGap = "NotAssessed" /\ reason = "missingPolicy" /\ ~priceAttached /\ ~evidenceAttached /\ billingKind = "none" /\ ~resourceAttached /\ ~periodCurrent /\ ~scopeValid /\ ~sourceReferenceAttached /\ ~observedAtAttached /\ gapEvidenceAttached /\ gapBillingKind = "unassessed" /\ ~gapPriceAttached /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
ReachedGapRecovered == scenario = "policyGapRecover" /\ phase = "recovered" /\ abandoned = "NotEligible" /\ policyGap = "PolicyGap" /\ ~priceAttached /\ ~evidenceAttached /\ billingKind = "none" /\ ~resourceAttached /\ ~periodCurrent /\ ~scopeValid /\ ~sourceReferenceAttached /\ ~observedAtAttached /\ gapEvidenceAttached /\ gapBillingKind = "policyGapHygiene" /\ ~gapPriceAttached /\ gapResourceAttached /\ gapPeriodCurrent /\ gapScopeValid /\ gapSourceReferenceAttached /\ gapObservedAtAttached
NotReachedGapAccepted == ~ReachedGapAccepted
NotReachedGapMissingEvidence == ~ReachedGapMissingEvidence
NotReachedGapRecovered == ~ReachedGapRecovered
PolicyGapRecoveryScenario == scenario = "policyGapRecover"

====
