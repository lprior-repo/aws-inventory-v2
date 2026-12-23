---- MODULE AssessmentWcontainers08 ----
EXTENDS Naturals, Integers, TLC
CONSTANTS ExpiryTime, NowTime, Deployed, Preview, StackComplete, InventoryComplete, OwnerPresent,
          ReferencesComplete, Retain, LegalHold, ResourceCount
VARIABLES status, savingsClaim, stackFindingCount, childFindingCount
vars == <<status, savingsClaim, stackFindingCount, childFindingCount>>

ExpiredPredicate ==
    Deployed /\ Preview /\ StackComplete /\ (NowTime >= ExpiryTime + 86400000) /\ InventoryComplete
    /\ OwnerPresent /\ ReferencesComplete /\ ~Retain /\ ~LegalHold

Init == status = "unknown" /\ savingsClaim = FALSE /\ stackFindingCount = 0 /\ childFindingCount = 0

NextStatus ==
    IF ~Deployed \/ ~Preview THEN "no-finding"
    ELSE IF ~StackComplete \/ ~InventoryComplete \/ ~OwnerPresent \/ ~ReferencesComplete
            THEN "unknown"
    ELSE IF Retain \/ LegalHold THEN "excluded"
    ELSE IF NowTime < ExpiryTime + 86400000 THEN "no-finding"
    ELSE "owner-review"

NextStackFindingCount ==
    IF (NextStatus = "owner-review") THEN 1 ELSE 0

Assess == status' = NextStatus
    /\ savingsClaim' = FALSE
    /\ stackFindingCount' = NextStackFindingCount
    /\ childFindingCount' = 0
Next == Assess

Safety == status = "owner-review" => ExpiredPredicate
NoSavings == ~savingsClaim
AtMostOneStackFinding == stackFindingCount <= 1
NoChildResourceFindings == childFindingCount = 0
TypeOK == status \in {"unknown", "no-finding", "excluded", "owner-review"}
    /\ stackFindingCount \in 0..1
    /\ childFindingCount \in 0..ResourceCount
Spec == Init /\ [][Next]_vars

THEOREM SpecImpliesSafety == Spec => [] Safety
THEOREM SpecNeverClaimsSavings == Spec => [] NoSavings
THEOREM SpecAtMostOneStackFinding == Spec => [] AtMostOneStackFinding
THEOREM SpecNeverFindsChildResources == Spec => [] NoChildResourceFindings
THEOREM SpecIsWellTyped == Spec => [] TypeOK
====
