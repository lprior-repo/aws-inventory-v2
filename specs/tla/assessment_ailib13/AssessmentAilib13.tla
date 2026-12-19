----------------------------- MODULE AssessmentAilib13 -----------------------------
(*** Bounded queue question pack: captured scope coverage admits the five
offline inventory questions for one subject kind. Scenario "happy" runs both
accounts fully covered, "removed" drops one account's queue scope entry, and
"repeat" duplicates one queue identity. Mirrors crates/assessment/src/query/
library/decision.rs coverage fold and library.rs covered_inventory_tables. ***)
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANT Scenario, Accounts, Regions, Ids, Kinds, States, Unfiltered

ASSUMPTION Scenario \in {"happy", "removed", "repeat"}
ASSUMPTION Accounts = {a1, a2}
ASSUMPTION Regions = {r1, r2}
ASSUMPTION Ids = {"qa", "qb", "qc", "qd", "qdup"}
ASSUMPTION Kinds = {"sqs", "ec2"}
ASSUMPTION States = {"fifo", "standard"}
ASSUMPTION Unfiltered = "unfiltered"
ASSUMPTION Unfiltered \notin Accounts

Row == [account: Accounts, region: Regions, id: Ids, kind: Kinds,
        state: States, observed: BOOL, complete: BOOL]

RowsFor(scenario) ==
  LET base == <<
    [account |-> a1, region |-> r1, id |-> "qa", kind |-> "sqs",
     state |-> "fifo",     observed |-> TRUE,  complete |-> TRUE],
    [account |-> a1, region |-> r1, id |-> "qb", kind |-> "sqs",
     state |-> "standard", observed |-> TRUE,  complete |-> FALSE],
    [account |-> a2, region |-> r2, id |-> "qc", kind |-> "sqs",
     state |-> "fifo",     observed |-> FALSE, complete |-> FALSE],
    [account |-> a2, region |-> r1, id |-> "qd", kind |-> "sqs",
     state |-> "standard", observed |-> TRUE,  complete |-> TRUE],
    [account |-> a2, region |-> r1, id |-> "xe", kind |-> "ec2",
     state |-> "standard", observed |-> TRUE,  complete |-> TRUE]
  >> IN
    CASE scenario = "removed" -> <<base[1], base[2], base[3], base[5]>>
    [] scenario = "repeat" -> <<base[1], base[1], base[2], base[3], base[4], base[5]>>
    [] scenario = "happy" -> base

(*** Coverage entries mirror CoverageReport::scopes: a removed scope has no
entry at all, so it can never match and never becomes a zero aggregate. ***)
EntriesFor(scenario) ==
  CASE scenario = "removed" -> {a1}
  [] scenario = "happy" -> Accounts
  [] scenario = "repeat" -> Accounts

StatusFor(scenario, account) ==
  CASE scenario = "removed" -> IF account = a1 THEN "complete" ELSE "missing"
  [] scenario = "happy" -> "complete"
  [] scenario = "repeat" -> "complete"

Rev(s, i) ==
  IF i = Len(s) + 1 THEN <<>> ELSE <<s[i]>> \o Rev(s, i + 1)

CountFrom(s, account) ==
  Cardinality({i \in DOMAIN s : s[i].kind = "sqs" /\ s[i].account = account})

SelectedFor(filter) ==
  IF filter = Unfiltered THEN Accounts ELSE {filter}

AdmittedFor(filter, entries, status) ==
  IF filter = Unfiltered
  THEN \A a \in entries : status(a) = "complete"
  ELSE filter \in entries /\ status(filter) = "complete"

CoveredIndex(i, rows, filter, entries, status) ==
  rows[i].kind = "sqs"
  /\ rows[i].account \in SelectedFor(filter)
  /\ rows[i].account \in entries
  /\ status(rows[i].account) = "complete"

Vars == <<Rows, CovEntries, CovStatus, Filter, Admitted, ResultRows,
           CountByAccount, CountByState, OrderA, OrderB>>

Init ==
  LET rows == RowsFor(Scenario)
      entries == EntriesFor(Scenario)
      status == [a \in Accounts |-> StatusFor(Scenario, a)] IN
  /\ Rows = rows
  /\ CovEntries = entries
  /\ CovStatus = status
  /\ Filter \in Accounts \cup {Unfiltered}
  /\ OrderA = rows
  /\ OrderB = Rev(rows, 1)
  /\ ComputeResults

Step == ChooseFilter /\ ComputeResults

ChooseFilter ==
  Filter' \in Accounts \cup {Unfiltered}
  /\ UNCHANGED <<Rows, CovEntries, CovStatus, Admitted, ResultRows,
                  CountByAccount, CountByState, OrderA, OrderB>>

ComputeResults ==
  LET entries == CovEntries
      status == CovStatus
      result == {i \in DOMAIN Rows : CoveredIndex(i, Rows, Filter, entries, status)}
      counts == [a \in {Rows[i].account : i \in result}
                 |-> Cardinality({i \in result : Rows[i].account = a})]
      groups == {<<Rows[i].account, Rows[i].region, Rows[i].state>> : i \in result /\ Rows[i].observed}
      state_counts ==
        [g \in groups
         |-> Cardinality({i \in result : Rows[i].observed
                          /\ <<Rows[i].account, Rows[i].region, Rows[i].state>> = g})] IN
  /\ Admitted' = AdmittedFor(Filter, entries, status)
  /\ ResultRows' = {Rows[i] : i \in result}
  /\ CountByAccount' = counts
  /\ CountByState' = state_counts
  /\ UNCHANGED <<Rows, CovEntries, CovStatus, Filter, OrderA, OrderB>>

Spec == Init /\ [][Step]_Vars

TypeOK ==
  Rows \in Seq(Row)
  /\ CovEntries \subseteq Accounts
  /\ CovStatus \in [Accounts -> {"complete", "missing"}]
  /\ Filter \in Accounts \cup {Unfiltered}
  /\ Admitted \in BOOL
  /\ ResultRows \subseteq {r \in Row : r.kind = "sqs"}
  /\ CountByAccount \in [SUBSET Accounts -> Int]
  /\ CountByState \in [{<<a, r, s>> : a \in Accounts, r \in Regions, s \in States} -> Int]

(*** A scope with no complete entry never contributes a row or a zero count. ***)
NoInventedZero ==
  \A a \in Accounts :
    (a \notin CovEntries \/ CovStatus[a] # "complete")
      => a \notin DOMAIN CountByAccount

ExactCounts ==
  \A a \in DOMAIN CountByAccount :
    CountByAccount[a] =
      Cardinality({i \in DOMAIN Rows :
        Rows[i].kind = "sqs"
        /\ Rows[i].account = a
        /\ Rows[i].account \in CovEntries
        /\ CovStatus[Rows[i].account] = "complete"
        /\ (Filter = Unfiltered \/ Rows[i].account = Filter)})
    /\ CountByAccount[a] > 0

NoCrossAccountRows ==
  \A r \in ResultRows : Filter = Unfiltered \/ r.account = Filter

KindIsolation ==
  (\A r \in ResultRows : r.kind = "sqs")
  /\ Cardinality({i \in DOMAIN Rows : Rows[i].kind = "ec2"}) >= 1

OrderDeterministic ==
  [a \in Accounts |-> CountFrom(OrderA, a)] = [a \in Accounts |-> CountFrom(OrderB, a)]

StateSumConservation ==
  (\A g \in DOMAIN CountByState : CountByState[g] > 0)
  /\ SUM {CountByState[g] : g \in DOMAIN CountByState} =
       Cardinality({i \in DOMAIN Rows :
         Rows[i].kind = "sqs"
         /\ Rows[i].observed
         /\ Rows[i].account \in CovEntries
         /\ CovStatus[Rows[i].account] = "complete"
         /\ (Filter = Unfiltered \/ Rows[i].account = Filter)})

RepeatAggregated ==
  Scenario = "repeat" => (CountByAccount[a1] = 3 /\ CountByState[<<a1, r1, "fifo">>] = 2)

NotReachedHappyExact == CountByAccount[a1] # 2
NotReachedRemovedRejection == Filter = "a2" => Admitted
RepeatNotCounted == CountByAccount[a1] # 3
=============================================================================
