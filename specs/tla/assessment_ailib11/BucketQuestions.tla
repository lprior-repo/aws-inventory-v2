---- MODULE BucketQuestions ----
EXTENDS Naturals, FiniteSets, Sequences, TLC

CONSTANTS Pack, Subject, NativeKind, CatalogKind

Accounts == {"111111111111", "222222222222"}
BucketKind == "AWS::S3::Bucket"
ScopeRegion == "global"
CoverageStates == {"complete", "unknown"}
AccountFilters == Accounts \cup {"all", "unmatched"}
RegionFilters == {ScopeRegion, "all", "unmatched"}
Ids == {"bucket-a-one", "bucket-a-two", "bucket-b-one", "bucket-b-two"}
FixtureOrder == <<"bucket-a-one", "bucket-a-two", "bucket-b-one", "bucket-b-two">>

RowById == [id \in Ids |->
    CASE id = "bucket-a-one" -> [account |-> "111111111111", region |-> ScopeRegion,
                                  kind |-> CatalogKind, id |-> id,
                                  bucketRegion |-> "us-east-1", stateObserved |-> TRUE,
                                  detail |-> "complete"]
      [] id = "bucket-a-two" -> [account |-> "111111111111", region |-> ScopeRegion,
                                  kind |-> CatalogKind, id |-> id,
                                  bucketRegion |-> "us-west-2", stateObserved |-> TRUE,
                                  detail |-> "truncated"]
      [] id = "bucket-b-one" -> [account |-> "222222222222", region |-> ScopeRegion,
                                  kind |-> CatalogKind, id |-> id,
                                  bucketRegion |-> "", stateObserved |-> FALSE,
                                  detail |-> "decode_failed"]
      [] id = "bucket-b-two" -> [account |-> "222222222222", region |-> ScopeRegion,
                                  kind |-> CatalogKind, id |-> id,
                                  bucketRegion |-> "us-east-1", stateObserved |-> TRUE,
                                  detail |-> "complete"]]

VARIABLES coverage, accountFilter, regionFilter, order, identityConsistent,
          execution, results, reordered, repeated
vars == <<coverage, accountFilter, regionFilter, order, identityConsistent,
          execution, results, reordered, repeated>>

Init ==
    /\ Pack = 11
    /\ Subject = "buckets"
    /\ NativeKind = "aws::s3::bucket"
    /\ coverage = [account \in Accounts |-> "complete"]
    /\ accountFilter = "all"
    /\ regionFilter = "all"
    /\ order = FixtureOrder
    /\ identityConsistent = TRUE
    /\ execution = "idle"
    /\ results = <<>>
    /\ reordered = FALSE
    /\ repeated = FALSE

SelectedAccounts == {account \in Accounts : accountFilter = "all" \/ accountFilter = account}
SelectedScopesComplete == SelectedAccounts # {} /\
    (regionFilter = "all" \/ regionFilter = ScopeRegion) /\
    \A account \in SelectedAccounts : coverage[account] = "complete"
NativeKindMatches == NativeKind = "aws::s3::bucket" /\ CatalogKind = BucketKind
InputRows == [index \in 1..Len(order) |-> RowById[order[index]]]
EligibleIndexes == {index \in 1..Len(order) :
    InputRows[index].account \in SelectedAccounts /\
    (regionFilter = "all" \/ InputRows[index].region = regionFilter) /\
    coverage[InputRows[index].account] = "complete" /\
    InputRows[index].region = ScopeRegion /\ InputRows[index].kind = CatalogKind}
UniqueIndexes == {index \in EligibleIndexes :
    \A earlier \in EligibleIndexes : earlier < index =>
        <<InputRows[earlier].account, InputRows[earlier].region,
          InputRows[earlier].kind, InputRows[earlier].id>> #
        <<InputRows[index].account, InputRows[index].region,
          InputRows[index].kind, InputRows[index].id>>}
ProjectedRows == {InputRows[index] : index \in UniqueIndexes}
UniqueIdentities == {<<row.account, row.region, row.kind, row.id>> : row \in ProjectedRows}
Identifiers == {<<row.account, row.region, row.id>> : row \in ProjectedRows}
AccountCounts == [account \in {row.account : row \in ProjectedRows} |->
    Cardinality({index \in UniqueIndexes : InputRows[index].account = account})]
RegionCounts == [region \in {row.region : row \in ProjectedRows} |->
    Cardinality({index \in UniqueIndexes : InputRows[index].region = region})]
ObservedStateRows == {row \in ProjectedRows : row.stateObserved}
ObservedStateKeys == {<<row.account, row.region, row.bucketRegion>> :
                       row \in ObservedStateRows}
StateCounts == {[account_id |-> key[1], region |-> key[2], state |-> key[3],
                  resource_count |-> Cardinality({row \in ObservedStateRows :
                      <<row.account, row.region, row.bucketRegion>> = key})]
                : key \in ObservedStateKeys}
MissingDetails == {<<row.account, row.region, row.id, row.detail>> :
                    row \in {r \in ProjectedRows : r.detail # "complete"}}
BuiltResults == [identifiers |-> Identifiers, count_by_account |-> AccountCounts,
                 count_by_region |-> RegionCounts, by_state |-> StateCounts,
                 missing_details |-> MissingDetails]
ExpectedAll == [identifiers |-> {
                    <<"111111111111", ScopeRegion, "bucket-a-one">>,
                    <<"111111111111", ScopeRegion, "bucket-a-two">>,
                    <<"222222222222", ScopeRegion, "bucket-b-one">>,
                    <<"222222222222", ScopeRegion, "bucket-b-two">>},
                count_by_account |-> [account \in Accounts |-> 2],
                count_by_region |-> [region \in {ScopeRegion} |-> 4],
                by_state |-> {
                    [account_id |-> "111111111111", region |-> ScopeRegion,
                     state |-> "us-east-1", resource_count |-> 1],
                    [account_id |-> "111111111111", region |-> ScopeRegion,
                     state |-> "us-west-2", resource_count |-> 1],
                    [account_id |-> "222222222222", region |-> ScopeRegion,
                     state |-> "us-east-1", resource_count |-> 1]},
                missing_details |-> {
                    <<"111111111111", ScopeRegion, "bucket-a-two", "truncated">>,
                    <<"222222222222", ScopeRegion, "bucket-b-one", "decode_failed">>}]
Admitted == SelectedScopesComplete /\ identityConsistent /\ NativeKindMatches

Run ==
    /\ execution' = IF Admitted THEN "accepted" ELSE "rejected"
    /\ results' = IF Admitted THEN <<BuiltResults>> ELSE <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, order, identityConsistent,
                    reordered, repeated>>
RemoveAccountACoverage ==
    /\ coverage["111111111111"] = "complete"
    /\ coverage' = [coverage EXCEPT !["111111111111"] = "unknown"]
    /\ accountFilter' = "all"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<order, identityConsistent, reordered, repeated>>
RestoreCoverage ==
    /\ coverage' = [account \in Accounts |-> "complete"]
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<accountFilter, regionFilter, order, identityConsistent,
                    reordered, repeated>>
ReorderInput ==
    /\ ~reordered
    /\ order' = [index \in 1..Len(order) |-> order[Len(order) + 1 - index]]
    /\ reordered' = TRUE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, identityConsistent,
                    repeated>>
RepeatIdentity ==
    /\ ~repeated
    /\ Len(order) < 5
    /\ order' = Append(order, "bucket-a-one")
    /\ repeated' = TRUE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, identityConsistent,
                    reordered>>
SelectNoScope ==
    /\ accountFilter' = "unmatched"
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, regionFilter, order, identityConsistent,
                    reordered, repeated>>
Next == Run \/ RemoveAccountACoverage \/ RestoreCoverage \/ ReorderInput \/
        RepeatIdentity \/ SelectNoScope
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Pack \in {11}
    /\ Subject = "buckets"
    /\ NativeKind = "aws::s3::bucket"
    /\ CatalogKind = BucketKind
    /\ coverage \in [Accounts -> CoverageStates]
    /\ accountFilter \in AccountFilters
    /\ regionFilter \in RegionFilters
    /\ order \in Seq(Ids)
    /\ 4 <= Len(order) /\ Len(order) <= 5
    /\ identityConsistent \in BOOLEAN
    /\ execution \in {"idle", "accepted", "rejected"}
    /\ results \in {<<>>, <<BuiltResults>>}
    /\ reordered \in BOOLEAN
    /\ repeated \in BOOLEAN
NoFalseAdmission == execution = "accepted" => Admitted
NoStaleSuccessOnRejection == execution = "rejected" => results = <<>>
ExactPublishedResults == execution = "accepted" => results = <<BuiltResults>>
FullFixtureRowsExact == execution = "accepted" /\ accountFilter = "all" /\ regionFilter = "all"
    => results = <<ExpectedAll>>
RepeatedIdentityDoesNotInflateAggregates == execution = "accepted" /\ repeated /\
    accountFilter = "all" /\ regionFilter = "all" => results = <<ExpectedAll>>
NoCrossAccountRows == execution = "accepted" =>
    \A row \in ProjectedRows : row.account \in SelectedAccounts /\
        row.region = ScopeRegion /\ row.kind = CatalogKind
NoDuplicateIdentityAggregates == execution = "accepted" =>
    Cardinality(UniqueIdentities) = Cardinality(ProjectedRows)
QuestionNames == <<"ailib11.identifiers", "ailib11.count_by_account",
                   "ailib11.count_by_region", "ailib11.by_state",
                   "ailib11.missing_details">>
QuestionIds == <<111, 112, 113, 114, 115>>
ModelPackRegistrationIsConsistent ==
    /\ Pack = 11
    /\ Subject = "buckets"
    /\ NativeKind = "aws::s3::bucket"
    /\ CatalogKind = BucketKind
    /\ QuestionNames = <<"ailib11.identifiers", "ailib11.count_by_account",
                        "ailib11.count_by_region", "ailib11.by_state",
                        "ailib11.missing_details">>
    /\ QuestionIds = <<111, 112, 113, 114, 115>>
ReorderAndRepeatAreResultStable == execution = "accepted" /\ (reordered \/ repeated) /\
    accountFilter = "all" /\ regionFilter = "all" => results = <<ExpectedAll>>
EmptyScopeCannotReportZero == SelectedAccounts = {} => execution # "accepted"
NotReachedBucketHappy == ~(execution = "accepted" /\ accountFilter = "all" /\
    regionFilter = "all" /\ results = <<ExpectedAll>>)
NotReachedBucketAdverse == ~(execution = "rejected" /\ results = <<>> /\
    accountFilter = "all" /\ coverage["111111111111"] = "unknown")
NotReachedBucketBoundary == ~(execution = "accepted" /\ (reordered \/ repeated) /\
    accountFilter = "all" /\ regionFilter = "all" /\ results = <<ExpectedAll>>)

====
