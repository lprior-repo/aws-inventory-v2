---- MODULE AssessmentAiq05 ----
EXTENDS Naturals, FiniteSets

Resources == {"K1", "K2"}
SpendKeys == {"K1", "K2", "K9"}
Periods == {"2026-01", "2026-02"}
OwnerRows == {"one", "duplicate"}
Phases == {"ready", "selected", "matched", "unmatched", "rejected", "recovered", "boundary"}

VARIABLES phase, selectedPeriod, resourceKey, spendKey, spendPeriod, ownerRows,
    outputKey, outputPeriod, spendStatus, ownerCount, published
vars == <<phase, selectedPeriod, resourceKey, spendKey, spendPeriod, ownerRows,
    outputKey, outputPeriod, spendStatus, ownerCount, published>>

Init ==
    /\ phase = "ready"
    /\ selectedPeriod = "2026-01"
    /\ resourceKey \in Resources
    /\ spendKey \in SpendKeys
    /\ spendPeriod \in Periods
    /\ ownerRows = "one"
    /\ outputKey = "none"
    /\ outputPeriod = "none"
    /\ spendStatus = "none"
    /\ ownerCount = 0
    /\ published = FALSE

SelectPeriod ==
    /\ phase = "ready"
    /\ phase' = "selected"
    /\ outputKey' = "none"
    /\ outputPeriod' = "none"
    /\ spendStatus' = "none"
    /\ ownerCount' = 0
    /\ published' = FALSE
    /\ UNCHANGED <<selectedPeriod, resourceKey, spendKey, spendPeriod, ownerRows>>

MatchByKey ==
    /\ phase = "selected"
    /\ ownerRows = "one"
    /\ resourceKey = spendKey
    /\ selectedPeriod = spendPeriod
    /\ phase' = "matched"
    /\ spendStatus' = "attached"
    /\ ownerCount' = 1
    /\ outputKey' = resourceKey
    /\ outputPeriod' = selectedPeriod
    /\ published' = TRUE
    /\ UNCHANGED <<selectedPeriod, resourceKey, spendKey, spendPeriod, ownerRows>>

KeepUnmatched ==
    /\ phase = "selected"
    /\ ownerRows = "one"
    /\ spendKey # resourceKey
    /\ selectedPeriod = spendPeriod
    /\ phase' = "unmatched"
    /\ spendStatus' = "distinct"
    /\ ownerCount' = 0
    /\ outputKey' = resourceKey
    /\ outputPeriod' = selectedPeriod
    /\ published' = TRUE
    /\ UNCHANGED <<selectedPeriod, resourceKey, spendKey, spendPeriod, ownerRows>>

IgnoreUnselectedPeriod ==
    /\ phase = "selected"
    /\ ownerRows = "one"
    /\ spendPeriod # selectedPeriod
    /\ phase' = "boundary"
    /\ spendStatus' = "not-selected"
    /\ ownerCount' = 0
    /\ outputKey' = resourceKey
    /\ outputPeriod' = selectedPeriod
    /\ published' = TRUE
    /\ UNCHANGED <<selectedPeriod, resourceKey, spendKey, spendPeriod, ownerRows>>

RejectFanout ==
    /\ phase \in {"selected", "matched", "unmatched", "boundary"}
    /\ ownerRows = "duplicate"
    /\ phase' = "rejected"
    /\ outputKey' = "none"
    /\ outputPeriod' = "none"
    /\ spendStatus' = "none"
    /\ ownerCount' = 0
    /\ published' = FALSE
    /\ UNCHANGED <<selectedPeriod, resourceKey, spendKey, spendPeriod, ownerRows>>

RestoreValidOwnerEvidence ==
    /\ phase = "rejected"
    /\ ownerRows = "duplicate"
    /\ ownerRows' = "one"
    /\ UNCHANGED <<phase, selectedPeriod, resourceKey, spendKey, spendPeriod,
        outputKey, outputPeriod, spendStatus, ownerCount, published>>

PublishRecovery ==
    /\ phase = "rejected"
    /\ ownerRows = "one"
    /\ phase' = "recovered"
    /\ outputKey' = resourceKey
    /\ outputPeriod' = selectedPeriod
    /\ spendStatus' = IF spendPeriod # selectedPeriod THEN "not-selected"
                        ELSE IF spendKey = resourceKey THEN "attached" ELSE "distinct"
    /\ ownerCount' = 1
    /\ published' = TRUE
    /\ UNCHANGED <<selectedPeriod, resourceKey, spendKey, spendPeriod, ownerRows>>

StartAdverseRetry ==
    /\ phase \in {"matched", "unmatched", "boundary", "recovered"}
    /\ phase' = "ready"
    /\ ownerRows' = "duplicate"
    /\ outputKey' = "none"
    /\ outputPeriod' = "none"
    /\ spendStatus' = "none"
    /\ ownerCount' = 0
    /\ published' = FALSE
    /\ UNCHANGED <<selectedPeriod, resourceKey, spendKey, spendPeriod>>

StartStaleAdverseRetry ==
    /\ phase \in {"matched", "unmatched", "boundary", "recovered"}
    /\ phase' = "ready"
    /\ ownerRows' = "duplicate"
    /\ UNCHANGED <<selectedPeriod, resourceKey, spendKey, spendPeriod,
        outputKey, outputPeriod, spendStatus, ownerCount, published>>

Terminal ==
    /\ phase \in {"matched", "unmatched", "boundary", "rejected", "recovered"}
    /\ UNCHANGED vars

Next == SelectPeriod \/ MatchByKey \/ KeepUnmatched \/ IgnoreUnselectedPeriod
    \/ RejectFanout \/ RestoreValidOwnerEvidence \/ PublishRecovery
    \/ StartAdverseRetry \/ Terminal
Spec == Init /\ [][Next]_vars

BadRetryNext == Next \/ StartStaleAdverseRetry
BadRetrySpec == Init /\ [][BadRetryNext]_vars

TypeOK ==
    /\ phase \in Phases
    /\ selectedPeriod \in Periods
    /\ resourceKey \in Resources
    /\ spendKey \in SpendKeys
    /\ spendPeriod \in Periods
    /\ ownerRows \in OwnerRows
    /\ outputKey \in Resources \cup {"none"}
    /\ outputPeriod \in Periods \cup {"none"}
    /\ spendStatus \in {"none", "attached", "distinct", "not-selected"}
    /\ ownerCount \in 0..1
    /\ published \in BOOLEAN

PeriodAndKeyConsistent ==
    published => outputKey = resourceKey /\ outputPeriod = selectedPeriod

MatchedSpendIsExact ==
    spendStatus = "attached" => spendKey = resourceKey /\ spendPeriod = selectedPeriod

UnmatchedSpendIsConserved ==
    phase = "unmatched" => spendStatus = "distinct" /\ spendKey # outputKey
        /\ spendPeriod = outputPeriod

OwnerNoFanout == ownerCount <= 1
DuplicateOwnerRejectsBeforePublication == phase = "rejected" => ~published /\ outputKey = "none"
NoStaleSuccessAfterReject ==
    phase = "rejected" => ~published /\ outputKey = "none" /\ ownerCount = 0

RetryClearsPriorSuccess ==
    ownerRows = "duplicate"
        => ~published /\ outputKey = "none" /\ outputPeriod = "none"
            /\ spendStatus = "none" /\ ownerCount = 0

ReachedHappy == phase = "matched" /\ published /\ spendStatus = "attached"
ReachedAdverse == phase = "unmatched" /\ published /\ spendStatus = "distinct"
ReachedBoundary == phase = "boundary" /\ published /\ spendStatus = "not-selected"
ReachedFailure == phase = "rejected" /\ ~published /\ ownerCount = 0
ReachedRecovery == phase = "recovered" /\ published /\ outputPeriod = selectedPeriod
ReachedRetry == phase = "ready" /\ ownerRows = "duplicate"
    /\ RetryClearsPriorSuccess
NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedBoundary == ~ReachedBoundary
NotReachedFailure == ~ReachedFailure
NotReachedRecovery == ~ReachedRecovery
NotReachedRetry == ~ReachedRetry
====
