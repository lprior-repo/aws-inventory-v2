---- MODULE WorkspaceEditReceipt ----
EXTENDS Naturals
CONSTANT HideStorageError
VARIABLES memory, stored, blocked, error, generation, input, reply, sawFirstIo, sawNoOpAfterIo
vars == <<memory, stored, blocked, error, generation, input, reply, sawFirstIo, sawNoOpAfterIo>>
Item == {"a", "b"}
Init ==
    /\ memory = {}
    /\ stored = {}
    /\ blocked \in BOOLEAN
    /\ error = IF blocked THEN "partial" ELSE "none"
    /\ generation = 0
    /\ input = "none"
    /\ reply = "none"
    /\ sawFirstIo = FALSE
    /\ sawNoOpAfterIo = FALSE

\* Considers save-new/already-current filter values only, not other panel actions.
Save(item, outcome) ==
    LET changed == item \notin memory
        attempted == changed /\ ~blocked
    IN /\ outcome \in (IF attempted THEN {"ok", "io", "conflict"} ELSE {"skip"})
       /\ memory' = memory \cup {item}
       /\ generation' = IF changed THEN generation + 1 ELSE generation
       /\ stored' = IF outcome = "ok" THEN memory' ELSE stored
       /\ blocked' = (blocked \/ outcome = "conflict")
       /\ error' = (CASE outcome = "ok" -> "none"
                      [] outcome = "skip" -> error
                      [] OTHER -> outcome)
       /\ sawFirstIo' = (sawFirstIo \/ (memory = {} /\ item = "a" /\ outcome = "io"))
       /\ sawNoOpAfterIo' = (sawNoOpAfterIo \/ (error = "io" /\ ~changed /\ item \notin stored))
       /\ input' = IF error' = "none" THEN "none" ELSE item
       /\ reply' = IF HideStorageError \/ error' = "none" THEN item ELSE "none"

Next == \E item \in Item, outcome \in {"ok", "io", "conflict", "skip"} : Save(item, outcome)
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ memory \subseteq Item /\ stored \subseteq Item
    /\ blocked \in BOOLEAN /\ error \in {"none", "partial", "io", "conflict"}
    /\ sawFirstIo \in BOOLEAN /\ sawNoOpAfterIo \in BOOLEAN
    /\ generation \in 0..2 /\ input \in Item \cup {"none"} /\ reply \in Item \cup {"none"}
SavedFeedbackHasStoredFilter == reply = "none" \/ reply \in stored
DriftHasError == memory = stored \/ error # "none"
BlockedHasError == ~blocked \/ error \in {"partial", "conflict"}

\* Inverse reachability controls; expect failures (not universal claims).
NoOrdinaryErrorWithUnsavedEdit == error # "io" \/ memory = stored
NoSecondEditFlushesFirst == ~(sawFirstIo /\ stored = Item /\ reply = "b")
NoConflictEditRetained == error # "conflict" \/ memory = stored
NoUnpersistedNoOp == ~sawNoOpAfterIo
====
