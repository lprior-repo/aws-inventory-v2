---- MODULE InventoryPacks ----
EXTENDS Naturals, FiniteSets, Sequences, TLC

CONSTANTS Pack, Subject, NativeKind

PackNumbers == 1..20
Subjects == <<"instances", "volumes", "snapshots", "vpcs", "subnets", "addresses", "nat-gateways", "load-balancers", "databases", "clusters", "buckets", "functions", "queues", "topics", "containers", "log-groups", "backups", "certificates", "endpoints", "stacks">>
NativeKinds == <<"aws::ec2::instance", "aws::ec2::volume", "aws::ec2::snapshot", "aws::ec2::vpc", "aws::ec2::subnet", "aws::ec2::eip", "aws::ec2::nat_gateway", "aws::elasticloadbalancing::load_balancer", "aws::rds::db_instance", "aws::eks::cluster", "aws::s3::bucket", "aws::lambda::function", "aws::sqs::queue", "aws::sns::topic", "aws::ecs::cluster", "aws::logs::log_group", "aws::backup::backup_vault", "aws::acm::certificate", "aws::ec2::vpc_endpoint", "aws::cloudformation::stack">>
QuestionSlugs == <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
QuestionOrdinals == <<1, 2, 3, 4, 5>>
PackNames == <<"ailib01", "ailib02", "ailib03", "ailib04", "ailib05", "ailib06", "ailib07", "ailib08", "ailib09", "ailib10", "ailib11", "ailib12", "ailib13", "ailib14", "ailib15", "ailib16", "ailib17", "ailib18", "ailib19", "ailib20">>
PackQuestionIds == <<Pack * 10 + 1, Pack * 10 + 2, Pack * 10 + 3, Pack * 10 + 4, Pack * 10 + 5>>
PackQuestionNames == {PackNames[Pack] \o "." \o QuestionSlugs[ordinal] : ordinal \in 1..5}
PackRegistration == [ordinal \in 1..5 |->
    [name |-> PackNames[Pack] \o "." \o QuestionSlugs[ordinal],
     id |-> Pack * 10 + QuestionOrdinals[ordinal]]]
Accounts == {"acct-a", "acct-b"}
Regions == {"us-east-1", "us-west-2", "eu-west-1"}
CoverageStates == {"complete", "unknown"}
AccountFilters == Accounts \cup {"all", "unmatched"}
RegionFilters == Regions \cup {"all", "unmatched"}
StateA == "captured-state-a"
StateB == "captured-state-b"
ScopeKeys == {<<"acct-a", "us-east-1", NativeKind>>, <<"acct-a", "us-west-2", NativeKind>>,
              <<"acct-b", "us-east-1", NativeKind>>, <<"acct-b", "eu-west-1", NativeKind>>}

\* StateA/StateB abstract distinct observed text values from the selected, catalog-validated field.
\* A state-unknown resource has no ByState row, though its identity/detail evidence remains available.
\* Resource identity is the full ResourceKey tuple, not resource_id alone.
RowById == [key \in {"a-1", "a-2", "b-1", "b-2"} |->
    CASE key = "a-1" -> [account |-> "acct-a", region |-> "us-east-1", kind |-> NativeKind,
                         id |-> "a-1", state |-> StateA, state_observed |-> TRUE, detail |-> "complete"]
      [] key = "a-2" -> [account |-> "acct-a", region |-> "us-west-2", kind |-> NativeKind,
                         id |-> "a-2", state |-> "null", state_observed |-> FALSE, detail |-> "not_captured"]
      [] key = "b-1" -> [account |-> "acct-b", region |-> "us-east-1", kind |-> NativeKind,
                         id |-> "a-1", state |-> StateA, state_observed |-> TRUE, detail |-> "complete"]
      [] key = "b-2" -> [account |-> "acct-b", region |-> "eu-west-1", kind |-> NativeKind,
                         id |-> "b-2", state |-> StateB, state_observed |-> TRUE, detail |-> "complete"]]
FixtureOrder == <<"a-1", "a-2", "b-1", "b-2">>
\* Query keys are generated in production as `ailibNN.<Question::slug>` with ID `NN * 10 + ordinal`.

VARIABLES coverage, accountFilter, regionFilter, order, identityConsistent,
          execution, results, reordered, repeated, adverseSeen,
          adverseRejectedSeen, happySeen, reorderResultSeen, repeatResultSeen,
          emptyScopeRejectedSeen, recoverySeen, identityConflictRejectedSeen,
          identityRecoverySeen
vars == <<coverage, accountFilter, regionFilter, order, identityConsistent,
          execution, results, reordered, repeated, adverseSeen,
          adverseRejectedSeen, happySeen, reorderResultSeen, repeatResultSeen,
          emptyScopeRejectedSeen, recoverySeen, identityConflictRejectedSeen,
          identityRecoverySeen>>

Init ==
    /\ Pack \in PackNumbers
    /\ Subject = Subjects[Pack]
    /\ NativeKind = NativeKinds[Pack]
    /\ coverage = [key \in ScopeKeys |-> "complete"]
    /\ accountFilter = "all"
    /\ regionFilter = "all"
    /\ order = FixtureOrder
    /\ identityConsistent = TRUE
    /\ execution = "idle"
    /\ results = <<>>
    /\ reordered = FALSE
    /\ repeated = FALSE
    /\ adverseSeen = FALSE
    /\ adverseRejectedSeen = FALSE
    /\ happySeen = FALSE
    /\ reorderResultSeen = FALSE
    /\ repeatResultSeen = FALSE
    /\ emptyScopeRejectedSeen = FALSE
    /\ recoverySeen = FALSE
    /\ identityConflictRejectedSeen = FALSE
    /\ identityRecoverySeen = FALSE

SelectedScopes == {key \in ScopeKeys :
    (accountFilter = "all" \/ accountFilter = key[1])
        /\ (regionFilter = "all" \/ regionFilter = key[2])
        /\ key[3] = NativeKind}
CoverageComplete == SelectedScopes # {} /\
    \A key \in SelectedScopes : coverage[key] = "complete"
SubjectSupported == Subject = Subjects[Pack] /\ NativeKind = NativeKinds[Pack]
InputRows == [index \in 1..Len(order) |-> RowById[order[index]]]
EligibleInputIndices == {index \in 1..Len(order) :
    <<InputRows[index].account, InputRows[index].region, InputRows[index].kind>> \in SelectedScopes
        /\ coverage[<<InputRows[index].account, InputRows[index].region, InputRows[index].kind>>] = "complete"
        /\ InputRows[index].kind = NativeKind}
ProjectedRows == {InputRows[index] : index \in EligibleInputIndices}
UniqueIdentities == {<<row.account, row.region, row.kind, row.id>> : row \in ProjectedRows}
Identifiers == UniqueIdentities
AccountCounts == [account \in {row.account : row \in ProjectedRows} |->
    Cardinality({row \in ProjectedRows : row.account = account})]
RegionCounts == [region \in {row.region : row \in ProjectedRows} |->
    Cardinality({row \in ProjectedRows : row.region = region})]
ObservedStates == {<<row.account, row.region, row.state>> :
                  row \in {r \in ProjectedRows : r.state_observed}}
StateCounts == {[account_id |-> key[1], region |-> key[2], state |-> key[3],
                  resource_count |-> Cardinality({row \in ProjectedRows :
                      row.state_observed /\ <<row.account, row.region, row.state>> = key})]
                : key \in ObservedStates}
MissingDetails == {<<row.account, row.region, row.id, row.detail>>
                   : row \in {r \in ProjectedRows : r.detail # "complete"}}
BuiltResults == [identifiers |-> {<<row.account, row.region, row.id>> : row \in ProjectedRows},
                 count_by_account |-> AccountCounts,
                 count_by_region |-> RegionCounts,
                 by_state |-> StateCounts,
                 missing_details |-> MissingDetails]
ExpectedAll == [identifiers |-> {
                    <<"acct-a", "us-east-1", "a-1">>,
                    <<"acct-a", "us-west-2", "a-2">>,
                    <<"acct-b", "us-east-1", "a-1">>,
                    <<"acct-b", "eu-west-1", "b-2">>},
                count_by_account |-> [key \in Accounts |-> 2],
                count_by_region |-> [key \in Regions |-> IF key = "us-east-1" THEN 2 ELSE 1],
                by_state |-> {
                    [account_id |-> "acct-a", region |-> "us-east-1", state |-> StateA, resource_count |-> 1],
                    [account_id |-> "acct-b", region |-> "us-east-1", state |-> StateA, resource_count |-> 1],
                    [account_id |-> "acct-b", region |-> "eu-west-1", state |-> StateB, resource_count |-> 1]},
                missing_details |-> {<<"acct-a", "us-west-2", "a-2", "not_captured">>}]
Admitted == CoverageComplete /\ identityConsistent /\ SubjectSupported
AllScopesComplete == \A key \in ScopeKeys : coverage[key] = "complete"

Run ==
    /\ execution' = IF Admitted THEN "accepted" ELSE "rejected"
    /\ results' = IF Admitted THEN <<BuiltResults>> ELSE <<>>
    /\ happySeen' = (happySeen \/ (Admitted /\ accountFilter = "all" /\ regionFilter = "all"
                                  /\ BuiltResults = ExpectedAll))
    /\ adverseRejectedSeen' = (adverseRejectedSeen \/
        (adverseSeen /\ accountFilter = "all" /\ regionFilter = "all" /\ ~Admitted))
    /\ reorderResultSeen' = (reorderResultSeen \/
        (Admitted /\ reordered /\ accountFilter = "all" /\ regionFilter = "all"
         /\ BuiltResults = ExpectedAll))
    /\ repeatResultSeen' = (repeatResultSeen \/
        (Admitted /\ repeated /\ accountFilter = "all" /\ regionFilter = "all"
         /\ BuiltResults = ExpectedAll))
    /\ emptyScopeRejectedSeen' = (emptyScopeRejectedSeen \/
        (SelectedScopes = {} /\ ~Admitted))
    /\ recoverySeen' = (recoverySeen \/
        (adverseRejectedSeen /\ Admitted /\ AllScopesComplete /\ BuiltResults = ExpectedAll))
    /\ identityConflictRejectedSeen' = (identityConflictRejectedSeen \/ ~identityConsistent)
    /\ identityRecoverySeen' = (identityRecoverySeen \/
        (identityConflictRejectedSeen /\ identityConsistent /\ Admitted
         /\ accountFilter = "all" /\ regionFilter = "all" /\ BuiltResults = ExpectedAll))
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, order, identityConsistent,
                    reordered, repeated, adverseSeen>>

RemoveOneScope ==
    /\ coverage[<<"acct-b", "eu-west-1", NativeKind>>] = "complete"
    /\ coverage' = [coverage EXCEPT ![<<"acct-b", "eu-west-1", NativeKind>>] = "unknown"]
    /\ adverseSeen' = TRUE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<accountFilter, regionFilter, order, identityConsistent, reordered,
                    repeated, adverseRejectedSeen, happySeen, reorderResultSeen,
                    repeatResultSeen, emptyScopeRejectedSeen, recoverySeen,
                    identityConflictRejectedSeen, identityRecoverySeen>>
RestoreCoverage ==
    /\ adverseRejectedSeen
    /\ coverage' = [key \in ScopeKeys |-> "complete"]
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<accountFilter, regionFilter, order, identityConsistent, reordered,
                    repeated, adverseSeen, adverseRejectedSeen, happySeen,
                    reorderResultSeen, repeatResultSeen, emptyScopeRejectedSeen,
                    recoverySeen, identityConflictRejectedSeen, identityRecoverySeen>>
SelectAccountA ==
    /\ accountFilter' = "acct-a"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, order, identityConsistent, reordered, repeated,
                    adverseSeen, adverseRejectedSeen, happySeen, reorderResultSeen,
                    repeatResultSeen, emptyScopeRejectedSeen, recoverySeen,
                    identityConflictRejectedSeen, identityRecoverySeen>>
SelectAllScopes ==
    /\ accountFilter' = "all"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, order, identityConsistent, reordered, repeated,
                    adverseSeen, adverseRejectedSeen, happySeen, reorderResultSeen,
                    repeatResultSeen, emptyScopeRejectedSeen, recoverySeen,
                    identityConflictRejectedSeen, identityRecoverySeen>>
SelectEmptyScope ==
    /\ accountFilter' = "unmatched"
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, regionFilter, order, identityConsistent, reordered,
                    repeated, adverseSeen, adverseRejectedSeen, happySeen, reorderResultSeen,
                    repeatResultSeen, emptyScopeRejectedSeen, recoverySeen,
                    identityConflictRejectedSeen, identityRecoverySeen>>
ReorderInput ==
    /\ ~reordered
    /\ order' = [i \in 1..Len(order) |-> order[Len(order) + 1 - i]]
    /\ reordered' = TRUE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, identityConsistent,
                    repeated, adverseSeen, adverseRejectedSeen, happySeen,
                    reorderResultSeen, repeatResultSeen, emptyScopeRejectedSeen,
                    recoverySeen, identityConflictRejectedSeen, identityRecoverySeen>>
RepeatIdentity ==
    /\ ~repeated
    /\ Len(order) < 5
    /\ order' = Append(order, "a-1")
    /\ repeated' = TRUE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, identityConsistent,
                    reordered, adverseSeen, adverseRejectedSeen, happySeen,
                    reorderResultSeen, repeatResultSeen, emptyScopeRejectedSeen,
                    recoverySeen, identityConflictRejectedSeen, identityRecoverySeen>>
ConflictIdentity ==
    /\ identityConsistent
    /\ identityConsistent' = FALSE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, order, reordered, repeated,
                    adverseSeen, adverseRejectedSeen, happySeen, reorderResultSeen,
                    repeatResultSeen, emptyScopeRejectedSeen, recoverySeen,
                    identityConflictRejectedSeen, identityRecoverySeen>>
RecoverIdentity ==
    /\ ~identityConsistent
    /\ identityConsistent' = TRUE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, order, reordered, repeated,
                    adverseSeen, adverseRejectedSeen, happySeen, reorderResultSeen,
                    repeatResultSeen, emptyScopeRejectedSeen, recoverySeen,
                    identityConflictRejectedSeen, identityRecoverySeen>>
Next == Run \/ RemoveOneScope \/ RestoreCoverage \/ SelectAccountA \/ SelectAllScopes \/
        SelectEmptyScope \/ ReorderInput \/ RepeatIdentity \/ ConflictIdentity \/ RecoverIdentity
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Pack \in PackNumbers
    /\ Subject = Subjects[Pack]
    /\ NativeKind = NativeKinds[Pack]
    /\ coverage \in [ScopeKeys -> CoverageStates]
    /\ accountFilter \in AccountFilters
    /\ regionFilter \in RegionFilters
    /\ order \in Seq({"a-1", "a-2", "b-1", "b-2"})
    /\ 4 <= Len(order) /\ Len(order) <= 5
    /\ identityConsistent \in BOOLEAN
    /\ execution \in {"idle", "accepted", "rejected"}
    /\ results \in {<<>>, <<BuiltResults>>, <<ExpectedAll>>}
    /\ reordered \in BOOLEAN
    /\ repeated \in BOOLEAN
    /\ adverseSeen \in BOOLEAN
    /\ adverseRejectedSeen \in BOOLEAN
    /\ happySeen \in BOOLEAN
    /\ reorderResultSeen \in BOOLEAN
    /\ repeatResultSeen \in BOOLEAN
    /\ emptyScopeRejectedSeen \in BOOLEAN
    /\ recoverySeen \in BOOLEAN
    /\ identityConflictRejectedSeen \in BOOLEAN
    /\ identityRecoverySeen \in BOOLEAN
NoFalseAdmission == execution = "accepted" => Admitted
NoStaleSuccessOnRejection == execution = "rejected" => results = <<>>
ExactPublishedResults == execution = "accepted" => results = <<BuiltResults>>
FullFixtureRowsExact == execution = "accepted" /\ accountFilter = "all" /\ regionFilter = "all"
    => results = <<ExpectedAll>>
NoCrossAccountRows == execution = "accepted" =>
    \A row \in ProjectedRows : row.account \in {key[1] : key \in SelectedScopes}
        /\ row.region \in {key[2] : key \in SelectedScopes} /\ row.kind = NativeKind
NoDuplicateIdentityAggregates == execution = "accepted" =>
    Cardinality(UniqueIdentities) = Cardinality(ProjectedRows)
        /\ (repeated /\ accountFilter = "all" /\ regionFilter = "all"
            => Cardinality(EligibleInputIndices) = Cardinality(ProjectedRows) + 1
                /\ results = <<ExpectedAll>>)
EmptyScopeCannotReportZero == SelectedScopes = {} => execution # "accepted"
ReorderAndRepeatAreResultStable == execution = "accepted" /\ (reordered \/ repeated)
    /\ accountFilter = "all" /\ regionFilter = "all" => results = <<ExpectedAll>>
ExpectedPackRegistration == [ordinal \in 1..5 |->
    [name |-> PackNames[Pack] \o "." \o QuestionSlugs[ordinal],
     id |-> Pack * 10 + QuestionOrdinals[ordinal]]]
ModelPackRegistrationIsConsistent == Subject = Subjects[Pack] /\ NativeKind = NativeKinds[Pack]
    /\ PackRegistration = ExpectedPackRegistration
    /\ PackQuestionIds = <<Pack * 10 + 1, Pack * 10 + 2, Pack * 10 + 3, Pack * 10 + 4, Pack * 10 + 5>>
    /\ Cardinality(PackQuestionNames) = 5
AllScenariosReached == happySeen /\ adverseRejectedSeen /\ reorderResultSeen /\ repeatResultSeen
    /\ emptyScopeRejectedSeen /\ recoverySeen /\ identityConflictRejectedSeen
    /\ identityRecoverySeen
NotReachedAllScenarios == ~AllScenariosReached
NotReachedEmptyScopeRejection == ~emptyScopeRejectedSeen

\* AILIB11 (buckets) acceptance witnesses: success, adverse scope removal, boundary.
ReachedBucketHappy == happySeen /\ results = <<ExpectedAll>>
    /\ accountFilter = "all" /\ regionFilter = "all"
ReachedBucketAdverse == adverseRejectedSeen /\ results = <<>> /\ execution = "rejected"
ReachedBucketBoundary == reorderResultSeen /\ repeatResultSeen /\ results = <<ExpectedAll>>
    /\ accountFilter = "all" /\ regionFilter = "all"
NotReachedBucketHappy == ~ReachedBucketHappy
NotReachedBucketAdverse == ~ReachedBucketAdverse
NotReachedBucketBoundary == ~ReachedBucketBoundary

====
