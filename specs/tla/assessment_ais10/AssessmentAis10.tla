--------------------------- MODULE AssessmentAis10 ---------------------------
EXTENDS Naturals, Sequences

A == [account |-> "111111111111", id |-> "same", hash |-> 1, body |-> 710, tag |-> 8]
B == [account |-> "222222222222", id |-> "same", hash |-> 2, body |-> 740, tag |-> 9]
Catalog == {A, B}
KeyBytes == 12 + 9 + 10 + 4
Header(r) == KeyBytes + 96
Detail(r) == KeyBytes + r.body + 256 + r.tag + 64
Size(s, cost(_)) == (IF A \in s THEN cost(A) ELSE 0) + (IF B \in s THEN cost(B) ELSE 0)
Budgets == {1024, Detail(A)-1, Detail(A), Size(Catalog, Detail)-1, Size(Catalog, Detail)}
Filters == {"both", "first", "second", "neither"}
Eligible(f, c) == {r \in Catalog : (f = "both" \/ (f = "first" /\ r = A) \/ (f = "second" /\ r = B)) /\ (c = "start" \/ r = B)}
Page(f, c, n) == IF n = 1 /\ A \in Eligible(f,c) THEN {A} ELSE Eligible(f,c)
Cursor(f, c, n) == IF Eligible(f,c) = Catalog /\ n = 1 THEN "afterA" ELSE "end"
Faults == {"none", "wrongAccount", "hashMismatch", "truncated", "badProvenance", "missingDetail"}
VARIABLES phase, filter, after, limit, budget, headers, fault, rows, cursor, retained, prior
vars == <<phase, filter, after, limit, budget, headers, fault, rows, cursor, retained, prior>>
Empty == /\ rows = {} /\ retained = 0 /\ cursor = "absent"
Clear == /\ rows' = {} /\ retained' = 0 /\ cursor' = "absent"
Init == /\ phase = "ready" /\ filter = "both" /\ after = "start" /\ limit = 1
        /\ budget = 1024 /\ headers = {} /\ fault = "none" /\ prior = FALSE /\ Empty
Read == /\ phase \in {"ready", "published"}
        /\ filter' \in Filters /\ after' \in {"start", "afterA"} /\ limit' \in {1,2}
        /\ budget' \in Budgets /\ headers' = Page(filter', after', limit')
        /\ fault' \in (IF headers' = {} THEN {"none"} ELSE Faults)
        /\ prior' = (phase = "published" /\ rows # {})
        /\ phase' = "read" /\ Clear
Actual(r) == IF fault = "wrongAccount" THEN [r EXCEPT !.account = IF r = A THEN B.account ELSE A.account]
             ELSE IF fault = "hashMismatch" THEN [r EXCEPT !.hash = 0] ELSE r
Matches == /\ \A r \in headers : Actual(r) = r
           /\ fault \notin {"truncated", "badProvenance", "missingDetail"}
Fits == Size(headers, Header) <= budget /\ Size(headers, Detail) <= budget
Resolve == /\ phase = "read"
           /\ UNCHANGED <<filter, after, limit, budget, headers, fault, prior>>
           /\ IF Fits /\ Matches
              THEN /\ phase' = "published" /\ rows' = {Actual(r) : r \in headers}
                   /\ retained' = Size(headers, Detail) /\ cursor' = Cursor(filter, after, limit)
              ELSE /\ phase' = IF Fits THEN "incomplete" ELSE "overBudget"
                   /\ Clear
Next == Read \/ Resolve \/ (phase \in {"incomplete", "overBudget"} /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"ready", "read", "published", "incomplete", "overBudget"}
          /\ headers \subseteq Catalog /\ rows \subseteq Catalog /\ prior \in BOOLEAN
          /\ budget \in Budgets /\ limit \in {1,2} /\ filter \in Filters /\ fault \in Faults
          /\ cursor \in {"absent", "end", "afterA"} /\ after \in {"start", "afterA"}
PageBudgetSafety == phase = "published" => (retained <= budget /\ retained = Size(rows, Detail) /\ (limit = 1 => rows # Catalog))
EvidenceSafety == phase = "published" => (fault = "none" /\ rows = headers /\ cursor = Cursor(filter, after, limit))
NoStaleOutput == phase # "published" => Empty
CatalogIdentity == phase = "published" => (rows = Page(filter, after, limit) /\ \A r \in rows : Actual(r) = r)
NotReachedHappy == ~(phase = "published" /\ prior /\ rows = Catalog /\ cursor = "end")
NotReachedFailure == ~(prior /\ phase = "overBudget" /\ headers = Catalog /\ budget + 1 = Size(Catalog, Detail) /\ Empty)
NotReachedEdge == ~(phase = "published" /\ rows = {A} /\ cursor = "afterA" /\ retained = budget)
=============================================================================
