---- MODULE AssessmentAilib04 ----
EXTENDS FiniteSets, Naturals

CONSTANTS Accounts, Regions

Statuses == {"complete", "unknown"}
Filters == {"none"} \cup Accounts

VpcRows == [a \in Accounts |-> {a}]

VARIABLES status, published, rejected, lastFilter, lastPublished
vars == <<status, published, rejected, lastFilter, lastPublished>>

Init ==
  /\ status = [a \in Accounts |-> "complete"]
  /\ published = {}
  /\ rejected = {}
  /\ lastFilter = "none"
  /\ lastPublished = {}

Matching(f) == {a \in Accounts : f = "none" \/ f = a}

AdmittedWith(st, f) ==
  /\ Matching(f) # {}
  /\ \A a \in Matching(f) : st[a] = "complete"

Admitted(f) == AdmittedWith(status, f)

RowsOf(f) == UNION {VpcRows[a] : a \in Matching(f)}

RunQuery(f) ==
  /\ f \in Filters
  /\ status' = status
  /\ IF Admitted(f)
     THEN /\ published' = RowsOf(f)
          /\ rejected' = rejected
     ELSE /\ published' = {}
          /\ rejected' = rejected \cup {f}
  /\ lastFilter' = f
  /\ lastPublished' = IF Admitted(f) THEN RowsOf(f) ELSE {}

SetStatus(a, s) ==
  /\ a \in Accounts
  /\ s \in Statuses
  /\ status' = [status EXCEPT ![a] = s]
  /\ IF AdmittedWith(status', lastFilter)
     THEN /\ published' = RowsOf(lastFilter)
          /\ rejected' = rejected
     ELSE /\ published' = {}
          /\ rejected' = rejected \cup {lastFilter}
  /\ lastFilter' = lastFilter
  /\ lastPublished' = IF AdmittedWith(status', lastFilter) THEN RowsOf(lastFilter) ELSE {}

Next ==
  \/ \E f \in Filters : RunQuery(f)
  \/ \E a \in Accounts, s \in Statuses : SetStatus(a, s)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ status \in [Accounts -> Statuses]
  /\ published \subseteq UNION {VpcRows[a] : a \in Accounts}
  /\ rejected \subseteq Filters
  /\ lastFilter \in Filters
  /\ lastPublished \subseteq UNION {VpcRows[a] : a \in Accounts}

NoInventedZero ==
  lastFilter # "none" /\ Admitted(lastFilter) =>
    /\ published = RowsOf(lastFilter)
    /\ Cardinality(published) > 0

StaleSuccessSuppressed ==
  lastFilter # "none" /\ ~Admitted(lastFilter) =>
    /\ published = {}
    /\ lastFilter \in rejected

NoCrossAccountMatch ==
  lastFilter \in Accounts => published \subseteq VpcRows[lastFilter]

DeterministicRepeat ==
  lastFilter # "none" =>
    lastPublished = IF Admitted(lastFilter) THEN RowsOf(lastFilter) ELSE {}

NoDuplicateAggregation ==
  Cardinality(published) <= Cardinality(Accounts)

ReachedHappy ==
  lastFilter = "none"
  /\ published = UNION {VpcRows[a] : a \in Accounts}
  /\ rejected = {}
  /\ status = [a \in Accounts |-> "complete"]

ReachedAdverse ==
  lastFilter \in Accounts
  /\ status[lastFilter] = "unknown"
  /\ published = {}
  /\ lastFilter \in rejected

ReachedBoundary ==
  lastFilter # "none"
  /\ published = lastPublished
  /\ Cardinality(published) = Cardinality(RowsOf(lastFilter))

NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedBoundary == ~ReachedBoundary
====