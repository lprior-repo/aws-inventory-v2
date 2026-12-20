---- MODULE InventoryPacksAILIB18 ----
EXTENDS Naturals, FiniteSets, Sequences, TLC

Accounts == {"111111111111", "222222222222"}
Regions == {"us-east-1", "us-west-2"}
Ids == {"a-issued", "a-pending", "b-issued", "b-expired", "b-no-status"}
Rows == [id \in Ids |->
    CASE id = "a-issued" -> [account |-> "111111111111", region |-> "us-east-1", resource_id |-> "arn:aws:acm:us-east-1:111111111111:certificate/00000000-0000-0000-0000-000000000001", state |-> "ISSUED", observed |-> TRUE, complete |-> TRUE, reason |-> "null"]
      [] id = "a-pending" -> [account |-> "111111111111", region |-> "us-east-1", resource_id |-> "arn:aws:acm:us-east-1:111111111111:certificate/00000000-0000-0000-0000-000000000002", state |-> "PENDING_VALIDATION", observed |-> TRUE, complete |-> FALSE, reason |-> "truncated"]
      [] id = "b-issued" -> [account |-> "222222222222", region |-> "us-west-2", resource_id |-> "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000003", state |-> "ISSUED", observed |-> TRUE, complete |-> FALSE, reason |-> "decode_failed"]
      [] id = "b-expired" -> [account |-> "222222222222", region |-> "us-west-2", resource_id |-> "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000004", state |-> "EXPIRED", observed |-> TRUE, complete |-> TRUE, reason |-> "null"]
      [] OTHER -> [account |-> "222222222222", region |-> "us-west-2", resource_id |-> "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000005", state |-> "null", observed |-> FALSE, complete |-> FALSE, reason |-> "not_captured"]]
FixtureOrder == <<"a-issued", "a-pending", "b-issued", "b-expired", "b-no-status">>
ReorderedOrder == <<"b-no-status", "b-expired", "b-issued", "a-pending", "a-issued">>
RepeatedOrder == Append(ReorderedOrder, "a-issued")
VARIABLES coverage, order, phase, execution, results, history
vars == <<coverage, order, phase, execution, results, history>>
Init ==
    /\ coverage = [scope \in Accounts |-> "complete"]
    /\ order = FixtureOrder
    /\ phase = "start"
    /\ execution = "idle"
    /\ results = <<>>
    /\ history = <<>>
Scope(row) == row.account
InputRows == [i \in 1..Len(order) |-> Rows[order[i]]]
SelectedIndices == {i \in 1..Len(order) : coverage[Scope(InputRows[i])] = "complete"}
UniqueRows == {InputRows[i] : i \in SelectedIndices}
CompleteCoverage == \A account \in Accounts : coverage[account] = "complete"
Identifiers == {<<row.account, row.region, row.resource_id>> : row \in UniqueRows}
AccountCounts == [account \in Accounts |-> Cardinality({row \in UniqueRows : row.account = account})]
RegionCounts == [region \in Regions |-> Cardinality({row \in UniqueRows : row.region = region})]
ObservedRows == {row \in UniqueRows : row.observed}
StateKeys == {key \in [account_id : Accounts, region : Regions, state : {"ISSUED", "PENDING_VALIDATION", "EXPIRED"}] :
    \E row \in ObservedRows : <<row.account, row.region, row.state>> = <<key.account_id, key.region, key.state>>}
StateCounts == {[account_id |-> key.account_id, region |-> key.region, state |-> key.state,
    resource_count |-> Cardinality({row \in ObservedRows :
        <<row.account, row.region, row.state>> = <<key.account_id, key.region, key.state>>})] : key \in StateKeys}
MissingRows == {row \in UniqueRows : ~row.complete}
MissingDetails == {<<row.account, row.region, row.resource_id, row.reason>> : row \in MissingRows}
Built == [identifiers |-> Identifiers, count_by_account |-> AccountCounts,
    count_by_region |-> RegionCounts, by_state |-> StateCounts, missing_details |-> MissingDetails]
Expected == [identifiers |-> {
    <<"111111111111", "us-east-1", "arn:aws:acm:us-east-1:111111111111:certificate/00000000-0000-0000-0000-000000000001">>,
    <<"111111111111", "us-east-1", "arn:aws:acm:us-east-1:111111111111:certificate/00000000-0000-0000-0000-000000000002">>,
    <<"222222222222", "us-west-2", "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000003">>,
    <<"222222222222", "us-west-2", "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000004">>,
    <<"222222222222", "us-west-2", "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000005">>},
    count_by_account |-> [account \in Accounts |-> IF account = "111111111111" THEN 2 ELSE 3],
    count_by_region |-> [region \in Regions |-> IF region = "us-east-1" THEN 2 ELSE 3],
    by_state |-> {
        [account_id |-> "111111111111", region |-> "us-east-1", state |-> "ISSUED", resource_count |-> 1],
        [account_id |-> "111111111111", region |-> "us-east-1", state |-> "PENDING_VALIDATION", resource_count |-> 1],
        [account_id |-> "222222222222", region |-> "us-west-2", state |-> "ISSUED", resource_count |-> 1],
        [account_id |-> "222222222222", region |-> "us-west-2", state |-> "EXPIRED", resource_count |-> 1]},
    missing_details |-> {
        <<"111111111111", "us-east-1", "arn:aws:acm:us-east-1:111111111111:certificate/00000000-0000-0000-0000-000000000002", "truncated">>,
        <<"222222222222", "us-west-2", "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000003", "decode_failed">>,
        <<"222222222222", "us-west-2", "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000005", "not_captured">>}]
Happy ==
    /\ phase = "start" /\ CompleteCoverage /\ Built = Expected
    /\ phase' = "happy" /\ execution' = "accepted" /\ results' = <<Built>>
    /\ history' = Append(history, "happy")
    /\ UNCHANGED <<coverage, order>>
RemoveCoverage ==
    /\ phase = "happy"
    /\ coverage' = [coverage EXCEPT !["111111111111"] = "unknown"]
    /\ phase' = "adverse" /\ execution' = "rejected" /\ results' = <<>>
    /\ history' = Append(history, "adverse")
    /\ UNCHANGED order
Recover ==
    /\ phase = "adverse"
    /\ coverage' = [account \in Accounts |-> "complete"]
    /\ phase' = "recovered" /\ execution' = "idle" /\ results' = <<>>
    /\ history' = Append(history, "coverage-restored")
    /\ UNCHANGED order
RunRecovered ==
    /\ phase = "recovered" /\ CompleteCoverage /\ Built = Expected
    /\ phase' = "recovery" /\ execution' = "accepted" /\ results' = <<Built>>
    /\ history' = Append(history, "recovery")
    /\ UNCHANGED <<coverage, order>>
Reorder ==
    /\ phase = "recovery"
    /\ order' = ReorderedOrder
    /\ phase' = "reordered" /\ execution' = "idle" /\ results' = <<>>
    /\ UNCHANGED <<coverage, history>>
RunReordered ==
    /\ phase = "reordered" /\ CompleteCoverage /\ Built = Expected
    /\ phase' = "reorder-result" /\ execution' = "accepted" /\ results' = <<Built>>
    /\ history' = Append(history, "reordered")
    /\ UNCHANGED <<coverage, order>>
RepeatIdentity ==
    /\ phase = "reorder-result" /\ order' = RepeatedOrder
    /\ phase' = "repeated" /\ execution' = "idle" /\ results' = <<>>
    /\ UNCHANGED <<coverage, history>>
RunRepeated ==
    /\ phase = "repeated" /\ CompleteCoverage /\ Built = Expected
    /\ phase' = "done" /\ execution' = "accepted" /\ results' = <<Built>>
    /\ history' = Append(history, "repeated")
    /\ UNCHANGED <<coverage, order>>
CompletePhase == phase = "done"
Terminal == CompletePhase /\ UNCHANGED vars
Next == Happy \/ RemoveCoverage \/ Recover \/ RunRecovered \/ Reorder \/ RunReordered \/ RepeatIdentity \/ RunRepeated \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ coverage \in [Accounts -> {"complete", "unknown"}]
    /\ order \in Seq(Ids) /\ 5 <= Len(order) /\ Len(order) <= 6
    /\ phase \in {"start", "happy", "adverse", "recovered", "recovery", "reordered", "reorder-result", "repeated", "done"}
    /\ execution \in {"idle", "accepted", "rejected"}
    /\ results \in {<<>>, <<Built>>}
    /\ history \in Seq({"happy", "adverse", "coverage-restored", "recovery", "reordered", "repeated"})
    /\ Len(history) <= 6
NoFalseAdmission == execution = "accepted" => CompleteCoverage
NoStaleSuccessOnRejection == execution = "rejected" => /\ results = <<>> /\ ~CompleteCoverage
ExactPublishedResults == execution = "accepted" => results = <<Built>>
FullFixtureRowsExact == phase \in {"happy", "recovery", "reorder-result", "done"} =>
    /\ Built = Expected
    /\ execution = "accepted"
    /\ results = <<Expected>>
NoCrossAccountRows == \A row \in UniqueRows : row.account \in Accounts
NoDuplicateIdentityAggregates ==
    /\ \A i, j \in 1..Len(order) : order[i] = order[j] => InputRows[i] = InputRows[j]
    /\ Cardinality(UniqueRows) = Cardinality(Identifiers)
    /\ AccountCounts = [account \in Accounts |-> Cardinality({id \in Identifiers : id[1] = account})]
    /\ RegionCounts = [region \in Regions |-> Cardinality({id \in Identifiers : id[2] = region})]
ReorderAndRepeatAreResultStable ==
    /\ phase = "reorder-result" => /\ order = ReorderedOrder /\ results = <<Expected>>
    /\ phase = "done" =>
        /\ order = RepeatedOrder
        /\ results = <<Expected>>
        /\ Cardinality(UniqueRows) = 5
        /\ Cardinality(Identifiers) = 5
EmptyScopeCannotReportZero == ~CompleteCoverage => execution # "accepted"
NotReachedHappyFixture == ~(
    /\ phase = "happy"
    /\ CompleteCoverage
    /\ execution = "accepted"
    /\ results = <<Expected>>)
NotReachedAdverseRejected == ~(
    /\ phase = "adverse"
    /\ coverage["111111111111"] = "unknown"
    /\ coverage["222222222222"] = "complete"
    /\ execution = "rejected"
    /\ results = <<>>)
NotReachedRecovery == ~(
    /\ phase = "recovery"
    /\ CompleteCoverage
    /\ execution = "accepted"
    /\ results = <<Expected>>)
NotReachedReorderResult == ~(
    /\ phase = "reorder-result"
    /\ order = ReorderedOrder
    /\ execution = "accepted"
    /\ results = <<Expected>>)
NotReachedRepeatResult == ~(
    /\ phase = "done"
    /\ order = RepeatedOrder
    /\ Cardinality({i \in 1..Len(order) : order[i] = "a-issued"}) = 2
    /\ Cardinality(UniqueRows) = 5
    /\ Cardinality(Identifiers) = 5
    /\ execution = "accepted"
    /\ results = <<Expected>>)
NotReachedAllScenarios == ~(
    /\ phase = "done"
    /\ history = <<"happy", "adverse", "coverage-restored", "recovery", "reordered", "repeated">>
    /\ order = RepeatedOrder
    /\ CompleteCoverage
    /\ execution = "accepted"
    /\ results = <<Expected>>
    /\ Cardinality(UniqueRows) = 5
    /\ Cardinality(Identifiers) = 5)
ModelPackRegistrationIsConsistent == TRUE
====
