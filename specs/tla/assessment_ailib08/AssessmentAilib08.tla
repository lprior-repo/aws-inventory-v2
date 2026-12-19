---- MODULE AssessmentAilib08 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario

AccountA == "111111111111"
AccountB == "222222222222"
AccountNone == "999999999999"
RegionEast == "us-east-1"
RegionWest == "us-west-2"
KindLB == "AWS::ElasticLoadBalancing::LoadBalancer"

Row(account, region, id, state, observed, complete, reason) ==
  [account |-> account, region |-> region, id |-> id, state |-> state,
   observed |-> observed, complete |-> complete, reason |-> reason]

BaseRows == {
  Row(AccountA, RegionEast, "lb-a", "active", TRUE, TRUE, "none"),
  Row(AccountA, RegionEast, "lb-d", "active", FALSE, TRUE, "none"),
  Row(AccountB, RegionWest, "lb-b", "provisioning", TRUE, TRUE, "none"),
  Row(AccountB, RegionWest, "lb-c", "active", TRUE, FALSE, "detail-unavailable")
}

RepeatedRows == BaseRows \cup {Row(AccountA, RegionEast, "lb-a", "active", TRUE, TRUE, "none")}

Scope(account, region, status) ==
  [account |-> account, region |-> region, kind |-> KindLB, status |-> status]

FullCoverage == {Scope(AccountA, RegionEast, "complete"),
                  Scope(AccountB, RegionWest, "complete")}

RemovedCoverage == {Scope(AccountA, RegionEast, "missing"),
                     Scope(AccountB, RegionWest, "complete")}

CoverageFor(scenario) ==
  IF scenario = "adverse" THEN RemovedCoverage ELSE FullCoverage

ScopeMatches(scope, account, region) ==
  scope.kind = KindLB
  /\ (account = "" \/ scope.account = account)
  /\ (region = "" \/ scope.region = region)

Admitted(scopes, account, region) ==
  LET matched == {s \in scopes : ScopeMatches(s, account, region)}
  IN Cardinality(matched) > 0 /\ \A s \in matched : s.status = "complete"

RowMatches(row, account, region) ==
  (account = "" \/ row.account = account)
  /\ (region = "" \/ row.region = region)

IdKey(row) == <<row.account, row.region, row.id>>

MinKey(keys) == CHOOSE k \in keys : \A k2 \in keys : k2 <= k

SortedKeys(keys) ==
  IF keys = {} THEN <<>>
  ELSE LET k == MinKey(keys) IN <<k>> \o SortedKeys(keys \ {k})

IdentifiersSeq(rows, account, region) ==
  SortedKeys({IdKey(r) \in rows : RowMatches(r, account, region)})

AccountCounts(rows) ==
  [a \in {r.account : r \in rows} |-> Cardinality({r \in rows : r.account = a})]

RegionCounts(rows) ==
  [g \in {r.region : r \in rows} |-> Cardinality({r \in rows : r.region = g})]

StateKey(row) == <<row.account, row.region, row.state>>

StateGroups(rows) ==
  [g \in {StateKey(r) : r \in rows /\ r.observed} |->
    Cardinality({r \in rows : StateKey(r) = g})]

MissingRows(rows, account, region) ==
  {r \in rows : \r.complete /\ RowMatches(r, account, region)}

RowsFor(scenario) == IF scenario = "boundary" THEN RepeatedRows ELSE BaseRows

VARIABLES phase, queryKind, queryAccount, queryRegion,
          publishedIds, publishedAccountCounts, publishedRegionCounts,
          publishedStates, publishedMissing, error

vars == <<phase, queryKind, queryAccount, queryRegion,
          publishedIds, publishedAccountCounts, publishedRegionCounts,
          publishedStates, publishedMissing, error>>

Init ==
  /\ Scenario \in {"happy", "adverse", "boundary"}
  /\ phase = "ready"
  /\ queryKind = "none"
  /\ queryAccount = ""
  /\ queryRegion = ""
  /\ publishedIds = <<>>
  /\ publishedAccountCounts = [a \in {} |-> 0]
  /\ publishedRegionCounts = [g \in {} |-> 0]
  /\ publishedStates = [g \in {} |-> 0]
  /\ publishedMissing = {}
  /\ error = "none"

RunQuery(account, region, kind) ==
  /\ phase = "ready"
  /\ phase' = "queried"
  /\ queryKind' = kind
  /\ queryAccount' = account
  /\ queryRegion' = region
  /\ IF Admitted(CoverageFor(Scenario), account, region)
     THEN /\ publishedIds' = IdentifiersSeq(RowsFor(Scenario), account, region)
          /\ publishedAccountCounts' =
               AccountCounts({r \in RowsFor(Scenario) : RowMatches(r, account, region)})
          /\ publishedRegionCounts' =
               RegionCounts({r \in RowsFor(Scenario) : RowMatches(r, account, region)})
          /\ publishedStates' =
               StateGroups({r \in RowsFor(Scenario) : RowMatches(r, account, region)})
          /\ publishedMissing' = MissingRows(RowsFor(Scenario), account, region)
          /\ error' = "none"
     ELSE /\ publishedIds' = <<>>
          /\ publishedAccountCounts' = [a \in {} |-> 0]
          /\ publishedRegionCounts' = [g \in {} |-> 0]
          /\ publishedStates' = [g \in {} |-> 0]
          /\ publishedMissing' = {}
          /\ error' = "coverage-incomplete"

Next ==
  /\ RunQuery("", "", "unfiltered")
  \/ RunQuery(AccountA, RegionEast, "scoped")
  \/ RunQuery(AccountA, "", "scoped")
  \/ RunQuery(AccountB, "", "scoped")
  \/ RunQuery(AccountB, RegionWest, "scoped")
  \/ RunQuery(AccountNone, "", "scoped")
  \/ (phase = "queried" /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ Scenario \in {"happy", "adverse", "boundary"}
  /\ phase \in {"ready", "queried"}
  /\ Len(publishedIds) <= 5
  /\ error \in {"none", "coverage-incomplete"}
  /\ queryKind \in {"none", "unfiltered", "scoped"}
  /\ queryAccount \in {"", AccountA, AccountB, AccountNone}
  /\ queryRegion \in {"", RegionEast, RegionWest}

NoFabricatedZero ==
  error = "coverage-incomplete" =>
    /\ publishedIds = <<>>
    /\ publishedAccountCounts = [a \in {} |-> 0]
    /\ publishedRegionCounts = [g \in {} |-> 0]
    /\ publishedStates = [g \in {} |-> 0]
    /\ publishedMissing = {}

CrossAccountExcluded ==
  queryKind = "scoped" =>
    \A key \in publishedIds : key[1] = queryAccount

PublishedMatchesSortedIds ==
  (queryKind # "none" /\ error = "none") =>
    publishedIds = IdentifiersSeq(RowsFor(Scenario), queryAccount, queryRegion)

HappyWitness ==
  Scenario = "happy" /\ phase = "queried" /\ queryKind = "unfiltered"
  /\ publishedIds = <<IdKey(Row(AccountA, RegionEast, "lb-a", "active", TRUE, TRUE, "none")),
                      IdKey(Row(AccountA, RegionEast, "lb-d", "active", FALSE, TRUE, "none")),
                      IdKey(Row(AccountB, RegionWest, "lb-b", "provisioning", TRUE, TRUE, "none")),
                      IdKey(Row(AccountB, RegionWest, "lb-c", "active", TRUE, FALSE, "detail-unavailable"))>>
  /\ publishedAccountCounts = [AccountA |-> 2, AccountB |-> 2]
  /\ publishedRegionCounts = [RegionEast |-> 2, RegionWest |-> 2]
  /\ publishedStates = [<<AccountA, RegionEast, "active>> |-> 1,
                         <<AccountB, RegionWest, "active>> |-> 1,
                         <<AccountB, RegionWest, "provisioning>> |-> 1]
  /\ publishedMissing = {Row(AccountB, RegionWest, "lb-c", "active", TRUE, FALSE, "detail-unavailable")}

AdverseWitness ==
  Scenario = "adverse"
  /\ \lnot Admitted(RemovedCoverage, "", "")
  /\ \lnot Admitted(RemovedCoverage, AccountA, "")
  /\ \lnot Admitted(RemovedCoverage, AccountA, RegionEast)
  /\ \lnot Admitted(RemovedCoverage, AccountNone, "")
  /\ Admitted(RemovedCoverage, AccountB, "")
  /\ (queryKind = "scoped" /\ queryAccount = AccountB /\ queryRegion = ""
      /\ error = "none"
      /\ publishedIds = <<<<AccountB, RegionWest, "lb-b">>, <<AccountB, RegionWest, "lb-c">>>
      /\ publishedAccountCounts = [AccountB |-> 2])
     \/ (queryKind = "unfiltered" /\ error = "coverage-incomplete" /\ publishedIds = <<>>
         /\ publishedMissing = {})

BoundaryWitness ==
  Scenario = "boundary" /\ phase = "queried" /\ queryKind = "unfiltered"
  /\ publishedIds = <<<<AccountA, RegionEast, "lb-a">>, <<AccountA, RegionEast, "lb-a">>,
        <<AccountA, RegionEast, "lb-d">>, <<AccountB, RegionWest, "lb-b">>,
        <<AccountB, RegionWest, "lb-c">>>
  /\ publishedAccountCounts = [AccountA |-> 3, AccountB |-> 2]
  /\ publishedStates = [<<AccountA, RegionEast, "active>> |-> 2,
                        <<AccountB, RegionWest, "active>> |-> 1,
                        <<AccountB, RegionWest, "provisioning>> |-> 1]
  /\ Cardinality({g \in DOMAIN publishedStates : g[1] = AccountA /\ g[3] = "active"}) = 1

NotReachedHappy == ~HappyWitness
NotReachedAdverse == ~AdverseWitness
NotReachedBoundary == ~BoundaryWitness
====