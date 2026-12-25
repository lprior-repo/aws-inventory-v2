---- MODULE EndpointsQueryPack ----
EXTENDS Naturals, FiniteSets, Sequences

Accounts == {"111111111111", "222222222222"}
Regions == {"us-east-1", "us-west-2"}
AccountA == "111111111111"
AccountB == "222222222222"
East == "us-east-1"
West == "us-west-2"
Subject == "endpoints"
NativeKind == "aws::ec2::vpc_endpoint"
CatalogKind == "AWS::EC2::VPCEndpoint"
PackNumber == 19
PackName == "ailib19"
QuestionSlugs == <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
QuestionOrdinals == <<1, 2, 3, 4, 5>>
ExpectedQuestionNames == <<"ailib19.identifiers", "ailib19.count_by_account",
                           "ailib19.count_by_region", "ailib19.by_state",
                           "ailib19.missing_details">>
ExpectedQuestionIds == <<191, 192, 193, 194, 195>>
QuestionId == [ordinal \in 1..5 |-> PackNumber * 10 + QuestionOrdinals[ordinal]]
Registration == [ordinal \in 1..5 |->
    [name |-> PackName \o "." \o QuestionSlugs[ordinal],
     id |-> QuestionId[ordinal]]]
ExpectedRegistration == [ordinal \in 1..5 |->
    [name |-> ExpectedQuestionNames[ordinal], id |-> ExpectedQuestionIds[ordinal]]]
RegistrationIsExact ==
    /\ Subject = "endpoints"
    /\ NativeKind = "aws::ec2::vpc_endpoint"
    /\ CatalogKind = "AWS::EC2::VPCEndpoint"
    /\ PackNumber = 19
    /\ QuestionSlugs = <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
    /\ QuestionOrdinals = <<1, 2, 3, 4, 5>>
    /\ ExpectedQuestionNames = <<"ailib19.identifiers", "ailib19.count_by_account",
                                 "ailib19.count_by_region", "ailib19.by_state",
                                 "ailib19.missing_details">>
    /\ QuestionId = ExpectedQuestionIds
    /\ Registration = ExpectedRegistration

RegistrationMatchesDefinitions == Registration = ExpectedRegistration

ResourceIds == {"ep-a1", "ep-a2", "ep-a3", "ep-b1", "ep-b2", "subnet-a1"}
ScopeA == <<AccountA, East, CatalogKind>>
ScopeB == <<AccountB, East, CatalogKind>>
ScopeC == <<AccountB, West, CatalogKind>>
SubnetScope == <<AccountA, East, "AWS::EC2::Subnet">>
ScopeKeys == {ScopeA, ScopeB, ScopeC, SubnetScope}
AllScopes == ScopeKeys
ResourceById == [id \in ResourceIds |->
    CASE id = "ep-a1" -> [account |-> AccountA, region |-> East,
                           kind |-> CatalogKind, resource_id |-> "vpce-0123456789abcdef0",
                           state |-> "available", state_observed |-> TRUE,
                           details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "ep-a2" -> [account |-> AccountA, region |-> East,
                          kind |-> CatalogKind, resource_id |-> "vpce-0123456789abcdef1",
                          state |-> "pending", state_observed |-> TRUE,
                          details_complete |-> FALSE, missing_reason |-> "truncated"]
      [] id = "ep-a3" -> [account |-> AccountA, region |-> East,
                           kind |-> CatalogKind, resource_id |-> "vpce-0123456789abcdef2",
                           state |-> "", state_observed |-> FALSE,
                           details_complete |-> FALSE, missing_reason |-> "not_captured"]
      [] id = "ep-b1" -> [account |-> AccountB, region |-> East,
                           kind |-> CatalogKind, resource_id |-> "vpce-0fedcba9876543210",
                           state |-> "available", state_observed |-> TRUE,
                           details_complete |-> FALSE, missing_reason |-> "decode_failed"]
      [] id = "ep-b2" -> [account |-> AccountB, region |-> West,
                           kind |-> CatalogKind, resource_id |-> "vpce-0fedcba9876543211",
                           state |-> "rejected", state_observed |-> TRUE,
                           details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "subnet-a1" -> [account |-> AccountA, region |-> East,
                              kind |-> "AWS::EC2::Subnet", resource_id |-> "subnet-001",
                              state |-> "available", state_observed |-> TRUE,
                              details_complete |-> TRUE, missing_reason |-> ""]]
FixtureOrder == <<"ep-a1", "ep-a2", "ep-a3", "ep-b1", "ep-b2", "subnet-a1">>
FixtureSize == Len(FixtureOrder)
EmptyResults == [identifiers |-> {}, count_by_account |-> {}, count_by_region |-> {},
                 by_state |-> {}, missing_details |-> {}]
ExpectedResults == [identifiers |-> {
                        <<AccountA, East, ResourceById["ep-a1"].resource_id>>,
                        <<AccountA, East, ResourceById["ep-a2"].resource_id>>,
                        <<AccountA, East, ResourceById["ep-a3"].resource_id>>,
                        <<AccountB, East, ResourceById["ep-b1"].resource_id>>,
                        <<AccountB, West, ResourceById["ep-b2"].resource_id>>},
                    count_by_account |-> [account \in Accounts |-> IF account = AccountA THEN 3 ELSE 2],
                    count_by_region |-> [region \in Regions |-> IF region = East THEN 4 ELSE 1],
                    by_state |-> {
                        [account_id |-> AccountA, region |-> East, state |-> "available", resource_count |-> 1],
                        [account_id |-> AccountA, region |-> East, state |-> "pending", resource_count |-> 1],
                        [account_id |-> AccountB, region |-> East, state |-> "available", resource_count |-> 1],
                        [account_id |-> AccountB, region |-> West, state |-> "rejected", resource_count |-> 1]},
                    missing_details |-> {
                        <<AccountA, East, ResourceById["ep-a2"].resource_id, "truncated">>,
                        <<AccountA, East, ResourceById["ep-a3"].resource_id, "not_captured">>,
                        <<AccountB, East, ResourceById["ep-b1"].resource_id, "decode_failed">>}]

VARIABLES completeScopes, accountFilter, regionFilter, inputOrder, execution,
          results, reordered, repeated, adverseSeen, happySeen,
          adverseRejectedSeen, stableInputsSeen, mixedKindIsExcluded, nonEndpointScopeUnknown
vars == <<completeScopes, accountFilter, regionFilter, inputOrder, execution,
          results, reordered, repeated, adverseSeen, happySeen,
          adverseRejectedSeen, stableInputsSeen, mixedKindIsExcluded, nonEndpointScopeUnknown>>

Init ==
    /\ completeScopes = AllScopes
    /\ accountFilter = "all"
    /\ regionFilter = "all"
    /\ inputOrder = FixtureOrder
    /\ execution = "idle"
    /\ results = EmptyResults
    /\ reordered = FALSE
    /\ repeated = FALSE
    /\ adverseSeen = FALSE
    /\ happySeen = FALSE
    /\ adverseRejectedSeen = FALSE
    /\ stableInputsSeen = FALSE
    /\ mixedKindIsExcluded = FALSE
    /\ nonEndpointScopeUnknown = FALSE

SelectedScopes == {scope \in ScopeKeys : scope[3] = CatalogKind
    /\ (accountFilter = "all" \/ accountFilter = scope[1])
    /\ (regionFilter = "all" \/ regionFilter = scope[2])}
SelectedScopePairs == {<<scope[1], scope[2]>> : scope \in SelectedScopes}
CoverageComplete == SelectedScopes # {} /\ SelectedScopes \subseteq completeScopes
InputRows == [index \in 1..Len(inputOrder) |-> ResourceById[inputOrder[index]]]
EligibleInputIndices == {index \in 1..Len(inputOrder) :
    InputRows[index].kind = CatalogKind
        /\ <<InputRows[index].account, InputRows[index].region>> \in SelectedScopePairs
        /\ <<InputRows[index].account, InputRows[index].region,
             InputRows[index].kind>> \in SelectedScopes
        /\ <<InputRows[index].account, InputRows[index].region,
             InputRows[index].kind>> \in completeScopes}
CanonicalInputIndices == SelectSeq(
    [index \in 1..Len(inputOrder) |-> index],
    LAMBDA index: index \in EligibleInputIndices
        /\ \A earlier \in 1..(index - 1) :
            earlier \notin EligibleInputIndices
                \/ <<InputRows[earlier].account, InputRows[earlier].region,
                      InputRows[earlier].kind, InputRows[earlier].resource_id>>
                    # <<InputRows[index].account, InputRows[index].region,
                         InputRows[index].kind, InputRows[index].resource_id>>)
CanonicalInputIds == {inputOrder[CanonicalInputIndices[index]]
    : index \in 1..Len(CanonicalInputIndices)}
ProjectedRows == [index \in 1..Len(CanonicalInputIndices) |->
    InputRows[CanonicalInputIndices[index]]]
ProjectedRowIndices == 1..Len(ProjectedRows)
Identifiers == {<<ProjectedRows[index].account, ProjectedRows[index].region,
                   ProjectedRows[index].resource_id>>
                : index \in ProjectedRowIndices}
AccountsInResult == {ProjectedRows[index].account : index \in ProjectedRowIndices}
RegionsInResult == {ProjectedRows[index].region : index \in ProjectedRowIndices}
AccountCounts == [account \in AccountsInResult |->
    Cardinality({index \in ProjectedRowIndices : ProjectedRows[index].account = account})]
RegionCounts == [region \in RegionsInResult |->
    Cardinality({index \in ProjectedRowIndices : ProjectedRows[index].region = region})]
ObservedStateIndices == {index \in ProjectedRowIndices : ProjectedRows[index].state_observed}
ObservedStateKeys == {<<ProjectedRows[index].account, ProjectedRows[index].region,
                       ProjectedRows[index].state>> : index \in ObservedStateIndices}
StateCounts == {[account_id |-> key[1], region |-> key[2], state |-> key[3],
                  resource_count |-> Cardinality({index \in ObservedStateIndices :
                      <<ProjectedRows[index].account, ProjectedRows[index].region,
                        ProjectedRows[index].state>> = key})]
                 : key \in ObservedStateKeys}
MissingDetailIndices == {index \in ProjectedRowIndices :
    ~ProjectedRows[index].details_complete}
MissingDetails == {<<ProjectedRows[index].account, ProjectedRows[index].region,
                     ProjectedRows[index].resource_id,
                     ProjectedRows[index].missing_reason>>
                   : index \in MissingDetailIndices}
BuiltResults == [identifiers |-> Identifiers,
                 count_by_account |-> AccountCounts,
                 count_by_region |-> RegionCounts,
                 by_state |-> StateCounts,
                 missing_details |-> MissingDetails]
Admitted == Subject = "endpoints" /\ NativeKind = "aws::ec2::vpc_endpoint"
    /\ CatalogKind = "AWS::EC2::VPCEndpoint" /\ CoverageComplete

Run ==
    /\ execution' = IF Admitted THEN "accepted" ELSE "rejected"
    /\ results' = IF Admitted THEN BuiltResults ELSE EmptyResults
    /\ happySeen' = (happySeen \/ (Admitted /\ accountFilter = "all"
            /\ regionFilter = "all" /\ ~reordered /\ ~repeated
            /\ BuiltResults = ExpectedResults))
    /\ adverseRejectedSeen' = (adverseRejectedSeen \/ (adverseSeen
        /\ accountFilter = "all" /\ regionFilter = "all" /\ ~Admitted))
    /\ stableInputsSeen' = (Admitted /\ reordered /\ repeated
        /\ accountFilter = "all" /\ regionFilter = "all"
            /\ BuiltResults = ExpectedResults)
    /\ nonEndpointScopeUnknown' = (nonEndpointScopeUnknown \/ (
        Admitted /\ BuiltResults = ExpectedResults
        /\ completeScopes = {ScopeA, ScopeB, ScopeC}
        /\ accountFilter = "all" /\ regionFilter = "all"))
    /\ mixedKindIsExcluded' = (mixedKindIsExcluded \/ (Admitted /\ accountFilter = "all"
            /\ regionFilter = "all" /\ "subnet-a1" \in {inputOrder[index] : index \in 1..Len(inputOrder)}
            /\ <<ResourceById["subnet-a1"].account, ResourceById["subnet-a1"].region,
                 ResourceById["subnet-a1"].kind>> \notin SelectedScopes
            /\ "subnet-a1" \notin CanonicalInputIds
            /\ BuiltResults = ExpectedResults))
    /\ UNCHANGED <<completeScopes, accountFilter, regionFilter, inputOrder,
                    reordered, repeated, adverseSeen>>

RemoveNonEndpointScope ==
    /\ completeScopes = AllScopes
    /\ completeScopes' = {ScopeA, ScopeB, ScopeC}
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<accountFilter, regionFilter, inputOrder, reordered, repeated,
                    adverseSeen, happySeen, adverseRejectedSeen, stableInputsSeen,
                    mixedKindIsExcluded, nonEndpointScopeUnknown>>


RemoveOneScope ==
    /\ completeScopes = AllScopes
    /\ completeScopes' = {ScopeB, ScopeC, SubnetScope}
    /\ adverseSeen' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<accountFilter, regionFilter, inputOrder, reordered, repeated,
                    happySeen, adverseRejectedSeen, stableInputsSeen,
                    mixedKindIsExcluded, nonEndpointScopeUnknown>>

RestoreCoverage ==
    /\ adverseRejectedSeen
        /\ completeScopes' = AllScopes
        /\ adverseSeen' = FALSE
        /\ execution' = "idle"
        /\ results' = EmptyResults
        /\ UNCHANGED <<accountFilter, regionFilter, inputOrder, reordered, repeated,
                    happySeen, adverseRejectedSeen, stableInputsSeen,
                    mixedKindIsExcluded, nonEndpointScopeUnknown>>

SelectAccountA ==
    /\ accountFilter' = AccountA
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen,
                    mixedKindIsExcluded, nonEndpointScopeUnknown>>

SelectAccountB ==
    /\ accountFilter' = AccountB
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen,
                    mixedKindIsExcluded, nonEndpointScopeUnknown>>

SelectMismatchedRegion ==
    /\ accountFilter' = AccountA
    /\ regionFilter' = West
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen,
                    mixedKindIsExcluded, nonEndpointScopeUnknown>>

SelectNoAccount ==
    /\ accountFilter' = "000000000000"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen,
                    mixedKindIsExcluded, nonEndpointScopeUnknown>>

SelectAll ==
    /\ accountFilter' = "all"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen,
                    mixedKindIsExcluded, nonEndpointScopeUnknown>>

ReorderInput ==
    /\ ~reordered
    /\ Len(inputOrder) = FixtureSize
    /\ inputOrder' = [index \in 1..Len(inputOrder) |-> inputOrder[Len(inputOrder) + 1 - index]]
    /\ reordered' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, accountFilter, regionFilter, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen,
                    mixedKindIsExcluded, nonEndpointScopeUnknown>>

RepeatIdentity ==
    /\ ~repeated
    /\ Len(inputOrder) = FixtureSize
    /\ inputOrder' = Append(inputOrder, "ep-a1")
    /\ repeated' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, accountFilter, regionFilter, reordered, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen,
                    mixedKindIsExcluded, nonEndpointScopeUnknown>>

TerminalStutter == UNCHANGED vars
Next == Run \/ RemoveOneScope \/ RestoreCoverage \/ SelectAccountA \/ SelectAccountB
    \/ SelectMismatchedRegion \/ SelectNoAccount \/ SelectAll \/ ReorderInput
    \/ RepeatIdentity \/ RemoveNonEndpointScope \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ completeScopes \subseteq ScopeKeys
    /\ accountFilter \in Accounts \cup {"all", "000000000000"}
    /\ regionFilter \in Regions \cup {"all"}
    /\ inputOrder \in Seq(ResourceIds)
    /\ FixtureSize <= Len(inputOrder) /\ Len(inputOrder) <= FixtureSize + 1
    /\ ProjectedRows \in Seq({ResourceById[id] : id \in ResourceIds})
    /\ Len(ProjectedRows) <= Len(inputOrder)
    /\ execution \in {"idle", "accepted", "rejected"}
    /\ results \in {EmptyResults, BuiltResults, ExpectedResults}
    /\ reordered \in BOOLEAN
    /\ repeated \in BOOLEAN
    /\ adverseSeen \in BOOLEAN
    /\ happySeen \in BOOLEAN
    /\ adverseRejectedSeen \in BOOLEAN
    /\ stableInputsSeen \in BOOLEAN
    /\ mixedKindIsExcluded \in BOOLEAN
    /\ nonEndpointScopeUnknown \in BOOLEAN
    /\ RegistrationIsExact
    /\ RegistrationMatchesDefinitions

NoFalseAdmission == execution = "accepted" => Admitted
NoStaleSuccessOnRejection == execution = "rejected" => results = EmptyResults
ExactPublishedResults == execution = "accepted" => results = BuiltResults
FullFixtureRowsExact == execution = "accepted" /\ accountFilter = "all"
    /\ regionFilter = "all" => results = ExpectedResults
NoCrossAccountRows == execution = "accepted" =>
    \A index \in ProjectedRowIndices :
        ProjectedRows[index].kind = CatalogKind
            /\ <<ProjectedRows[index].account, ProjectedRows[index].region,
                 ProjectedRows[index].kind>> \in SelectedScopes
            /\ <<ProjectedRows[index].account, ProjectedRows[index].region,
                 ProjectedRows[index].kind>> \in completeScopes
EndpointKindOnlyRows == execution = "accepted" =>
    \A index \in ProjectedRowIndices : ProjectedRows[index].kind = CatalogKind
NoDuplicateIdentityAggregates == execution = "accepted" =>
    Cardinality({<<ProjectedRows[index].account, ProjectedRows[index].region,
                  ProjectedRows[index].kind, ProjectedRows[index].resource_id>>
                 : index \in ProjectedRowIndices}) = Len(ProjectedRows)
        /\ (repeated /\ accountFilter = "all" /\ regionFilter = "all"
            => results = ExpectedResults)
MissingScopeCannotReportZero == SelectedScopes = {} => execution # "accepted"
RemovedEndpointScopeIsUnknown == adverseSeen /\ completeScopes # AllScopes
    /\ accountFilter = "all" /\ regionFilter = "all" => execution # "accepted"
ReorderAndRepeatAreStable == execution = "accepted" /\ reordered /\ repeated
    /\ accountFilter = "all" /\ regionFilter = "all" => results = ExpectedResults
RecoveryPublishesFreshResult == execution = "accepted" /\ adverseRejectedSeen
    /\ completeScopes = AllScopes /\ accountFilter = "all" /\ regionFilter = "all"
    => results = ExpectedResults
ModelWitnessHappy == happySeen
ModelWitnessAdverse == adverseRejectedSeen
ModelWitnessStableInputs == stableInputsSeen
NotReachedHappy == ~ModelWitnessHappy
NotReachedAdverse == ~ModelWitnessAdverse
NotReachedStableInputs == ~ModelWitnessStableInputs
ModelWitnessMixedKindIsExcluded == mixedKindIsExcluded
NotReachedMixedKindIsExcluded == ~ModelWitnessMixedKindIsExcluded
ModelWitnessNonEndpointScopeUnknown == nonEndpointScopeUnknown
NotReachedNonEndpointScopeUnknown == ~ModelWitnessNonEndpointScopeUnknown
NoMixedKindLeak == execution = "accepted" =>
    "subnet-a1" \notin CanonicalInputIds
NonEndpointScopeDoesNotBlockEndpoints ==
    nonEndpointScopeUnknown
        /\ completeScopes = {ScopeA, ScopeB, ScopeC}
        /\ accountFilter = "all" /\ regionFilter = "all"
        /\ execution = "accepted"
    => results = ExpectedResults
====
