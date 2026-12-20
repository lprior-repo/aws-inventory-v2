---- MODULE NatGatewayQueryPack ----
EXTENDS Naturals, FiniteSets, Sequences

Accounts == {"111111111111", "222222222222"}
Regions == {"us-east-1", "us-west-2"}
AccountA == "111111111111"
AccountB == "222222222222"
East == "us-east-1"
West == "us-west-2"
Subject == "nat-gateways"
NativeKind == "aws::ec2::nat_gateway"
CatalogKind == "AWS::EC2::NatGateway"
PackNumber == 7
PackName == "ailib07"
QuestionSlugs == <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
QuestionOrdinals == <<1, 2, 3, 4, 5>>
ExpectedQuestionNames == <<"ailib07.identifiers", "ailib07.count_by_account",
                           "ailib07.count_by_region", "ailib07.by_state",
                           "ailib07.missing_details">>
ExpectedQuestionIds == <<71, 72, 73, 74, 75>>
QuestionId == [ordinal \in 1..5 |-> PackNumber * 10 + QuestionOrdinals[ordinal]]
Registration == [ordinal \in 1..5 |->
    [name |-> PackName \o "." \o QuestionSlugs[ordinal],
     id |-> QuestionId[ordinal]]]
ExpectedRegistration == [ordinal \in 1..5 |->
    [name |-> ExpectedQuestionNames[ordinal], id |-> ExpectedQuestionIds[ordinal]]]
RegistrationIsExact ==
    /\ Subject = "nat-gateways"
    /\ NativeKind = "aws::ec2::nat_gateway"
    /\ CatalogKind = "AWS::EC2::NatGateway"
    /\ PackNumber = 7
    /\ QuestionSlugs = <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
    /\ QuestionOrdinals = <<1, 2, 3, 4, 5>>
    /\ ExpectedQuestionNames = <<"ailib07.identifiers", "ailib07.count_by_account",
                                 "ailib07.count_by_region", "ailib07.by_state",
                                 "ailib07.missing_details">>
    /\ QuestionId = ExpectedQuestionIds
    /\ Registration = ExpectedRegistration

RegistrationMatchesDefinitions == Registration = ExpectedRegistration


ResourceIds == {"nat0", "nat1", "nat2", "nat3"}
ScopeA == <<AccountA, East>>
ScopeB == <<AccountB, West>>
ScopeC == <<AccountB, East>>
ScopeKeys == {ScopeA, ScopeB, ScopeC}
AllScopes == ScopeKeys
ResourceById == [id \in ResourceIds |->
    CASE id = "nat0" -> [account |-> AccountA, region |-> East,
                           kind |-> CatalogKind, resource_id |-> "nat-0123456789abcdef0",
                           state |-> "available", state_observed |-> TRUE,
                           details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "nat1" -> [account |-> AccountA, region |-> East,
                          kind |-> CatalogKind, resource_id |-> "nat-0123456789abcdef1",
                          state |-> "pending", state_observed |-> TRUE,
                          details_complete |-> FALSE, missing_reason |-> "truncated"]
      [] id = "nat2" -> [account |-> AccountB, region |-> East,
                          kind |-> CatalogKind, resource_id |-> "nat-0fedcba9876543210",
                          state |-> "available", state_observed |-> TRUE,
                          details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "nat3" -> [account |-> AccountB, region |-> West,
                          kind |-> CatalogKind, resource_id |-> "nat-0fedcba9876543211",
                          state |-> "", state_observed |-> FALSE,
                          details_complete |-> FALSE, missing_reason |-> "decode_failed"]]
FixtureOrder == <<"nat0", "nat1", "nat2", "nat3">>
EmptyResults == [identifiers |-> {}, count_by_account |-> {}, count_by_region |-> {},
                 by_state |-> {}, missing_details |-> {}]
ExpectedResults == [identifiers |-> {
                        <<AccountA, East, ResourceById["nat0"].resource_id>>,
                        <<AccountA, East, ResourceById["nat1"].resource_id>>,
                        <<AccountB, East, ResourceById["nat2"].resource_id>>,
                        <<AccountB, West, ResourceById["nat3"].resource_id>>},
                    count_by_account |-> [account \in Accounts |-> 2],
                    count_by_region |-> [region \in Regions |->
                        IF region = "us-east-1" THEN 3 ELSE 1],
                    by_state |-> {
                        [account_id |-> AccountA, region |-> East, state |-> "available", resource_count |-> 1],
                        [account_id |-> AccountA, region |-> East, state |-> "pending", resource_count |-> 1],
                        [account_id |-> AccountB, region |-> East, state |-> "available", resource_count |-> 1]},
                    missing_details |-> {
                        <<AccountA, East, ResourceById["nat1"].resource_id, "truncated">>,
                        <<AccountB, West, ResourceById["nat3"].resource_id, "decode_failed">>}]

VARIABLES completeScopes, accountFilter, regionFilter, inputOrder, execution,
          results, reordered, repeated, adverseSeen, happySeen,
          adverseRejectedSeen, stableInputsSeen
vars == <<completeScopes, accountFilter, regionFilter, inputOrder, execution,
          results, reordered, repeated, adverseSeen, happySeen,
          adverseRejectedSeen, stableInputsSeen>>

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

SelectedScopes == {scope \in ScopeKeys :
    (accountFilter = "all" \/ accountFilter = scope[1])
        /\ (regionFilter = "all" \/ regionFilter = scope[2])}
CoverageComplete == SelectedScopes # {} /\ SelectedScopes \subseteq completeScopes
InputRows == [index \in 1..Len(inputOrder) |-> ResourceById[inputOrder[index]]]
EligibleInputIndices == {index \in 1..Len(inputOrder) :
    <<InputRows[index].account, InputRows[index].region>> \in SelectedScopes
        /\ <<InputRows[index].account, InputRows[index].region>> \in completeScopes
        /\ InputRows[index].kind = CatalogKind}
CanonicalInputIndices == SelectSeq(
    [index \in 1..Len(inputOrder) |-> index],
    LAMBDA index: index \in EligibleInputIndices
        /\ \A earlier \in 1..(index - 1) :
            earlier \notin EligibleInputIndices
                \/ <<InputRows[earlier].account, InputRows[earlier].region,
                      InputRows[earlier].kind, InputRows[earlier].resource_id>>
                    # <<InputRows[index].account, InputRows[index].region,
                         InputRows[index].kind, InputRows[index].resource_id>>)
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
Admitted == Subject = "nat-gateways" /\ NativeKind = "aws::ec2::nat_gateway"
    /\ CatalogKind = "AWS::EC2::NatGateway" /\ CoverageComplete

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
    /\ UNCHANGED <<completeScopes, accountFilter, regionFilter, inputOrder,
                    reordered, repeated, adverseSeen>>

RemoveOneScope ==
    /\ completeScopes = AllScopes
    /\ completeScopes' = {ScopeA, ScopeC}
    /\ adverseSeen' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<accountFilter, regionFilter, inputOrder, reordered, repeated,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

RestoreCoverage ==
    /\ adverseRejectedSeen
    /\ completeScopes' = AllScopes
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<accountFilter, regionFilter, inputOrder, reordered, repeated,
                    adverseSeen, happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectAccountA ==
    /\ accountFilter' = AccountA
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectAccountB ==
    /\ accountFilter' = AccountB
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectMismatchedRegion ==
    /\ accountFilter' = AccountA
    /\ regionFilter' = West
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectNoAccount ==
    /\ accountFilter' = "000000000000"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectAll ==
    /\ accountFilter' = "all"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

ReorderInput ==
    /\ ~reordered
    /\ Len(inputOrder) = 4
    /\ inputOrder' = [index \in 1..Len(inputOrder) |-> inputOrder[Len(inputOrder) + 1 - index]]
    /\ reordered' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, accountFilter, regionFilter, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

RepeatIdentity ==
    /\ ~repeated
    /\ Len(inputOrder) = 4
    /\ inputOrder' = Append(inputOrder, "nat0")
    /\ repeated' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, accountFilter, regionFilter, reordered, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

TerminalStutter == UNCHANGED vars
Next == Run \/ RemoveOneScope \/ RestoreCoverage \/ SelectAccountA \/ SelectAccountB
    \/ SelectMismatchedRegion \/ SelectNoAccount \/ SelectAll \/ ReorderInput
    \/ RepeatIdentity \/ TerminalStutter
Spec == Init /\ [][Next]_vars


TypeOK ==
    /\ completeScopes \subseteq ScopeKeys
    /\ accountFilter \in Accounts \cup {"all", "000000000000"}
    /\ regionFilter \in Regions \cup {"all"}
    /\ inputOrder \in Seq(ResourceIds)
    /\ 4 <= Len(inputOrder) /\ Len(inputOrder) <= 5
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
    /\ RegistrationIsExact
    /\ RegistrationMatchesDefinitions



NoFalseAdmission == execution = "accepted" => Admitted
NoStaleSuccessOnRejection == execution = "rejected" => results = EmptyResults
ExactPublishedResults == execution = "accepted" => results = BuiltResults
FullFixtureRowsExact == execution = "accepted" /\ accountFilter = "all"
    /\ regionFilter = "all" => results = ExpectedResults
NoCrossAccountRows == execution = "accepted" =>
    \A index \in ProjectedRowIndices :
        <<ProjectedRows[index].account, ProjectedRows[index].region>> \in SelectedScopes
            /\ <<ProjectedRows[index].account, ProjectedRows[index].region>> \in completeScopes
            /\ ProjectedRows[index].kind = CatalogKind
NoDuplicateIdentityAggregates == execution = "accepted" =>
    Cardinality({<<ProjectedRows[index].account, ProjectedRows[index].region,
                  ProjectedRows[index].kind, ProjectedRows[index].resource_id>>
                 : index \in ProjectedRowIndices}) = Len(ProjectedRows)
        /\ (repeated /\ accountFilter = "all" /\ regionFilter = "all"
            => results = ExpectedResults)
MissingScopeCannotReportZero == SelectedScopes = {} => execution # "accepted"
RemovedNatGatewayScopeIsUnknown == adverseSeen /\ completeScopes # AllScopes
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
====