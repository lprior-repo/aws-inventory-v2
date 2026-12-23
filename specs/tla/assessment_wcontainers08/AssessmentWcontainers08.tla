---- MODULE AssessmentWcontainers08 ----
EXTENDS Naturals, Integers, TLC
CONSTANTS ExpiryTime, NowTime, Deployed, Preview, StackComplete, InventoryComplete, OwnerPresent,
          ReferencesComplete, Retain, LegalHold, ResourceCount
VARIABLES status, savingsClaim
vars == <<status, savingsClaim>>

ExpiredPredicate ==
    Deployed /\ Preview /\ StackComplete /\ NowTime >= ExpiryTime + 86400000 /\ InventoryComplete
    /\ OwnerPresent /\ ReferencesComplete /\ ~Retain /\ ~LegalHold

Init == status = "unknown" /\ savingsClaim = FALSE

Assess ==
    /\\ IF ~Deployed \\/ ~Preview \\/ ~StackComplete THEN status' = "no-finding"
       ELSE IF NowTime < ExpiryTime + 86400000 THEN status' = "no-finding"
       ELSE IF ~InventoryComplete \/ ~OwnerPresent \/ ~ReferencesComplete
               \/ Retain \/ LegalHold
            THEN status' = "unknown"
            ELSE status' = "owner-review"
    /\ savingsClaim' = FALSE

Next == Assess

Safety == status = "owner-review" => ExpiredPredicate
NoSavings == ~savingsClaim
TypeOK == status \in {"unknown", "no-finding", "owner-review"}
Spec == Init /\ [][Next]_vars

THEOREM SpecImpliesSafety == Spec => [] Safety
THEOREM SpecNeverClaimsSavings == Spec => [] NoSavings
THEOREM SpecIsWellTyped == Spec => [] TypeOK
====
