---- MODULE AssessmentWs301 ----
EXTENDS Naturals

CONSTANT Cases
ASSUME Cases = {"positive", "policyGap", "missingPrice", "badPrice", "stale", "young", "recover"}

VARIABLES scenario, phase, abandoned, policyGap, priceAttached, priceFactsValid, reason, factMask
vars == <<scenario, phase, abandoned, policyGap, priceAttached, priceFactsValid, reason, factMask>>

Phases == {"ready", "unpriced", "published", "rejected", "noFinding"}
AbandonedOutcomes == {"None", "Priced", "NotAssessed", "NotEligible"}
GapOutcomes == {"None", "PolicyGap", "NotEligible"}
Reasons == {"none", "missingPrice", "invalidPrice", "stalePeriod"}

Init ==
    /\ scenario \in Cases
    /\ phase = "ready"
    /\ abandoned = "None"
    /\ policyGap = "None"
    /\ priceAttached = FALSE
    /\ priceFactsValid = FALSE
    /\ factMask = 0
    /\ reason = "none"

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
    /\ UNCHANGED scenario

Next == AssessPositive \/ AssessPolicyGap \/ RejectAfterSuccess \/ RetryAcceptedInput \/ AssessMissingPrice \/ AssessBadPrice \/ RejectStalePeriod \/ RejectYoungEvidence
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

\* Bits 0..10 abstract the eleven production facts in ResolvedRateFacts.
AllSelectedFactsValid == priceFactsValid = (factMask = 2047)
NoUnprovenSavings == abandoned = "Priced" => priceAttached /\ priceFactsValid /\ factMask = 2047
GapNeverBills == policyGap = "PolicyGap" => ~priceAttached /\ abandoned # "Priced"
OnlyFindingsPublished == phase = "published" => abandoned # "None" /\ policyGap # "None"
RejectedHasNoPublication == phase = "rejected" => abandoned = "None" /\ policyGap = "None" /\ ~priceAttached
RecoveryPreservesUnpricedBoundary == phase = "unpriced" => abandoned = "NotAssessed" /\ ~priceAttached /\ reason \in {"missingPrice", "invalidPrice"}
RejectedCallClearsPriorOutput == scenario = "recover" /\ phase = "rejected" => abandoned = "None" /\ policyGap = "None" /\ ~priceAttached /\ ~priceFactsValid

RecoveryCallAcceptsFreshInput == scenario = "recover" /\ phase = "ready" => abandoned = "None" /\ policyGap = "None" /\ ~priceAttached /\ ~priceFactsValid

PolicyGapNeverCarriesQuote == policyGap = "PolicyGap" => ~priceAttached
NoFindingHasNoPrice == phase = "noFinding" => ~priceAttached /\ abandoned = "NotEligible" /\ policyGap = "NotEligible"

====
