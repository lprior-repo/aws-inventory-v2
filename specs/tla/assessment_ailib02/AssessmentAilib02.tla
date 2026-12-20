---- MODULE AssessmentAilib02 ----
EXTENDS Naturals, FiniteSets

\* ID-specific bounded transition model for the ailib02 volumes query pack.
\* Two captured accounts (A=111111111111 east, B=222222222222 west), volumes
\* subject, five questions bound to IDs 21..25 (Question::id_value = pack 2*10 +
\* ordinal, crates/assessment/src/query/library.rs:86).
\* Action coverage:
\*   FoldScopeA/FoldScopeB/FoldScopeBFirst/FoldScopeASecond
\*       <- decision::coverage_complete_by_scopes fold over scope matches,
\*          crates/assessment/src/query/library/decision.rs:36-70. completeAll
\*          accumulates only over scopes matching the subject/account filter.
\*   AdmitAccepted/AdmitRejected
\*       <- InventoryPack::run coverage gate, library.rs:354-366
\*          (LibraryRunError::CoverageIncomplete at library.rs:299,365).
\*   PublishExactFive/PublishBOnly/PublishBOnlyLeaky/PublishFabricatedZero
\*       <- bound SQL execution over projected rows (library.rs::sql_for,
\*          library.rs:502-527; projection.rs:943-967).
\*   RejectConflictingIdentity
\*       <- decision::identity_repeat_is_consistent, decision.rs:105.
\* TLC proves properties of these abstract transitions; it does not prove Rust
\* behavior. The exact per-question rows for the two-account fixture are
\* asserted in crates/assessment/tests/ailib02.rs.

CONSTANT Scenario
Scenarios == {"success", "coverage-removed", "coverage-removed-b",
              "coverage-removed-fabricated", "coverage-removed-filtered",
              "cross-account", "cross-account-leak", "reorder",
              "identity-repeat", "identity-conflict"}

Phases == {"init", "folded-a", "folded-b", "admitted", "rejected", "published"}
RowsStates == {"none", "zero", "exact-five", "B-only", "B-only-with-A-leak"}
Filters == {"none", "B"}
FoldOrders == {"AB", "BA"}
Statuses == {"Complete", "Partial"}

VARIABLES phase, filter, foldOrder, statusA, statusB, matched, completeAll,
          rowsState, leakedA, deterministic, dedupCount
vars == <<phase, filter, foldOrder, statusA, statusB, matched, completeAll,
         rowsState, leakedA, deterministic, dedupCount>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "init"
    /\ filter = IF Scenario \in {"coverage-removed-filtered", "cross-account",
                                  "cross-account-leak"}
                THEN "B" ELSE "none"
    /\ foldOrder \in IF Scenario = "reorder" THEN {"AB", "BA"} ELSE {"AB"}
    /\ statusA = IF Scenario \in {"coverage-removed",
                                   "coverage-removed-fabricated",
                                   "coverage-removed-filtered"}
                 THEN "Partial" ELSE "Complete"
    /\ statusB = IF Scenario = "coverage-removed-b" THEN "Partial" ELSE "Complete"
    /\ matched = FALSE
    /\ completeAll = TRUE
    /\ rowsState = "none"
    /\ leakedA = FALSE
    /\ deterministic = FALSE
    /\ dedupCount = 4

\* Fold step over the A-east volumes scope. A matches the filter only when no
\* account filter is applied (scope account is A=111..., filter "B" is 222...).
\* completeAll accumulates only over matching scopes (production fold).
FoldScopeA ==
    /\ phase = "init" /\ foldOrder = "AB"
    /\ matched' = (matched \/ filter = "none")
    /\ completeAll' = IF filter = "none" THEN completeAll /\ (statusA = "Complete")
                      ELSE completeAll
    /\ phase' = "folded-a"
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, rowsState, leakedA,
                   deterministic, dedupCount>>

FoldScopeB ==
    /\ phase = "folded-a" /\ foldOrder = "AB"
    /\ matched' = (matched \/ filter \in {"none", "B"})
    /\ completeAll' = IF filter \in {"none", "B"}
                      THEN completeAll /\ (statusB = "Complete")
                      ELSE completeAll
    /\ phase' = "folded-b"
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, rowsState, leakedA,
                   deterministic, dedupCount>>

\* Reversed fold order for the reorder witness; same aggregates.
FoldScopeBFirst ==
    /\ phase = "init" /\ foldOrder = "BA"
    /\ matched' = (matched \/ filter \in {"none", "B"})
    /\ completeAll' = IF filter \in {"none", "B"}
                      THEN completeAll /\ (statusB = "Complete")
                      ELSE completeAll
    /\ phase' = "folded-a"
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, rowsState, leakedA,
                   deterministic, dedupCount>>

FoldScopeASecond ==
    /\ phase = "folded-a" /\ foldOrder = "BA"
    /\ matched' = (matched \/ filter = "none")
    /\ completeAll' = IF filter = "none" THEN completeAll /\ (statusA = "Complete")
                      ELSE completeAll
    /\ phase' = "folded-b"
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, rowsState, leakedA,
                   deterministic, dedupCount>>

\* coverage_result_is_complete (decision.rs:16): at least one matching scope and
\* all matching scopes complete. Rejection publishes nothing.
AdmitAccepted ==
    /\ phase = "folded-b" /\ matched /\ completeAll
    /\ phase' = "admitted"
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, matched, completeAll,
                   rowsState, leakedA, deterministic, dedupCount>>

AdmitRejected ==
    /\ phase = "folded-b" /\ ~(matched /\ completeAll)
    /\ phase' = "rejected" /\ rowsState' = "none" /\ dedupCount' = 0
    /\ leakedA' = FALSE /\ deterministic' = FALSE
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, matched, completeAll>>

\* Fabricated-zero bug variant: the coverage gate is bypassed while the A scope
\* is Partial and the run publishes a zero aggregate anyway.
PublishFabricatedZero ==
    /\ phase = "folded-b" /\ Scenario = "coverage-removed-fabricated"
    /\ phase' = "published" /\ rowsState' = "zero" /\ dedupCount' = 0
    /\ matched' = TRUE /\ leakedA' = FALSE /\ deterministic' = FALSE
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, completeAll>>

\* Identity gate: a repeated resource identity with a conflicting payload is
\* rejected before any query runs (identity_repeat_is_consistent, decision.rs:105).
RejectConflictingIdentity ==
    /\ phase = "init" /\ Scenario = "identity-conflict"
    /\ phase' = "rejected" /\ rowsState' = "none" /\ dedupCount' = 0
    /\ leakedA' = FALSE /\ deterministic' = FALSE
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, matched, completeAll>>

\* All five volumes questions (IDs 21..25) publish their exact independent
\* expected rows over the two-account fixture. The reorder scenario keeps fold
\* order and the repeated identity deterministic; the identical repeat dedups
\* to the four distinct captured resources.
PublishExactFive ==
    /\ phase = "admitted"
    /\ Scenario \in {"success", "reorder", "identity-repeat"}
    /\ phase' = "published" /\ rowsState' = "exact-five" /\ dedupCount' = 4
    /\ deterministic' = (Scenario = "reorder") /\ leakedA' = FALSE
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, matched, completeAll>>

\* Exact B filter with an incomplete A scope: only the complete B scope matches,
\* so only B rows publish; A rows never cross in.
PublishBOnly ==
    /\ phase = "admitted"
    /\ Scenario \in {"coverage-removed-filtered", "cross-account"}
    /\ phase' = "published" /\ rowsState' = "B-only" /\ dedupCount' = 2
    /\ leakedA' = FALSE /\ deterministic' = FALSE
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, matched, completeAll>>

\* Cross-account leak bug variant: the B filter publishes A rows alongside B.
PublishBOnlyLeaky ==
    /\ phase = "admitted" /\ Scenario = "cross-account-leak"
    /\ phase' = "published" /\ rowsState' = "B-only-with-A-leak" /\ dedupCount' = 2
    /\ leakedA' = TRUE /\ deterministic' = FALSE
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, matched, completeAll>>

Finished == phase \in {"rejected", "published"} /\ UNCHANGED vars

Next == FoldScopeA \/ FoldScopeB \/ FoldScopeBFirst \/ FoldScopeASecond
        \/ AdmitAccepted \/ AdmitRejected \/ PublishFabricatedZero
        \/ RejectConflictingIdentity \/ PublishExactFive \/ PublishBOnly
        \/ PublishBOnlyLeaky \/ Finished

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in Phases
    /\ filter \in Filters
    /\ foldOrder \in FoldOrders
    /\ statusA \in Statuses
    /\ statusB \in Statuses
    /\ matched \in BOOLEAN
    /\ completeAll \in BOOLEAN
    /\ rowsState \in RowsStates
    /\ leakedA \in BOOLEAN
    /\ deterministic \in BOOLEAN
    /\ dedupCount \in 0..4

RejectedHasNoPublication ==
    (phase = "rejected") => (rowsState = "none" /\ dedupCount = 0)

PublishedRequiresMatchingScope ==
    (rowsState # "none") => matched

CoverageRejectedExactly ==
    (Scenario \in {"coverage-removed", "coverage-removed-b"})
        => (phase = "rejected" /\ rowsState = "none")

FabricatedZeroScoped ==
    (rowsState = "zero") => (Scenario = "coverage-removed-fabricated")

FilteredBOnlyExact ==
    (Scenario \in {"coverage-removed-filtered", "cross-account"})
        => (rowsState = "B-only" /\ ~leakedA /\ dedupCount = 2)

CrossAccountLeakScoped ==
    (rowsState = "B-only-with-A-leak")
        => (Scenario = "cross-account-leak" /\ filter = "B")

ReorderDeterministic ==
    (Scenario = "reorder") => (deterministic /\ rowsState = "exact-five" /\ dedupCount = 4)

IdentityRepeatDedup ==
    (Scenario = "identity-repeat") => (rowsState = "exact-five" /\ dedupCount = 4)

IdentityConflictRejects ==
    (Scenario = "identity-conflict") => (phase = "rejected" /\ rowsState = "none")

ExactFiveScoped ==
    (rowsState = "exact-five")
        => (Scenario \in {"success", "reorder", "identity-repeat"} /\ filter = "none")

NotReachedSuccess == phase # "published"
NotReachedRejection == phase # "rejected"
NotReachedDeterministic == ~(deterministic /\ rowsState = "exact-five")
====