------------------------ MODULE ReferenceWorkspace ------------------------
EXTENDS Naturals
CONSTANT ClearAfterPage
ASSUME ClearAfterPage \in BOOLEAN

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
