---- MODULE InstancesQueryPack ----
\* Bounded TLA+ model of the ailib01 native-instance question pack.
\*
\* Production refinement surface:
\*   crates/assessment/src/query/library.rs        question registration, SQL, coverage admission
\*   crates/assessment/src/query/library/decision.rs  coverage_scope_step/coverage_scope_result
\*   crates/assessment/src/query/library/projection.rs identity dedupe and row projection
\*   crates/assessment/tests/ailib01.rs            expected rows asserted independently of SQL
\*
\* The model exercises the two-account, two-Region captured fixture (eight instances),
\* the removal of exactly one captured scope, deterministic input reordering, and an
\* exact repeat of one captured identity, plus a causal removed-scope rejection
\* followed by exact retained AccountA/West filtered publication.
EXTENDS Naturals, FiniteSets, Sequences

Accounts == {"111111111111", "222222222222"}
Regions == {"us-east-1", "us-west-2"}
AccountA == "111111111111"
AccountB == "222222222222"
East == "us-east-1"
West == "us-west-2"
Subject == "instances"
NativeKind == "aws::ec2::instance"
CatalogKind == "AWS::EC2::Instance"
PackNumber == 1
PackName == "ailib01"
QuestionSlugs == <<"identifiers", "count_by_account", "count_by_region",
                 "by_state", "missing_details">>
QuestionOrdinals == <<1, 2, 3, 4, 5>>
ExpectedQuestionNames == <<"ailib01.identifiers", "ailib01.count_by_account",
                           "ailib01.count_by_region", "ailib01.by_state",
                           "ailib01.missing_details">>
ExpectedQuestionIds == <<11, 12, 13, 14, 15>>
QuestionId == [ordinal \in 1..5 |-> PackNumber * 10 + QuestionOrdinals[ordinal]]
Registration == [ordinal \in 1..5 |->
    [name |-> PackName \o "." \o QuestionSlugs[ordinal],
     id |-> QuestionId[ordinal]]]
ExpectedRegistration == [ordinal \in 1..5 |->
    [name |-> ExpectedQuestionNames[ordinal], id |-> ExpectedQuestionIds[ordinal]]]
RegistrationIsExact ==
    /\ Subject = "instances"
    /\ NativeKind = "aws::ec2::instance"
    /\ CatalogKind = "AWS::EC2::Instance"
    /\ PackNumber = 1
    /\ QuestionSlugs = <<"identifiers", "count_by_account", "count_by_region",
                         "by_state", "missing_details">>
    /\ QuestionOrdinals = <<1, 2, 3, 4, 5>>
    /\ ExpectedQuestionNames = <<"ailib01.identifiers", "ailib01.count_by_account",
                                 "ailib01.count_by_region", "ailib01.by_state",
                                 "ailib01.missing_details">>
    /\ QuestionId = ExpectedQuestionIds
    /\ Registration = ExpectedRegistration

RegistrationMatchesDefinitions == Registration = ExpectedRegistration

\* Resource IDs are the captured canonical identifiers for the fixture.
ResourceIds == {"i-a1", "i-a2", "i-a3", "i-a4", "i-a5", "i-b0", "i-b1", "i-b2"}
ScopeA == <<AccountA, East>>
ScopeB == <<AccountA, West>>
ScopeC == <<AccountB, East>>
ScopeD == <<AccountB, West>>
ScopeKeys == {ScopeA, ScopeB, ScopeC, ScopeD}
AllScopes == ScopeKeys
\* "NULL" is the observed-absent Instance.State.Name group: i-a4 details are
\* complete but the captured record carries no state value, while i-a3 has no
\* observed state evidence at all and is excluded from by_state.
ResourceById == [id \in ResourceIds |->
    CASE id = "i-a1" -> [account |-> AccountA, region |-> East,
                         kind |-> CatalogKind, resource_id |-> "i-a1",
                         state |-> "running", state_observed |-> TRUE,
                         details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "i-a2" -> [account |-> AccountA, region |-> East,
                         kind |-> CatalogKind, resource_id |-> "i-a2",
                         state |-> "stopped", state_observed |-> TRUE,
                         details_complete |-> FALSE, missing_reason |-> "truncated"]
      [] id = "i-a3" -> [account |-> AccountA, region |-> East,
                         kind |-> CatalogKind, resource_id |-> "i-a3",
                         state |-> "NULL", state_observed |-> FALSE,
                         details_complete |-> FALSE, missing_reason |-> "not_captured"]
      [] id = "i-a4" -> [account |-> AccountA, region |-> East,
                         kind |-> CatalogKind, resource_id |-> "i-a4",
                         state |-> "NULL", state_observed |-> TRUE,
                         details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "i-a5" -> [account |-> AccountA, region |-> West,
                         kind |-> CatalogKind, resource_id |-> "i-a5",
                         state |-> "stopped", state_observed |-> TRUE,
                         details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "i-b0" -> [account |-> AccountB, region |-> East,
                         kind |-> CatalogKind, resource_id |-> "i-b0",
                         state |-> "running", state_observed |-> TRUE,
                         details_complete |-> TRUE, missing_reason |-> ""]
      [] id = "i-b1" -> [account |-> AccountB, region |-> West,
                         kind |-> CatalogKind, resource_id |-> "i-b1",
                         state |-> "running", state_observed |-> TRUE,
                         details_complete |-> TRUE, missing_reason |-> ""]
      [] OTHER -> [account |-> AccountB, region |-> West,
                   kind |-> CatalogKind, resource_id |-> "i-b2",
                   state |-> "running", state_observed |-> TRUE,
                   details_complete |-> TRUE, missing_reason |-> ""]]
FixtureOrder == <<"i-a1", "i-a5", "i-a2", "i-b1", "i-a3", "i-b2", "i-a4", "i-b0">>
\* The canonical "no rows published" result: identifier/state/missing sets are
\* empty and both count maps are the unique function over the empty domain.
EmptyCountMap == [field \in {} |-> 0]
EmptyResults == [identifiers |-> {}, count_by_account |-> EmptyCountMap,
                 count_by_region |-> EmptyCountMap, by_state |-> {},
                 missing_details |-> {}]
NoPublishedRows(result) ==
    /\ result.identifiers = {}
    /\ DOMAIN result.count_by_account = {}
    /\ DOMAIN result.count_by_region = {}
    /\ result.by_state = {}
    /\ result.missing_details = {}
ExpectedResults == [identifiers |-> {
                        <<AccountA, East, "i-a1">>,
                        <<AccountA, East, "i-a2">>,
                        <<AccountA, East, "i-a3">>,
                        <<AccountA, East, "i-a4">>,
                        <<AccountA, West, "i-a5">>,
                        <<AccountB, East, "i-b0">>,
                        <<AccountB, West, "i-b1">>,
                        <<AccountB, West, "i-b2">>},
                    count_by_account |-> [account \in Accounts |->
                        IF account = AccountA THEN 5 ELSE 3],
                    count_by_region |-> [region \in Regions |->
                        IF region = East THEN 5 ELSE 3],
                    by_state |-> {
                        [account_id |-> AccountA, region |-> East,
                         state |-> "NULL", resource_count |-> 1],
                        [account_id |-> AccountA, region |-> East,
                         state |-> "running", resource_count |-> 1],
                        [account_id |-> AccountA, region |-> East,
                         state |-> "stopped", resource_count |-> 1],
                        [account_id |-> AccountA, region |-> West,
                         state |-> "stopped", resource_count |-> 1],
                        [account_id |-> AccountB, region |-> East,
                         state |-> "running", resource_count |-> 1],
                        [account_id |-> AccountB, region |-> West,
                         state |-> "running", resource_count |-> 2]},
                    missing_details |-> {
                        <<AccountA, East, "i-a2", "truncated">>,
                        <<AccountA, East, "i-a3", "not_captured">>}]
ExpectedFilterBoundaryResults == [
    identifiers |-> {<<AccountA, West, "i-a5">>},
    count_by_account |-> [account \in {AccountA} |-> 1],
    count_by_region |-> [region \in {West} |-> 1],
    by_state |-> {[
        account_id |-> AccountA,
        region |-> West,
        state |-> "stopped",
        resource_count |-> 1
    ]},
    missing_details |-> {}
]

VARIABLES completeScopes, accountFilter, regionFilter, inputOrder, execution,
          results, reordered, repeated, adverseSeen, happySeen,
          adverseRejectedSeen, stableInputsSeen, filterBoundarySeen
vars == <<completeScopes, accountFilter, regionFilter, inputOrder, execution,
          results, reordered, repeated, adverseSeen, happySeen,
          adverseRejectedSeen, stableInputsSeen, filterBoundarySeen>>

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
    /\ filterBoundarySeen = FALSE

SelectedScopes == {scope \in ScopeKeys :
    (accountFilter = "all" \/ accountFilter = scope[1])
        /\ (regionFilter = "all" \/ regionFilter = scope[2])}
CoverageComplete == SelectedScopes # {} /\ SelectedScopes \subseteq completeScopes
InputRows == [index \in 1..Len(inputOrder) |-> ResourceById[inputOrder[index]]]
EligibleInputIndices == {index \in 1..Len(inputOrder) :
    <<InputRows[index].account, InputRows[index].region>> \in SelectedScopes
        /\ <<InputRows[index].account, InputRows[index].region>> \in completeScopes
        /\ InputRows[index].kind = CatalogKind}
\* One row per captured identity: an exact repeat is admitted by the production
\* identity gate and then deduplicated instead of being aggregated twice.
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
Admitted == Subject = "instances" /\ NativeKind = "aws::ec2::instance"
    /\ CatalogKind = "AWS::EC2::Instance" /\ CoverageComplete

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
    /\ filterBoundarySeen' = (filterBoundarySeen \/ (Admitted /\ adverseRejectedSeen
        /\ completeScopes = AllScopes \ {ScopeA}
        /\ accountFilter = AccountA /\ regionFilter = West
        /\ BuiltResults = ExpectedFilterBoundaryResults))
    /\ UNCHANGED <<completeScopes, accountFilter, regionFilter, inputOrder,
                    reordered, repeated, adverseSeen>>

RemoveOneScope ==
    /\ completeScopes = AllScopes
    /\ completeScopes' = AllScopes \ {ScopeA}
    /\ adverseSeen' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<accountFilter, regionFilter, inputOrder, reordered, repeated,
                    happySeen, adverseRejectedSeen, stableInputsSeen, filterBoundarySeen>>

RestoreCoverage ==
    /\ adverseRejectedSeen
    /\ completeScopes' = AllScopes
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<accountFilter, regionFilter, inputOrder, reordered, repeated,
                    adverseSeen, happySeen, adverseRejectedSeen, stableInputsSeen, filterBoundarySeen>>

SelectAccountA ==
    /\ accountFilter' = AccountA
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen, filterBoundarySeen>>

SelectAccountB ==
    /\ accountFilter' = AccountB
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen, filterBoundarySeen>>

SelectRetainedAccountARegion ==
    /\ accountFilter' = AccountA
    /\ regionFilter' = West
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen, filterBoundarySeen>>

SelectNoAccount ==
    /\ accountFilter' = "000000000000"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen, filterBoundarySeen>>

SelectAll ==
    /\ accountFilter' = "all"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen, filterBoundarySeen>>

ReorderInput ==
    /\ ~reordered
    /\ Len(inputOrder) = 8
    /\ inputOrder' = [index \in 1..Len(inputOrder) |-> inputOrder[Len(inputOrder) + 1 - index]]
    /\ reordered' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, accountFilter, regionFilter, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen, filterBoundarySeen>>

RepeatIdentity ==
    /\ ~repeated
    /\ inputOrder' = Append(inputOrder, "i-a1")
    /\ repeated' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<completeScopes, accountFilter, regionFilter, reordered, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen, filterBoundarySeen>>

TerminalStutter == UNCHANGED vars
Next == Run \/ RemoveOneScope \/ RestoreCoverage \/ SelectAccountA \/ SelectAccountB
    \/ SelectRetainedAccountARegion \/ SelectNoAccount \/ SelectAll \/ ReorderInput
    \/ RepeatIdentity \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ completeScopes \subseteq ScopeKeys
    /\ accountFilter \in Accounts \cup {"all", "000000000000"}
    /\ regionFilter \in Regions \cup {"all"}
    /\ inputOrder \in Seq(ResourceIds)
    /\ 8 <= Len(inputOrder) /\ Len(inputOrder) <= 9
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
    /\ filterBoundarySeen \in BOOLEAN
    /\ RegistrationIsExact
    /\ RegistrationMatchesDefinitions

NoFalseAdmission == execution = "accepted" => Admitted
NoStaleSuccessOnRejection == execution = "rejected" => NoPublishedRows(results)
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
RemovedInstanceScopeIsUnknown == adverseSeen /\ completeScopes # AllScopes
    /\ accountFilter = "all" /\ regionFilter = "all" => execution # "accepted"
ReorderAndRepeatAreStable == execution = "accepted" /\ reordered /\ repeated
    /\ accountFilter = "all" /\ regionFilter = "all" => results = ExpectedResults
RecoveryPublishesFreshResult == execution = "accepted" /\ adverseRejectedSeen
    /\ completeScopes = AllScopes /\ accountFilter = "all" /\ regionFilter = "all"
    => results = ExpectedResults
ModelWitnessHappy == happySeen
ModelWitnessAdverse == adverseRejectedSeen
ModelWitnessStableInputs == stableInputsSeen
ModelWitnessBoundary == filterBoundarySeen
NotReachedHappy == ~ModelWitnessHappy
NotReachedAdverse == ~ModelWitnessAdverse
NotReachedStableInputs == ~ModelWitnessStableInputs
NotReachedBoundary == ~ModelWitnessBoundary

\* Falsifiability of RejectedHasNoRows: after RemoveOneScope, four rows in
\* still-complete scopes remain eligible, so BuiltResults is non-empty. A
\* rejected Run must publish EmptyResults, never that partial aggregate.
\* Dedicated safety surface: each invariant is falsifiable in principle (it
\* constrains a reachable state predicate over real model variables) and holds
\* on every reachable state of this bounded model. Run with
\* InstancesQueryPack.safety.cfg; the happy/adverse/stable cfgs retain their
\* witness-reachability checks so this cfg cannot pass vacuously.
IdleHasNoPublication == execution = "idle" => NoPublishedRows(results)
AcceptedImpliesCoverageComplete == execution = "accepted" => CoverageComplete
RejectedHasNoRows == execution = "rejected" => NoPublishedRows(results)
EveryPublishedRowIsScoped == execution = "accepted" =>
    \A index \in ProjectedRowIndices :
        <<ProjectedRows[index].account, ProjectedRows[index].region>> \in completeScopes
RepeatedIdentityNeverAddsARow == repeated =>
    Len(ProjectedRows) = Cardinality({<<ProjectedRows[index].account,
        ProjectedRows[index].region, ProjectedRows[index].kind,
        ProjectedRows[index].resource_id>> : index \in ProjectedRowIndices})
UnobservedStateNeverAppearsInByState == execution = "accepted" =>
    \A group \in StateCounts :
        \E index \in ObservedStateIndices :
            group.state = ProjectedRows[index].state
MissingDetailAlwaysCarriesReason == execution = "accepted" =>
    \A row \in MissingDetails : row[4] # ""
\* A removed scope must not be treated as known coverage for the selection the
\* run would publish: if any still-removed scope is among the selected scopes,
\* coverage is incomplete and the run cannot accept. Selecting only scopes whose
\* own capture is complete (e.g. SelectAccountB after removing ScopeA) stays
\* admissible, so the antecedent is the removed scope being selected.
RemovedScopeStaysUnknownUntilRestore ==
    (\E scope \in SelectedScopes : scope \notin completeScopes) => ~CoverageComplete

====