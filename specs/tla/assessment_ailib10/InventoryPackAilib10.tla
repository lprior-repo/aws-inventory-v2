---- MODULE InventoryPackAilib10 ----
EXTENDS Naturals, FiniteSets, Sequences

\* ID-specific bounded model of the EKS cluster inventory question pack
\* (aws-inventory-v2-ailib10). Production sources:
\* crates/assessment/src/query/library/ailib10.rs — SUBJECT = Subject::Clusters,
\* STATE_FIELD_NAME = "Status", five questions with IDs 101..105 in ailib10::new;
\* crates/assessment/src/query/library.rs — InventoryLibrary::run admits SQL only
\* for complete captured scopes of the exact native kind, so removed or missing
\* coverage yields LibraryRunError::CoverageIncomplete and no rows.

Accounts == {"111111111111", "222222222222"}
Regions == {"us-east-1", "us-west-2"}
AccountA == "111111111111"
AccountB == "222222222222"
East == "us-east-1"
West == "us-west-2"
UnmatchedAccount == "000000000000"
Subject == "clusters"
NativeKind == "aws::eks::cluster"
CatalogKind == "AWS::EKS::Cluster"
PackNumber == 10
PackName == "ailib10"
QuestionSlugs == <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
QuestionOrdinals == <<1, 2, 3, 4, 5>>
ExpectedQuestionNames == <<"ailib10.identifiers", "ailib10.count_by_account",
                           "ailib10.count_by_region", "ailib10.by_state",
                           "ailib10.missing_details">>
ExpectedQuestionIds == <<101, 102, 103, 104, 105>>
QuestionId == [ordinal \in 1..5 |-> PackNumber * 10 + QuestionOrdinals[ordinal]]
Registration == [ordinal \in 1..5 |->
    [name |-> PackName \o "." \o QuestionSlugs[ordinal],
     id |-> QuestionId[ordinal]]]
ExpectedRegistration == [ordinal \in 1..5 |->
    [name |-> ExpectedQuestionNames[ordinal], id |-> ExpectedQuestionIds[ordinal]]]
RegistrationIsExact ==
    /\ Subject = "clusters"
    /\ NativeKind = "aws::eks::cluster"
    /\ CatalogKind = "AWS::EKS::Cluster"
    /\ PackNumber = 10
    /\ QuestionSlugs = <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
    /\ QuestionOrdinals = <<1, 2, 3, 4, 5>>
    /\ QuestionId = ExpectedQuestionIds
    /\ Registration = ExpectedRegistration
RegistrationMatchesDefinitions == Registration = ExpectedRegistration

ResourceIds == {"a-1", "a-2", "b-1", "b-2"}
ScopeA == <<AccountA, East>>
ScopeB == <<AccountB, West>>
ScopeKeys == {ScopeA, ScopeB}
AllScopes == ScopeKeys
ResourceById == [id \in ResourceIds |->
    CASE id = "a-1" -> [account |-> AccountA, region |-> East,
                         state |-> "ACTIVE", state_observed |-> TRUE,
                         details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "a-2" -> [account |-> AccountA, region |-> East,
                         state |-> "CREATING", state_observed |-> TRUE,
                         details_complete |-> FALSE, missing_reason |-> "truncated"]
      [] id = "b-1" -> [account |-> AccountB, region |-> West,
                         state |-> "ACTIVE", state_observed |-> TRUE,
                         details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "b-2" -> [account |-> AccountB, region |-> West,
                         state |-> "FAILED", state_observed |-> TRUE,
                         details_complete |-> FALSE, missing_reason |-> "decode_failed"]]
FixtureOrder == <<"a-1", "a-2", "b-1", "b-2">>
EmptyResults == [identifiers |-> {}, count_by_account |-> {}, count_by_region |-> {},
                 by_state |-> {}, missing_details |-> {}]
ExpectedResults == [identifiers |-> {
                        <<AccountA, East, "a-1">>,
                        <<AccountA, East, "a-2">>,
                        <<AccountB, West, "b-1">>,
                        <<AccountB, West, "b-2">>},
                    count_by_account |-> [account \in Accounts |-> 2],
                    count_by_region |-> [region \in Regions |-> 2],
                    by_state |-> {
                        [account_id |-> AccountA, region |-> East, state |-> "ACTIVE", resource_count |-> 1],
                        [account_id |-> AccountA, region |-> East, state |-> "CREATING", resource_count |-> 1],
                        [account_id |-> AccountB, region |-> West, state |-> "ACTIVE", resource_count |-> 1],
                        [account_id |-> AccountB, region |-> West, state |-> "FAILED", resource_count |-> 1]},
                    missing_details |-> {
                        <<AccountA, East, "a-2", "truncated">>,
                        <<AccountB, West, "b-2", "decode_failed">>}]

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
        /\ <<InputRows[index].account, InputRows[index].region>> \in completeScopes}
CanonicalInputIndices == SelectSeq(
    [index \in 1..Len(inputOrder) |-> index],
    LAMBDA index: index \in EligibleInputIndices
        /\ \A earlier \in 1..(index - 1) :
            earlier \notin EligibleInputIndices
                \/ InputRows[earlier] # InputRows[index])
ProjectedRows == [index \in 1..Len(CanonicalInputIndices) |->
    InputRows[CanonicalInputIndices[index]]]
ProjectedRowIndices == 1..Len(ProjectedRows)
Identifiers == {<<ProjectedRows[index].account, ProjectedRows[index].region,
                   inputOrder[CanonicalInputIndices[index]]>>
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
                     inputOrder[CanonicalInputIndices[index]],
                     ProjectedRows[index].missing_reason>>
                   : index \in MissingDetailIndices}
BuiltResults == [identifiers |-> Identifiers,
                 count_by_account |-> AccountCounts,
                 count_by_region |-> RegionCounts,
                 by_state |-> StateCounts,
                 missing_details |-> MissingDetails]
Admitted == Subject = "clusters" /\ NativeKind = "aws::eks::cluster" /\ CoverageComplete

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
    /\ completeScopes' = {ScopeA}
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

SelectAccountBWest ==
    /\ accountFilter' = AccountB
    /\ regionFilter' = West
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectNoAccount ==
    /\ accountFilter' = UnmatchedAccount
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
    /\ inputOrder' = Append(inputOrder, "a-1")
    /\ repeated' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, accountFilter, regionFilter, reordered, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

TerminalStutter == UNCHANGED vars
Next == Run \/ RemoveOneScope \/ RestoreCoverage \/ SelectAccountBWest
    \/ SelectNoAccount \/ SelectAll \/ ReorderInput \/ RepeatIdentity
    \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ completeScopes \subseteq ScopeKeys
    /\ accountFilter \in Accounts \cup {"all", UnmatchedAccount}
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
NoDuplicateIdentityAggregates == execution = "accepted" =>
    Cardinality(Identifiers) = Len(ProjectedRows)
        /\ (repeated /\ accountFilter = "all" /\ regionFilter = "all"
            => results = ExpectedResults)
MissingScopeCannotReportZero == SelectedScopes = {} => execution # "accepted"
RemovedClusterScopeIsUnknown == adverseSeen /\ completeScopes # AllScopes
    /\ accountFilter = "all" /\ regionFilter = "all" => execution # "accepted"
ReorderAndRepeatAreStable == execution = "accepted" /\ reordered /\ repeated
    /\ accountFilter = "all" /\ regionFilter = "all" => results = ExpectedResults
RecoveryPublishesFreshResult == execution = "accepted" /\ adverseRejectedSeen
    /\ completeScopes = AllScopes /\ accountFilter = "all" /\ regionFilter = "all"
    => results = ExpectedResults
FilteredScopeAdmitsOnlyItsRows == execution = "accepted"
    /\ accountFilter = AccountB /\ regionFilter = West =>
        (results.count_by_account = [key \in {AccountB} |-> 2]
            /\ results.count_by_region = [key \in {West} |-> 2]
            /\ \A stateRow \in results.by_state :
                stateRow.account_id = AccountB /\ stateRow.region = West
            /\ \A identifierRow \in results.identifiers :
                identifierRow[1] = AccountB /\ identifierRow[2] = West)
ModelWitnessHappy == happySeen
ModelWitnessAdverse == adverseRejectedSeen
ModelWitnessStableInputs == stableInputsSeen
NotReachedHappy == ~ModelWitnessHappy
NotReachedAdverse == ~ModelWitnessAdverse
NotReachedStableInputs == ~ModelWitnessStableInputs
====
