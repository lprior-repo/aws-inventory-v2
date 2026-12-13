------------------------ MODULE ReferenceWorkspace ------------------------
EXTENDS Naturals
CONSTANT ClearAfterPage
ASSUME ClearAfterPage \in BOOLEAN

\* One physical session under the reference fence. Each source owns a
\* possible edge to a shared target. The transaction may replace either
\* source twice, commit after either page, or roll back and reuse the session.
Sources == {"a", "b"}
Endpoints(edges) == IF edges = {} THEN {} ELSE edges \cup {"target"}
Delta(a,b) == (a \ b) \cup (b \ a)

VARIABLES durable, published, rows, pending, sources, desired, staged,
          expected, expectedPending, pages
vars == <<durable, published, rows, pending, sources, desired, staged,
          expected, expectedPending, pages>>

Init ==
    /\ durable \in SUBSET Sources
    /\ rows = durable /\ expected = durable
    /\ published = {} /\ pending = {} /\ expectedPending = {}
    /\ sources = {} /\ desired = {} /\ staged = {}
    /\ pages = 0

\* selection::begin, write::batch, write::finish. The oracle applies the
\* current replacement directly, independently of the session's staging rows.
Page(s, wanted) ==
    LET chosen == sources \cup {s}
        edges == desired \cup wanted
        after == (rows \ chosen) \cup edges
        changed == staged \cup Endpoints(Delta(rows, after))
        oracle == (expected \ {s}) \cup wanted
    IN  /\ pages < 2
        /\ rows' = after /\ pending' = pending \cup changed
        /\ expected' = oracle
        /\ expectedPending' = expectedPending \cup Endpoints(Delta(expected, oracle))
        /\ sources' = IF ClearAfterPage THEN {} ELSE chosen
        /\ desired' = IF ClearAfterPage THEN {} ELSE edges
        /\ staged' = IF ClearAfterPage THEN {} ELSE changed
        /\ pages' = pages + 1
        /\ UNCHANGED <<durable, published>>

\* Pending::flush and COMMIT publish together. ON COMMIT DELETE ROWS
\* clears the workspace. Rollback restores the same empty starting state.
EndTx(commit) ==
    /\ pages > 0
    /\ durable' = IF commit THEN rows ELSE durable
    /\ published' = IF commit THEN published \cup pending ELSE published
    /\ rows' = durable' /\ expected' = durable'
    /\ pending' = {} /\ expectedPending' = {}
    /\ sources' = {} /\ desired' = {} /\ staged' = {}
    /\ pages' = 0

Next == (\E s \in Sources : \E wanted \in SUBSET {s} : Page(s, wanted))
        \/ EndTx(TRUE) \/ EndTx(FALSE)
Spec == Init /\ [][Next]_vars
PageIsolation == rows = expected /\ pending = expectedPending
=============================================================================
