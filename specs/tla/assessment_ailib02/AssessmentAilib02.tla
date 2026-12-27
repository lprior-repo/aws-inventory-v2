---- MODULE AssessmentAilib02 ----
EXTENDS Naturals, FiniteSets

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

PublishFabricatedZero ==
    /\ phase = "folded-b" /\ Scenario = "coverage-removed-fabricated"
    /\ phase' = "published" /\ rowsState' = "zero" /\ dedupCount' = 0
    /\ matched' = TRUE /\ leakedA' = FALSE /\ deterministic' = FALSE
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, completeAll>>

RejectConflictingIdentity ==
    /\ phase = "init" /\ Scenario = "identity-conflict"
    /\ phase' = "rejected" /\ rowsState' = "none" /\ dedupCount' = 0
    /\ leakedA' = FALSE /\ deterministic' = FALSE
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, matched, completeAll>>

PublishExactFive ==
    /\ phase = "admitted"
    /\ Scenario \in {"success", "reorder", "identity-repeat"}
    /\ phase' = "published" /\ rowsState' = "exact-five" /\ dedupCount' = 4
    /\ deterministic' = (Scenario = "reorder") /\ leakedA' = FALSE
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, matched, completeAll>>

PublishBOnly ==
    /\ phase = "admitted"
    /\ Scenario \in {"coverage-removed-filtered", "cross-account"}
    /\ phase' = "published" /\ rowsState' = "B-only" /\ dedupCount' = 2
    /\ leakedA' = FALSE /\ deterministic' = FALSE
    /\ UNCHANGED <<filter, foldOrder, statusA, statusB, matched, completeAll>>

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