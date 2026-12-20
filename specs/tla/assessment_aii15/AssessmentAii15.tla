------------------------- MODULE AssessmentAii15 -------------------------
EXTENDS Naturals, FiniteSets

CONSTANT Scenario

VARIABLES stage, attempt, coverage, declarationMatch, relationshipVerified, adoption, published

vars == <<stage, attempt, coverage, declarationMatch, relationshipVerified, adoption, published>>

Scenarios == {"adopted", "unknown-failed", "unknown-unobserved", "unmanaged",
    "partial-blocks", "stale", "unverified-blocks"}
Coverages == {"complete", "partial", "failed", "unobserved"}
Matches == {"exact", "ambiguous", "unverified", "none"}
RelationshipStates == {"verified", "unverified"}
Adoptions == {"adopted", "unmanaged", "unknown"}
Stages == {"input", "terminal"}
Attempts == 0..2

Classify(cov, matchState) ==
    IF cov = "complete" /\ matchState = "exact" THEN "adopted"
    ELSE IF cov = "complete" /\ matchState = "none" THEN "unmanaged"
    ELSE "unknown"

PublishedFor(value) == value = "adopted"

Init ==
    /\ stage = "input"
    /\ attempt = 0
    /\ coverage = "complete"
    /\ declarationMatch = "none"
    /\ relationshipVerified = "unverified"
    /\ adoption = "unknown"
    /\ published = FALSE

Resolve ==
    /\ stage = "input"
    /\ attempt < 2
    /\ attempt' = attempt + 1
    /\ coverage' = IF Scenario = "adopted" THEN "complete"
        ELSE IF Scenario = "unknown-failed" THEN "failed"
        ELSE IF Scenario = "unknown-unobserved" THEN "unobserved"
        ELSE IF Scenario = "unmanaged" THEN "complete"
        ELSE IF Scenario = "partial-blocks" THEN "partial"
        ELSE IF Scenario = "stale" THEN IF attempt = 0 THEN "complete" ELSE "failed"
        ELSE IF Scenario = "unverified-blocks" THEN "complete"
        ELSE "complete"
    /\ declarationMatch' = IF Scenario = "adopted" THEN "exact"
        ELSE IF Scenario = "stale" THEN IF attempt = 0 THEN "exact" ELSE "none"
        ELSE IF Scenario = "unverified-blocks" THEN "exact"
        ELSE "none"
    /\ relationshipVerified' = IF Scenario = "unverified-blocks" THEN "unverified"
        ELSE "verified"
    /\ adoption' = IF relationshipVerified' = "unverified" THEN "unknown"
        ELSE Classify(coverage', declarationMatch')
    /\ published' = IF Scenario = "stale" /\ attempt = 1 THEN TRUE
        ELSE PublishedFor(adoption')
    /\ stage' = IF attempt' = 2 THEN "terminal" ELSE "input"

Stop ==
    /\ stage = "terminal"
    /\ UNCHANGED vars

Next == Resolve \/ Stop
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ stage \in Stages
    /\ attempt \in Attempts
    /\ coverage \in Coverages
    /\ declarationMatch \in Matches
    /\ relationshipVerified \in RelationshipStates
    /\ adoption \in Adoptions
    /\ published \in BOOLEAN

AdoptedImpliesExactComplete ==
    adoption = "adopted" => coverage = "complete" /\ declarationMatch = "exact"

UnmanagedImpliesComplete ==
    adoption = "unmanaged" => coverage = "complete"

PublishedReflectsCurrent ==
    published => adoption = "adopted"

AdoptedIsPublished ==
    adoption = "adopted" => published

NotReachedAdopted == Scenario = "adopted" /\ attempt = 1 => adoption # "adopted"
NotReachedUnknownFailed == Scenario = "unknown-failed" /\ attempt = 1 => adoption # "unknown"
NotReachedUnknownUnobserved == Scenario = "unknown-unobserved" /\ attempt = 1 => adoption # "unknown"
NotReachedUnmanaged == Scenario = "unmanaged" /\ attempt = 1 => adoption # "unmanaged"
NotReachedPartialUnmanaged == Scenario = "partial-blocks" /\ attempt = 1 => adoption = "unmanaged"
NotReachedStaleAdopted == Scenario = "stale" /\ attempt = 1 => adoption = "adopted"
NotReachedUnverifiedBlocked == Scenario = "unverified-blocks" /\ attempt = 1 =>
    adoption # "unknown"
AdoptedImpliesVerifiedRelationship == adoption = "adopted" => relationshipVerified = "verified"

=============================================================================