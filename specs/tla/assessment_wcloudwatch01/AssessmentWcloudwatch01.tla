---- MODULE AssessmentWcloudwatch01 ----
EXTENDS Integers, FiniteSets, TLC

CONSTANT Scenario
Scenarios == {    "positive", "near-miss", "insufficient", "protected", "recovery", "window-end-mismatch"}
ASSUME Scenario \in Scenarios

Checks == {"cloudwatch.infinite_log_retention", "cloudwatch.stale_billed_log_storage"}
EvidenceKinds == {
    "infinite-positive", "finite-365", "missing-retention", "infinite-zero-billed",
    "infinite-protected", "stale-zero-90d", "stale-positive-byte", "stale-missing-day",
    "stale-window-end-mismatch",
    "stale-no-stored-bytes", "stale-protected", "stale-priced-zero-90d"
}
CoverageStates == {"Complete", "Partial"}
Dispositions == {"Finding", "Exclusion", "NoFinding", "NotAssessed"}
Effects == {"HygieneOnly", "AvoidableSavings", "NoEconomicClaim"}
Remediations == {"none", "owner-finite-retention", "owner-review-ingestion-retention"}

VARIABLES check, evidence, coverage, assessed, disposition, effect, remediation
vars == <<check, evidence, coverage, assessed, disposition, effect, remediation>>

InfiniteCheck == "cloudwatch.infinite_log_retention"
StaleCheck == "cloudwatch.stale_billed_log_storage"
IsProtected == evidence = "infinite-protected" \/ evidence = "stale-protected"
IsInfinitePositive == check = InfiniteCheck /\ evidence \in {"infinite-positive", "infinite-protected"}
IsStalePositive == check = StaleCheck /\ evidence \in {"stale-zero-90d", "stale-priced-zero-90d", "stale-protected"}
IsNearMiss == (check = InfiniteCheck /\ evidence \in {"finite-365", "infinite-zero-billed"})
    \/ (check = StaleCheck /\ evidence \in {"stale-positive-byte", "stale-no-stored-bytes"})
IsInsufficient == (check = StaleCheck /\ (coverage = "Partial" \/ evidence \in {"stale-missing-day", "stale-window-end-mismatch"}))
    \/ (check = InfiniteCheck /\ evidence = "missing-retention")
Eligible == IsInfinitePositive \/ IsStalePositive

ExpectedDisposition ==
    IF IsInsufficient THEN "NotAssessed"
    ELSE IF Eligible /\ IsProtected THEN "Exclusion"
    ELSE IF Eligible THEN "Finding"
    ELSE "NoFinding"
ExpectedEffect ==
    IF ExpectedDisposition # "Finding" THEN "NoEconomicClaim"
    ELSE IF check = InfiniteCheck THEN "HygieneOnly"
    ELSE IF evidence = "stale-priced-zero-90d" THEN "AvoidableSavings"
    ELSE "NoEconomicClaim"
ExpectedRemediation ==
    IF ExpectedDisposition # "Finding" THEN "none"
    ELSE IF check = InfiniteCheck THEN "owner-finite-retention"
    ELSE "owner-review-ingestion-retention"

ScenarioCheck ==
    CASE Scenario = "recovery" -> InfiniteCheck
    [] OTHER -> StaleCheck
ScenarioEvidence ==
    CASE Scenario = "positive" -> "stale-priced-zero-90d"
    [] Scenario = "near-miss" -> "stale-positive-byte"
    [] Scenario = "window-end-mismatch" -> "stale-window-end-mismatch"
    [] Scenario = "insufficient" -> "stale-missing-day"
    [] Scenario = "protected" -> "stale-protected"
    [] Scenario = "recovery" -> "infinite-positive"
ScenarioCoverage == IF Scenario \in {"insufficient", "window-end-mismatch"} THEN "Partial" ELSE "Complete"

Init ==
    /\ check = ScenarioCheck
    /\ evidence = ScenarioEvidence
    /\ coverage = ScenarioCoverage
    /\ assessed = FALSE
    /\ disposition = "NotAssessed"
    /\ effect = "NoEconomicClaim"
    /\ remediation = "none"

Assess ==
    /\ ~assessed
    /\ assessed' = TRUE
    /\ disposition' = ExpectedDisposition
    /\ effect' = ExpectedEffect
    /\ remediation' = ExpectedRemediation
    /\ UNCHANGED <<check, evidence, coverage>>
Next == Assess \/ UNCHANGED vars
Spec == Init /\ [][Next]_vars /\ WF_vars(Assess)

TypeOK ==
    /\ check \in Checks
    /\ evidence \in EvidenceKinds
    /\ coverage \in CoverageStates
    /\ assessed \in BOOLEAN
    /\ disposition \in Dispositions
    /\ effect \in Effects
    /\ remediation \in Remediations
StateMatchesContract == assessed =>
    /\ disposition = ExpectedDisposition
    /\ effect = ExpectedEffect
    /\ remediation = ExpectedRemediation
PartialCoverageNeverQualifies ==
    check = StaleCheck /\ coverage = "Partial" => disposition = "NotAssessed"
WindowEndMismatchNeverQualifies ==
    check = StaleCheck /\ evidence = "stale-window-end-mismatch" => disposition = "NotAssessed"
InfiniteNeverClaimsSavings == check = InfiniteCheck => effect # "AvoidableSavings"
ProtectedNeverHasRemediation == IsProtected /\ disposition = "Exclusion" => remediation = "none"
InfiniteFindingNeedsPositiveBilledBytes ==
    assessed /\ check = InfiniteCheck /\ disposition = "Finding" => evidence = "infinite-positive"
StaleFindingNeedsZeroWindowAndStoredBytes ==
    assessed /\ disposition = "Finding" /\ check = StaleCheck => coverage = "Complete" /\ IsStalePositive /\ evidence # "stale-window-end-mismatch"
NoSavingsWithoutVerifiedQuote == effect = "AvoidableSavings" => evidence = "stale-priced-zero-90d"

PositiveWitness == assessed /\ disposition = "Finding" /\ (IsInfinitePositive \/ IsStalePositive) /\ coverage = "Complete"
NearMissWitness == assessed /\ disposition = "NoFinding" /\ IsNearMiss /\ coverage = "Complete"
InsufficientWitness == assessed /\ disposition = "NotAssessed" /\ IsInsufficient
ProtectedWitness == assessed /\ disposition = "Exclusion" /\ IsProtected /\ remediation = "none"
RecoveryWitness == assessed /\ disposition = "Finding" /\ IsInfinitePositive /\ coverage = "Complete"

PositiveOrPending == ~assessed \/ PositiveWitness
NearMissOrPending == ~assessed \/ NearMissWitness
InsufficientOrPending == ~assessed \/ InsufficientWitness
ProtectedOrPending == ~assessed \/ ProtectedWitness
RecoveryOrPending == ~assessed \/ RecoveryWitness
PositiveEventually == <>PositiveWitness
NearMissEventually == <>NearMissWitness
InsufficientEventually == <>InsufficientWitness
ProtectedEventually == <>ProtectedWitness
RecoveryEventually == <>RecoveryWitness
NotReachedPositive == Scenario = "positive" => ~PositiveWitness
NotReachedNearMiss == Scenario = "near-miss" => ~NearMissWitness
NotReachedWindowEndMismatch == Scenario = "window-end-mismatch" => ~InsufficientWitness
NotReachedInsufficient == Scenario = "insufficient" => ~InsufficientWitness
NotReachedProtected == Scenario = "protected" => ~ProtectedWitness
NotReachedRecovery == Scenario = "recovery" => ~RecoveryWitness
THEOREM TypeOKTheorem == Spec => []TypeOK
====
