---- MODULE LogGroupsQueryPack ----
EXTENDS Naturals, FiniteSets, Sequences

VARIABLES coverage, inputOrder, reordered, repeated, execution, results,
    happySeen, adverseRejectedSeen, stableSeen
vars == <<coverage, inputOrder, reordered, repeated, execution, results,
    happySeen, adverseRejectedSeen, stableSeen>>
SeqToSet(seq) == {seq[i] : i \in 1..Len(seq)}
AccountA == "111111111111"
AccountB == "222222222222"
East == "us-east-1"
West == "us-west-2"
Subject == "log-groups"
NativeKind == "aws::logs::log_group"
CatalogKind == "AWS::Logs::LogGroup"
NativeNameField == "logGroupName"
NativeClassField == "logGroupClass"
NameFieldId == 40168
ClassFieldId == 40163
InputUnits == <<"account_id:utf8", "region:utf8", "kind:bound-text">>
ParameterTypes == <<"account_id:text", "region:text", "kind:text">>
PackName == "ailib16"
QuestionSlugs == <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
QuestionIds == <<161, 162, 163, 164, 165>>
Registration == [ordinal \in 1..5 |->
    [name |-> PackName \o "." \o QuestionSlugs[ordinal], id |-> QuestionIds[ordinal]]]
ExpectedRegistration == [ordinal \in 1..5 |->
    [name |-> "ailib16." \o QuestionSlugs[ordinal], id |-> 160 + ordinal]]
RegistrationIsExact == Subject = "log-groups" /\ NativeKind = "aws::logs::log_group"
    /\ CatalogKind = "AWS::Logs::LogGroup" /\ Registration = ExpectedRegistration
    /\ NativeNameField = "logGroupName" /\ NativeClassField = "logGroupClass"
    /\ NameFieldId = 40168 /\ ClassFieldId = 40163
    /\ ParameterTypes = <<"account_id:text", "region:text", "kind:text">>

ScopeA == <<AccountA, East, NativeKind>>
ScopeB == <<AccountB, West, NativeKind>>
ScopeKeys == {ScopeA, ScopeB}
CoverageStates == {"complete", "unknown"}
ResourceIds == {"lg-api", "lg-worker", "lg-audit", "lg-metrics", "lg-unknown-class"}
ResourceById == [id \in ResourceIds |->
    CASE id = "lg-api" -> [account |-> AccountA, region |-> East, kind |-> CatalogKind,
                             resource_id |-> id, state |-> "STANDARD", state_observed |-> TRUE,
                             details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "lg-worker" -> [account |-> AccountA, region |-> East, kind |-> CatalogKind,
                                resource_id |-> id, state |-> "INFREQUENT_ACCESS", state_observed |-> TRUE,
                                details_complete |-> FALSE, missing_reason |-> "truncated"]
      [] id = "lg-audit" -> [account |-> AccountB, region |-> West, kind |-> CatalogKind,
                               resource_id |-> id, state |-> "DELIVERY", state_observed |-> TRUE,
                               details_complete |-> FALSE, missing_reason |-> "decode_failed"]
      [] id = "lg-metrics" -> [account |-> AccountB, region |-> West, kind |-> CatalogKind,
                                 resource_id |-> id, state |-> "STANDARD", state_observed |-> TRUE,
                                 details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "lg-unknown-class" -> [account |-> AccountB, region |-> West, kind |-> CatalogKind,
                                      resource_id |-> id, state |-> "null", state_observed |-> FALSE,
                                      details_complete |-> FALSE, missing_reason |-> "not_captured"]]
FixtureOrder == <<"lg-api", "lg-worker", "lg-audit", "lg-metrics", "lg-unknown-class">>
StorageClasses == {"STANDARD", "INFREQUENT_ACCESS", "DELIVERY"}
ScopeOf(resource) == <<resource.account, resource.region, NativeKind>>
InputRows(order) == [i \in 1..Len(order) |-> ResourceById[order[i]]]
EligibleIndices(order, cov) == {i \in 1..Len(order) : ScopeOf(InputRows(order)[i]) \in ScopeKeys
    /\ cov[ScopeOf(InputRows(order)[i])] = "complete" /\ InputRows(order)[i].kind = CatalogKind}
CanonicalIndices(order, cov) == {i \in EligibleIndices(order, cov) :
    \A earlier \in 1..(i - 1) : earlier \notin EligibleIndices(order, cov)
      \/ <<InputRows(order)[earlier].account, InputRows(order)[earlier].region,
            InputRows(order)[earlier].kind, InputRows(order)[earlier].resource_id>>
        # <<InputRows(order)[i].account, InputRows(order)[i].region,
            InputRows(order)[i].kind, InputRows(order)[i].resource_id>>}
UniqueRows(order, cov) == {InputRows(order)[i] : i \in CanonicalIndices(order, cov)}
Identifiers(order, cov) == {<<resource.account, resource.region, resource.resource_id>> : resource \in UniqueRows(order, cov)}
AccountsInResult(order, cov) == {resource.account : resource \in UniqueRows(order, cov)}
RegionsInResult(order, cov) == {resource.region : resource \in UniqueRows(order, cov)}
AccountCounts(order, cov) == [account \in AccountsInResult(order, cov) |->
    Cardinality({resource \in UniqueRows(order, cov) : resource.account = account})]
RegionCounts(order, cov) == [region \in RegionsInResult(order, cov) |->
    Cardinality({resource \in UniqueRows(order, cov) : resource.region = region})]
StateKeys(order, cov) == {<<resource.account, resource.region, resource.state>> :
    resource \in {row \in UniqueRows(order, cov) : row.state_observed}}
StateCounts(order, cov) == {[account_id |-> key[1], region |-> key[2], state |-> key[3],
                  resource_count |-> Cardinality({resource \in UniqueRows(order, cov) : resource.state_observed
                      /\ <<resource.account, resource.region, resource.state>> = key})] : key \in StateKeys(order, cov)}
MissingDetails(order, cov) == {<<resource.account, resource.region, resource.resource_id, resource.missing_reason>> :
    resource \in {row \in UniqueRows(order, cov) : ~row.details_complete}}
BuiltResults(order, cov) == [identifiers |-> Identifiers(order, cov), count_by_account |-> AccountCounts(order, cov),
    count_by_region |-> RegionCounts(order, cov), by_state |-> StateCounts(order, cov), missing_details |-> MissingDetails(order, cov)]
ExpectedResults == [identifiers |-> {
        <<AccountA, East, "lg-api">>, <<AccountA, East, "lg-worker">>,
        <<AccountB, West, "lg-audit">>, <<AccountB, West, "lg-metrics">>,
        <<AccountB, West, "lg-unknown-class">>},
    count_by_account |-> [account \in {AccountA, AccountB} |-> IF account = AccountA THEN 2 ELSE 3],
    count_by_region |-> [region \in {East, West} |-> IF region = East THEN 2 ELSE 3],
    by_state |-> {[account_id |-> AccountA, region |-> East, state |-> "STANDARD", resource_count |-> 1],
        [account_id |-> AccountA, region |-> East, state |-> "INFREQUENT_ACCESS", resource_count |-> 1],
        [account_id |-> AccountB, region |-> West, state |-> "DELIVERY", resource_count |-> 1],
        [account_id |-> AccountB, region |-> West, state |-> "STANDARD", resource_count |-> 1]},
    missing_details |-> {<<AccountA, East, "lg-worker", "truncated">>,
        <<AccountB, West, "lg-audit", "decode_failed">>,
        <<AccountB, West, "lg-unknown-class", "not_captured">> }]
EmptyResults == [identifiers |-> {}, count_by_account |-> {}, count_by_region |-> {},
    by_state |-> {}, missing_details |-> {}]
CoverageComplete(cov) == \A scope \in ScopeKeys : cov[scope] = "complete"
Admitted == RegistrationIsExact /\ CoverageComplete(coverage)

Init == /\ coverage = [scope \in ScopeKeys |-> "complete"]
    /\ inputOrder = FixtureOrder /\ reordered = FALSE /\ repeated = FALSE
    /\ execution = "idle" /\ results = EmptyResults
    /\ happySeen = FALSE /\ adverseRejectedSeen = FALSE /\ stableSeen = FALSE
Run == /\ execution' = (IF Admitted THEN "accepted" ELSE "rejected")
    /\ results' = (IF Admitted THEN BuiltResults(inputOrder, coverage) ELSE EmptyResults)
    /\ happySeen' = (IF (Admitted /\ ~reordered /\ ~repeated
        /\ BuiltResults(inputOrder, coverage) = ExpectedResults) THEN TRUE ELSE happySeen)
    /\ adverseRejectedSeen' = (IF (~Admitted /\ coverage[ScopeA] = "unknown")
        THEN TRUE ELSE adverseRejectedSeen)
    /\ stableSeen' = (IF (Admitted /\ reordered /\ repeated
        /\ BuiltResults(inputOrder, coverage) = ExpectedResults) THEN TRUE ELSE stableSeen)
    /\ coverage' = coverage /\ inputOrder' = inputOrder
    /\ reordered' = reordered /\ repeated' = repeated
RemoveAccountAScope == /\ coverage[ScopeA] = "complete"
    /\ coverage' = [coverage EXCEPT ![ScopeA] = "unknown"]
    /\ execution' = "idle" /\ results' = EmptyResults
    /\ inputOrder' = inputOrder /\ reordered' = reordered /\ repeated' = repeated
    /\ happySeen' = happySeen /\ adverseRejectedSeen' = adverseRejectedSeen
    /\ stableSeen' = stableSeen
RestoreCoverage == /\ adverseRejectedSeen
    /\ coverage' = [scope \in ScopeKeys |-> "complete"]
    /\ execution' = "idle" /\ results' = EmptyResults
    /\ inputOrder' = inputOrder /\ reordered' = reordered /\ repeated' = repeated
    /\ happySeen' = happySeen /\ adverseRejectedSeen' = adverseRejectedSeen
    /\ stableSeen' = stableSeen
ReorderInput == /\ ~reordered
    /\ inputOrder' = [i \in 1..Len(inputOrder) |-> inputOrder[Len(inputOrder) + 1 - i]]
    /\ reordered' = TRUE /\ execution' = "idle" /\ results' = EmptyResults
    /\ coverage' = coverage /\ repeated' = repeated /\ happySeen' = happySeen
    /\ adverseRejectedSeen' = adverseRejectedSeen /\ stableSeen' = stableSeen
RepeatIdentity == /\ ~repeated /\ Len(inputOrder) < 6
    /\ inputOrder' = Append(inputOrder, "lg-api") /\ repeated' = TRUE
    /\ execution' = "idle" /\ results' = EmptyResults
    /\ coverage' = coverage /\ reordered' = reordered /\ happySeen' = happySeen
    /\ adverseRejectedSeen' = adverseRejectedSeen /\ stableSeen' = stableSeen
TerminalStutter == UNCHANGED vars
Next == Run \/ RemoveAccountAScope \/ RestoreCoverage \/ ReorderInput \/ RepeatIdentity \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK == /\ coverage \in [ScopeKeys -> CoverageStates]
    /\ inputOrder \in Seq(ResourceIds) /\ Len(inputOrder) \in {5, 6}
    /\ SeqToSet(inputOrder) = ResourceIds
    /\ (Len(inputOrder) = 6 => repeated)
    /\ (repeated => Cardinality(SeqToSet(inputOrder)) = 5)
    /\ reordered \in BOOLEAN /\ repeated \in BOOLEAN
    /\ execution \in {"idle", "accepted", "rejected"}
    /\ results \in {EmptyResults, BuiltResults(inputOrder, coverage), ExpectedResults}
    /\ happySeen \in BOOLEAN /\ adverseRejectedSeen \in BOOLEAN /\ stableSeen \in BOOLEAN
    /\ RegistrationIsExact
NoFalseAdmission == execution = "accepted" => Admitted
NoStaleSuccessOnRejection == execution = "rejected" => results = EmptyResults
ExactPublishedResults == execution = "accepted" => results = BuiltResults(inputOrder, coverage)
FullTwoAccountFixtureExact == execution = "accepted" /\ coverage = [scope \in ScopeKeys |-> "complete"]
    => results = ExpectedResults
NoCrossAccountOrUnknownScopeRows == execution = "accepted" =>
    \A resource \in UniqueRows(inputOrder, coverage) : ScopeOf(resource) \in ScopeKeys
        /\ coverage[ScopeOf(resource)] = "complete" /\ resource.kind = CatalogKind
NoDuplicateIdentityAggregates == execution = "accepted" =>
    Cardinality(UniqueRows(inputOrder, coverage)) = Cardinality({<<row.account, row.region, row.kind, row.resource_id>>
        : row \in UniqueRows(inputOrder, coverage)})
        /\ (repeated => Cardinality(EligibleIndices(inputOrder, coverage)) = Cardinality(CanonicalIndices(inputOrder, coverage)) + 1)
ClassEvidenceIsKindSpecific == \A row \in UniqueRows(inputOrder, coverage) : row.state_observed => row.state \in StorageClasses
ReorderAndRepeatAreExact == execution = "accepted" /\ reordered /\ repeated
    => results = ExpectedResults
MissingScopeIsNotZero == coverage[ScopeA] = "unknown" => execution # "accepted"
PackQuestionRegistrationIsExact == RegistrationIsExact
NotReachedHappy == ~happySeen
NotReachedAdverse == ~adverseRejectedSeen
NotReachedStable == ~stableSeen
====
