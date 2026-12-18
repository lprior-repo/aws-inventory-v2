---- MODULE AssessmentS13SeedAdmission ----
EXTENDS Naturals, FiniteSets, Sequences

VARIABLES seedKeys, seedPrefix, pending, sweepComplete,
          requestScope, result, duplicateAccepted, rejectionCount

vars == <<seedKeys, seedPrefix, pending, sweepComplete,
          requestScope, result, duplicateAccepted, rejectionCount>>

SeedScopes == {"excluded", "runnable"}
SeedResults == {"seeded", "complete", "duplicate-accepted", "different-seed-rejected"}

SeedInit ==
    /\ seedKeys = {"excluded"}
    /\ seedPrefix = <<"excluded">>
    /\ pending = {}
    /\ sweepComplete = FALSE
    /\ requestScope = "none"
    /\ result = "seeded"
    /\ duplicateAccepted = FALSE
    /\ rejectionCount = 0

SeedTypeOK ==
    /\ seedKeys \subseteq SeedScopes
    /\ seedPrefix \in Seq(SeedScopes)
    /\ pending \subseteq seedKeys
    /\ sweepComplete \in BOOLEAN
    /\ requestScope \in SeedScopes \cup {"none"}
    /\ result \in SeedResults
    /\ duplicateAccepted \in BOOLEAN
    /\ rejectionCount \in 0..2

SeedSafety ==
    /\ seedKeys = {"excluded"}
    /\ seedPrefix = <<"excluded">>
    /\ pending = {}
    /\ (sweepComplete => seedKeys = {"excluded"} /\ pending = {})
    /\ (duplicateAccepted => sweepComplete /\ "excluded" \in seedKeys)
    /\ (result = "complete" => sweepComplete)
    /\ (result = "duplicate-accepted" =>
         duplicateAccepted /\ requestScope = "excluded")
    /\ (result = "different-seed-rejected" =>
         rejectionCount > 0 /\ requestScope = "runnable")

CompleteExcludedOnly ==
    /\ seedKeys = {"excluded"}
    /\ pending = {}
    /\ ~sweepComplete
    /\ sweepComplete' = TRUE
    /\ requestScope' = "none"
    /\ result' = "complete"
    /\ UNCHANGED <<seedKeys, seedPrefix, pending, duplicateAccepted, rejectionCount>>

RetryExcludedDuplicate ==
    /\ sweepComplete
    /\ "excluded" \in seedKeys
    /\ requestScope' = "excluded"
    /\ result' = "duplicate-accepted"
    /\ duplicateAccepted' = TRUE
    /\ UNCHANGED <<seedKeys, seedPrefix, pending, sweepComplete, rejectionCount>>

RejectDifferentNewSeed ==
    /\ sweepComplete
    /\ duplicateAccepted
    /\ rejectionCount < 2
    /\ requestScope' = "runnable"
    /\ result' = "different-seed-rejected"
    /\ rejectionCount' = rejectionCount + 1
    /\ UNCHANGED <<seedKeys, seedPrefix, pending, sweepComplete, duplicateAccepted>>

SeedNext ==
    \/ CompleteExcludedOnly
    \/ RetryExcludedDuplicate
    \/ RejectDifferentNewSeed

SeedSpec == SeedInit /\ [][SeedNext]_vars

NotReachedExcludedDuplicateAcceptance == ~(
    sweepComplete
    /\ seedKeys = {"excluded"}
    /\ seedPrefix = <<"excluded">>
    /\ duplicateAccepted
    /\ requestScope = "excluded"
    /\ result = "duplicate-accepted")

NotReachedDifferentNewSeedRejection == ~(
    sweepComplete
    /\ seedKeys = {"excluded"}
    /\ seedPrefix = <<"excluded">>
    /\ requestScope = "runnable"
    /\ result = "different-seed-rejected"
    /\ rejectionCount = 1)

NotReachedRepeatedDifferentSeedRejection == ~(
    sweepComplete
    /\ seedKeys = {"excluded"}
    /\ seedPrefix = <<"excluded">>
    /\ duplicateAccepted
    /\ requestScope = "runnable"
    /\ result = "different-seed-rejected"
    /\ rejectionCount = 2)

====
