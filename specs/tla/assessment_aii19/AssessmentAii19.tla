------------------------- MODULE AssessmentAii19 -------------------------
EXTENDS Naturals

CONSTANT Scenario

VARIABLES stage, attempt, identity, provider, freshness, relationshipVerified,
    ownership, formatSupported, publication, rejection, stableIdentity

vars == <<stage, attempt, identity, provider, freshness, relationshipVerified,
    ownership, formatSupported, publication, rejection, stableIdentity>>

Scenarios == {"unique", "ambiguous", "unsupported", "unsupported-provider",
    "unsupported-format", "stale", "unverified", "adopted", "unknown"}
Identities == {"unique", "ambiguous", "unsupported"}
Providers == {"supported", "unsupported", "unverified"}
FreshnessStates == {"current", "stale"}
RelationshipStates == {"verified", "unverified"}
OwnershipStates == {"unmanaged", "adopted", "unknown"}
Publications == {"none", "suggestion"}
Reasons == {"none", "ambiguous", "unsupported", "stale", "unverified",
    "unsupported-format", "unsupported-provider", "adopted", "unknown"}
StableIdentities == {"none", "stable-id"}
Stages == {"input", "terminal"}
Attempts == 0..2

Reason(identityValue, providerValue, freshnessValue, relationshipValue,
    ownershipValue, formatValue) ==
    IF identityValue = "ambiguous" THEN "ambiguous"
    ELSE IF identityValue = "unsupported" THEN "unsupported"
    ELSE IF freshnessValue = "stale" THEN "stale"
    ELSE IF relationshipValue = "unverified" \/ providerValue = "unverified"
        THEN "unverified"
    ELSE IF ~formatValue THEN "unsupported-format"
    ELSE IF providerValue = "unsupported" THEN "unsupported-provider"
    ELSE IF ownershipValue = "adopted" THEN "adopted"
    ELSE IF ownershipValue = "unknown" THEN "unknown"
    ELSE "suggest"

Init ==
    /\ stage = "input"
    /\ attempt = 0
    /\ identity = "unsupported"
    /\ provider = "unverified"
    /\ freshness = "stale"
    /\ relationshipVerified = "unverified"
    /\ ownership = "unknown"
    /\ formatSupported = FALSE
    /\ publication = "none"
    /\ rejection = "none"
    /\ stableIdentity = "none"

Resolve ==
    /\ stage = "input"
    /\ attempt < 2
    /\ LET nextIdentity ==
           IF attempt = 0 \/ Scenario = "unique" THEN "unique"
           ELSE IF Scenario = "ambiguous" THEN "ambiguous"
           ELSE IF Scenario = "unsupported" THEN "unsupported"
           ELSE "unique"
           nextProvider ==
               IF attempt = 1 /\ Scenario = "unsupported-provider"
               THEN "unsupported" ELSE "supported"
           nextFreshness ==
               IF attempt = 1 /\ Scenario = "stale" THEN "stale" ELSE "current"
           nextRelationship ==
               IF attempt = 1 /\ Scenario = "unverified"
               THEN "unverified" ELSE "verified"
           nextOwnership ==
               IF attempt = 1 /\ Scenario = "adopted" THEN "adopted"
               ELSE IF attempt = 1 /\ (Scenario = "unverified" \/ Scenario = "unknown")
                   THEN "unknown"
               ELSE "unmanaged"
           nextFormat ==
               IF attempt = 1 /\ Scenario = "unsupported-format"
               THEN FALSE ELSE TRUE
           decision == Reason(nextIdentity, nextProvider, nextFreshness,
               nextRelationship, nextOwnership, nextFormat)
       IN
        /\ attempt' = attempt + 1
        /\ identity' = nextIdentity
        /\ provider' = nextProvider
        /\ freshness' = nextFreshness
        /\ relationshipVerified' = nextRelationship
        /\ ownership' = nextOwnership
        /\ formatSupported' = nextFormat
        /\ publication' = IF decision = "suggest" THEN "suggestion" ELSE "none"
        /\ rejection' = IF decision = "suggest" THEN "none" ELSE decision
        /\ stableIdentity' = IF decision = "suggest" THEN "stable-id" ELSE "none"
        /\ stage' = IF attempt' = 2 THEN "terminal" ELSE "input"

Stop ==
    /\ stage = "terminal"
    /\ UNCHANGED vars

Next == Resolve \/ Stop
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ stage \in Stages
    /\ attempt \in Attempts
    /\ identity \in Identities
    /\ provider \in Providers
    /\ freshness \in FreshnessStates
    /\ relationshipVerified \in RelationshipStates
    /\ ownership \in OwnershipStates
    /\ formatSupported \in BOOLEAN
    /\ publication \in Publications
    /\ rejection \in Reasons
    /\ stableIdentity \in StableIdentities

SuggestionRequiresCurrentUniqueSupportedEvidence ==
    publication = "suggestion" =>
        identity = "unique" /\ provider = "supported" /\ freshness = "current" /\
        relationshipVerified = "verified" /\ ownership = "unmanaged" /\
        formatSupported /\ stableIdentity = "stable-id" /\ rejection = "none"

RejectionClearsPriorSuccess ==
    attempt > 0 /\ publication = "none" =>
        rejection # "none" /\ stableIdentity = "none"

AdverseAttemptClearsPriorSuccess ==
    attempt = 2 /\ Scenario # "unique" =>
        publication = "none" /\ stableIdentity = "none" /\ rejection # "none"

HappyPathNotReached ==
    Scenario = "unique" /\ attempt = 2 => publication # "suggestion"
AmbiguousNotReached ==
    Scenario = "ambiguous" /\ attempt = 2 =>
        publication # "none" \/ rejection # "ambiguous"
UnsupportedNotReached ==
    Scenario = "unsupported" /\ attempt = 2 =>
        publication # "none" \/ rejection # "unsupported"
UnsupportedProviderNotReached ==
    Scenario = "unsupported-provider" /\ attempt = 2 =>
        publication # "none" \/ rejection # "unsupported-provider"
UnsupportedFormatNotReached ==
    Scenario = "unsupported-format" /\ attempt = 2 =>
        publication # "none" \/ rejection # "unsupported-format"
StaleNotReached ==
    Scenario = "stale" /\ attempt = 2 =>
        publication # "none" \/ rejection # "stale"
UnverifiedNotReached ==
    Scenario = "unverified" /\ attempt = 2 =>
        publication # "none" \/ rejection # "unverified"
AdoptedNotReached ==
    Scenario = "adopted" /\ attempt = 2 =>
        publication # "none" \/ rejection # "adopted"
UnknownNotReached ==
    Scenario = "unknown" /\ attempt = 2 =>
        publication # "none" \/ rejection # "unknown"

=============================================================================
