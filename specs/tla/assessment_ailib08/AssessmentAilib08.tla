---- MODULE AssessmentAilib08 ----
\* Refinement: captured scope transitions correspond to CapturedInventory projection;
\* Run abstracts InventoryPack::run / InventoryLibrary::run coverage admission and
\* Q07's five read-only SQL results. Exact SQL rows are independently asserted by
\* crates/assessment/tests/ailib08.rs; rejection clears publication before return.
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario

AccountA == "111111111111"
AccountB == "222222222222"
AccountNone == "999999999999"
RegionEast == "us-east-1"
RegionWest == "us-west-2"
NativeKind == "aws::elasticloadbalancing::load_balancer"
CatalogKind == "AWS::ElasticLoadBalancing::LoadBalancer"
PackName == "ailib08"

ArnA1 == "arn:aws:elasticloadbalancing:us-east-1:111111111111:loadbalancer/app/alpha/0123456789abcdef"
ArnA2 == "arn:aws:elasticloadbalancing:us-east-1:111111111111:loadbalancer/net/bravo/1123456789abcdef"
ArnB1 == "arn:aws:elasticloadbalancing:us-east-1:222222222222:loadbalancer/app/charlie/2123456789abcdef"
ArnB2 == "arn:aws:elasticloadbalancing:us-west-2:222222222222:loadbalancer/net/delta/3123456789abcdef"

QuestionSlugs == <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
QuestionNames == <<"ailib08.identifiers", "ailib08.count_by_account",
                   "ailib08.count_by_region", "ailib08.by_state",
                   "ailib08.missing_details">>
QuestionIds == <<81, 82, 83, 84, 85>>
RegistrationIsExact ==
    /\ NativeKind = "aws::elasticloadbalancing::load_balancer"
    /\ CatalogKind = "AWS::ElasticLoadBalancing::LoadBalancer"
    /\ PackName = "ailib08"
    /\ QuestionSlugs = <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
    /\ QuestionNames = <<"ailib08.identifiers", "ailib08.count_by_account",
                         "ailib08.count_by_region", "ailib08.by_state",
                         "ailib08.missing_details">>
    /\ QuestionIds = <<81, 82, 83, 84, 85>>

Row(account, region, id, state, observed, complete, reason) ==
  [account |-> account, region |-> region, id |-> id, state |-> state,
   observed |-> observed, complete |-> complete, reason |-> reason]

BaseRowById ==
  [id \in {ArnA1, ArnA2, ArnB1, ArnB2} |->
    CASE id = ArnA1 -> Row(AccountA, RegionEast, ArnA1, "active", TRUE, TRUE, "")
      [] id = ArnA2 -> Row(AccountA, RegionEast, ArnA2, "provisioning", TRUE, FALSE, "truncated")
      [] id = ArnB1 -> Row(AccountB, RegionEast, ArnB1, "active", TRUE, TRUE, "")
      [] id = ArnB2 -> Row(AccountB, RegionWest, ArnB2, "active", TRUE, FALSE, "decode_failed")]

ResourceIds == {ArnA1, ArnA2, ArnB1, ArnB2}
FixtureOrder == <<ArnA1, ArnA2, ArnB1, ArnB2>>
IdentityTriples == {<<AccountA, RegionEast, ArnA1>>, <<AccountA, RegionEast, ArnA2>>,
                    <<AccountB, RegionEast, ArnB1>>, <<AccountB, RegionWest, ArnB2>>}
MissingDetailTuples == {<<AccountA, RegionEast, ArnA2, "truncated">>,
                        <<AccountB, RegionWest, ArnB2, "decode_failed">>}

Scope(account, region, status) ==
  [account |-> account, region |-> region, kind |-> CatalogKind, status |-> status]

ScopeType(scope) ==
    DOMAIN scope = {"account", "region", "kind", "status"}
        /\ scope.account \in {AccountA, AccountB}
        /\ scope.region \in {RegionEast, RegionWest}
        /\ scope.kind = CatalogKind
        /\ scope.status \in {"complete", "incomplete"}

AllScopes == {Scope(AccountA, RegionEast, "complete"),
              Scope(AccountB, RegionEast, "complete"),
              Scope(AccountB, RegionWest, "complete")}
RemovedScopes == {Scope(AccountA, RegionEast, "incomplete"),
                  Scope(AccountB, RegionEast, "complete"),
                  Scope(AccountB, RegionWest, "complete")}

EmptyCountMap == [q \in {} |-> 0]
EmptyResults == [identifiers |-> {}, count_by_account |-> EmptyCountMap,
                 count_by_region |-> EmptyCountMap, by_state |-> {},
                 missing_details |-> {}]
ExpectedResults ==
  [identifiers |-> {<<AccountA, RegionEast, ArnA1>>, <<AccountA, RegionEast, ArnA2>>,
                    <<AccountB, RegionEast, ArnB1>>, <<AccountB, RegionWest, ArnB2>>},
   count_by_account |-> [a \in {AccountA, AccountB} |-> 2],
   count_by_region |-> [r \in {RegionEast, RegionWest} |-> IF r = RegionEast THEN 3 ELSE 1],
   by_state |-> {
     [region |-> RegionEast, state |-> "active", account_id |-> AccountA, resource_count |-> 1],
     [region |-> RegionEast, state |-> "provisioning", account_id |-> AccountA, resource_count |-> 1],
     [region |-> RegionEast, state |-> "active", account_id |-> AccountB, resource_count |-> 1],
     [region |-> RegionWest, state |-> "active", account_id |-> AccountB, resource_count |-> 1]},
   missing_details |-> {<<AccountA, RegionEast, ArnA2, "truncated">>,
                        <<AccountB, RegionWest, ArnB2, "decode_failed">>}]

VARIABLES scopes, accountFilter, regionFilter, inputOrder, projectionStatus,
          execution, results, reordered, repeated, conflictingRepeat, adverseSeen,
          happySeen, adverseRejectedSeen, stableInputsSeen
vars == <<scopes, accountFilter, regionFilter, inputOrder, projectionStatus,
          execution, results, reordered, repeated, conflictingRepeat, adverseSeen,
          happySeen, adverseRejectedSeen, stableInputsSeen>>

Init ==
    /\ Scenario \in {"happy", "adverse", "boundary"}
    /\ scopes = AllScopes
    /\ accountFilter = "all"
    /\ regionFilter = "all"
    /\ inputOrder = FixtureOrder
    /\ projectionStatus = "pending"
    /\ execution = "idle"
    /\ results = EmptyResults
    /\ reordered = FALSE
    /\ repeated = FALSE
    /\ conflictingRepeat = FALSE
    /\ adverseSeen = FALSE
    /\ happySeen = FALSE
    /\ adverseRejectedSeen = FALSE
    /\ stableInputsSeen = FALSE

SelectedScopes == {scope \in scopes :
    (accountFilter = "all" \/ accountFilter = scope.account)
        /\ (regionFilter = "all" \/ regionFilter = scope.region)}
CoverageComplete == SelectedScopes # {} /\ \A scope \in SelectedScopes : scope.status = "complete"
SubjectMatches == NativeKind = "aws::elasticloadbalancing::load_balancer"
    /\ CatalogKind = "AWS::ElasticLoadBalancing::LoadBalancer"

InputRows == [index \in 1..Len(inputOrder) |->
    IF conflictingRepeat /\ index = Len(inputOrder)
    THEN [BaseRowById[inputOrder[index]] EXCEPT !.state = "inactive"]
    ELSE BaseRowById[inputOrder[index]]]
InputOrderIdentity(index) ==
    <<InputRows[index].account, InputRows[index].region, CatalogKind, InputRows[index].id>>
IdentityPayloadsConsistent ==
    \A i, j \in 1..Len(inputOrder) :
        InputOrderIdentity(i) = InputOrderIdentity(j) => InputRows[i] = InputRows[j]
EligibleIndices == {index \in 1..Len(inputOrder) :
    \E scope \in SelectedScopes :
        scope.account = InputRows[index].account
            /\ scope.region = InputRows[index].region
            /\ scope.kind = CatalogKind
            /\ scope.status = "complete"}
CanonicalIndices == SelectSeq(
    [index \in 1..Len(inputOrder) |-> index],
    LAMBDA index: index \in EligibleIndices
        /\ \A earlier \in 1..(index - 1) :
            earlier \notin EligibleIndices
                \/ InputOrderIdentity(earlier) # InputOrderIdentity(index))
ProjectedRows == [index \in 1..Len(CanonicalIndices) |-> InputRows[CanonicalIndices[index]]]
ProjectedIndices == 1..Len(ProjectedRows)

Identifiers == {<<ProjectedRows[i].account, ProjectedRows[i].region, ProjectedRows[i].id>>
                : i \in ProjectedIndices}
AccountsInResult == {ProjectedRows[i].account : i \in ProjectedIndices}
RegionsInResult == {ProjectedRows[i].region : i \in ProjectedIndices}
AccountCounts == [a \in AccountsInResult |->
    Cardinality({i \in ProjectedIndices : ProjectedRows[i].account = a})]
RegionCounts == [r \in RegionsInResult |->
    Cardinality({i \in ProjectedIndices : ProjectedRows[i].region = r})]
ObservedIndices == {i \in ProjectedIndices : ProjectedRows[i].observed}
StateKeys == {<<ProjectedRows[i].account, ProjectedRows[i].region, ProjectedRows[i].state>>
               : i \in ObservedIndices}
StateGroups == {[region |-> key[2], state |-> key[3], account_id |-> key[1],
                 resource_count |-> Cardinality({i \in ObservedIndices :
                     <<ProjectedRows[i].account, ProjectedRows[i].region,
                       ProjectedRows[i].state>> = key})]
                : key \in StateKeys}
MissingIndices == {i \in ProjectedIndices : ~ProjectedRows[i].complete}
MissingDetails == {<<ProjectedRows[i].account, ProjectedRows[i].region,
                     ProjectedRows[i].id, ProjectedRows[i].reason>>
                   : i \in MissingIndices}
BuiltResults == [identifiers |-> Identifiers,
                 count_by_account |-> AccountCounts,
                 count_by_region |-> RegionCounts,
                 by_state |-> StateGroups,
                 missing_details |-> MissingDetails]

Admitted == RegistrationIsExact /\ SubjectMatches /\ CoverageComplete

Project ==
    /\ projectionStatus = "pending"
    /\ execution = "idle"
    /\ projectionStatus' = IF IdentityPayloadsConsistent
        THEN "ready" ELSE "conflicting_identity"
    /\ execution' = "idle"
    /\ UNCHANGED <<scopes, accountFilter, regionFilter, inputOrder, results,
                    reordered, repeated, conflictingRepeat, adverseSeen, happySeen,
                    adverseRejectedSeen, stableInputsSeen>>

Run ==
    /\ projectionStatus = "ready"
    /\ execution' = IF Admitted THEN "accepted" ELSE "rejected"
    /\ results' = IF Admitted THEN BuiltResults ELSE EmptyResults
    /\ happySeen' = (happySeen \/ (Admitted /\ accountFilter = "all"
        /\ regionFilter = "all" /\ ~reordered /\ ~repeated
        /\ BuiltResults = ExpectedResults))
    /\ adverseRejectedSeen' = (adverseRejectedSeen \/ (adverseSeen
        /\ happySeen /\ accountFilter = "all"
        /\ regionFilter = "all" /\ ~Admitted))
    /\ stableInputsSeen' = (stableInputsSeen \/ (Admitted /\ reordered /\ repeated
        /\ accountFilter = "all" /\ regionFilter = "all"
        /\ BuiltResults = ExpectedResults))
    /\ UNCHANGED <<scopes, accountFilter, regionFilter, inputOrder, projectionStatus,
                    reordered, repeated, conflictingRepeat, adverseSeen>>

RemoveOneScope ==
    /\ Scenario = "adverse"
    /\ scopes = AllScopes
    /\ scopes' = RemovedScopes
    /\ adverseSeen' = TRUE
    /\ projectionStatus' = "pending"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<accountFilter, regionFilter, inputOrder, reordered,
                    repeated, conflictingRepeat, happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectAll ==
    /\ accountFilter' = "all"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ projectionStatus' = projectionStatus
    /\ UNCHANGED <<scopes, inputOrder, reordered, repeated, conflictingRepeat, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectAccountA ==
    /\ accountFilter' = AccountA
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ projectionStatus' = projectionStatus
    /\ UNCHANGED <<scopes, inputOrder, reordered, repeated, conflictingRepeat, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectAccountB ==
    /\ accountFilter' = AccountB
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ projectionStatus' = projectionStatus
    /\ UNCHANGED <<scopes, inputOrder, reordered, repeated, conflictingRepeat, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectAccountAEast ==
    /\ accountFilter' = AccountA
    /\ regionFilter' = RegionEast
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ projectionStatus' = projectionStatus
    /\ UNCHANGED <<scopes, inputOrder, reordered, repeated, conflictingRepeat, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectAccountBEast ==
    /\ accountFilter' = AccountB
    /\ regionFilter' = RegionEast
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ projectionStatus' = projectionStatus
    /\ UNCHANGED <<scopes, inputOrder, reordered, repeated, conflictingRepeat, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectAccountBWest ==
    /\ accountFilter' = AccountB
    /\ regionFilter' = RegionWest
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ projectionStatus' = projectionStatus
    /\ UNCHANGED <<scopes, inputOrder, reordered, repeated, conflictingRepeat, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectMismatch ==
    /\ accountFilter' = AccountA
    /\ regionFilter' = RegionWest
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ projectionStatus' = projectionStatus
    /\ UNCHANGED <<scopes, inputOrder, reordered, repeated, conflictingRepeat, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

SelectUnknownAccount ==
    /\ accountFilter' = AccountNone
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ projectionStatus' = projectionStatus
    /\ UNCHANGED <<scopes, inputOrder, reordered, repeated, conflictingRepeat, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

ReorderInput ==
    /\ ~reordered
    /\ Len(inputOrder) = 4
    /\ inputOrder' = [i \in 1..Len(inputOrder) |-> inputOrder[Len(inputOrder) + 1 - i]]
    /\ reordered' = TRUE
    /\ projectionStatus' = "pending"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<scopes, accountFilter, regionFilter, repeated, conflictingRepeat, adverseSeen,
                    happySeen, adverseRejectedSeen, stableInputsSeen>>

RepeatIdentity ==
    /\ ~repeated
    /\ Len(inputOrder) = 4
    /\ inputOrder' = Append(inputOrder, ArnA1)
    /\ repeated' = TRUE
    /\ projectionStatus' = "pending"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<scopes, accountFilter, regionFilter, reordered,
                    conflictingRepeat, adverseSeen, happySeen, adverseRejectedSeen,
                    stableInputsSeen>>

ConflictRepeatIdentity ==
    /\ repeated
    /\ ~conflictingRepeat
    /\ Len(inputOrder) = 5
    /\ conflictingRepeat' = TRUE
    /\ projectionStatus' = "pending"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<scopes, accountFilter, regionFilter, inputOrder,
                    reordered, repeated, adverseSeen, happySeen, adverseRejectedSeen,
                    stableInputsSeen>>

RestoreCoverage ==
    /\ adverseSeen
    /\ scopes = RemovedScopes
    /\ scopes' = AllScopes
    /\ projectionStatus' = "pending"
    /\ execution' = "idle"
    /\ results' = EmptyResults
    /\ UNCHANGED <<accountFilter, regionFilter, inputOrder, reordered, repeated,
                    conflictingRepeat, adverseSeen, happySeen, adverseRejectedSeen,
                    stableInputsSeen>>

TerminalStutter == UNCHANGED vars

Next == Project \/ Run \/ RemoveOneScope \/ SelectAll \/ SelectAccountA \/ SelectAccountB
    \/ SelectAccountAEast \/ SelectAccountBEast \/ SelectAccountBWest \/ SelectMismatch
    \/ SelectUnknownAccount \/ RestoreCoverage \/ ReorderInput \/ RepeatIdentity
    \/ ConflictRepeatIdentity \/ TerminalStutter
Spec == Init /\ [][Next]_vars

StateGroupType(group) ==
    DOMAIN group = {"region", "state", "account_id", "resource_count"}
        /\ group.region \in {RegionEast, RegionWest}
        /\ group.state \in {"active", "provisioning"}
        /\ group.account_id \in {AccountA, AccountB}
        /\ group.resource_count \in 1..4

CountMapType(counts, keys) ==
    /\ DOMAIN counts \subseteq keys
    /\ \A key \in DOMAIN counts : counts[key] \in 1..4

ResultsType ==
    /\ DOMAIN results = {"identifiers", "count_by_account", "count_by_region",
                         "by_state", "missing_details"}
    /\ results.identifiers \subseteq IdentityTriples
    /\ CountMapType(results.count_by_account, {AccountA, AccountB})
    /\ CountMapType(results.count_by_region, {RegionEast, RegionWest})
    /\ \A group \in results.by_state : StateGroupType(group)
    /\ results.missing_details \subseteq MissingDetailTuples

TypeOK ==
    /\ Scenario \in {"happy", "adverse", "boundary"}
    /\ \A scope \in scopes : ScopeType(scope)
    /\ accountFilter \in {"all", AccountA, AccountB, AccountNone}
    /\ regionFilter \in {"all", RegionEast, RegionWest}
    /\ inputOrder \in Seq({ArnA1, ArnA2, ArnB1, ArnB2})
    /\ 4 <= Len(inputOrder) /\ Len(inputOrder) <= 5
    /\ projectionStatus \in {"pending", "ready", "conflicting_identity"}
    /\ execution \in {"idle", "accepted", "rejected"}
    /\ ResultsType
    /\ reordered \in BOOLEAN
    /\ repeated \in BOOLEAN
    /\ conflictingRepeat \in BOOLEAN
    /\ adverseSeen \in BOOLEAN
    /\ happySeen \in BOOLEAN
    /\ adverseRejectedSeen \in BOOLEAN
    /\ stableInputsSeen \in BOOLEAN
    /\ RegistrationIsExact

NoFalseAdmission == execution = "accepted" => projectionStatus = "ready" /\ Admitted
ConflictingIdentityRejected == conflictingRepeat /\ projectionStatus # "pending" =>
    projectionStatus = "conflicting_identity" /\ execution = "idle" /\ results = EmptyResults
NoStaleSuccessOnRejection == execution = "rejected" => results = EmptyResults
IdleHasNoPublication == execution = "idle" => results = EmptyResults
ExactPublishedResults == execution = "accepted" => results = BuiltResults
FullFixtureRowsExact == execution = "accepted" /\ accountFilter = "all"
    /\ regionFilter = "all" => results = ExpectedResults
NoCrossAccountRows == execution = "accepted" =>
    \A i \in ProjectedIndices :
        (accountFilter = "all" \/ ProjectedRows[i].account = accountFilter)
        /\ (regionFilter = "all" \/ ProjectedRows[i].region = regionFilter)
NoUncoveredRows == execution = "accepted" =>
    \A i \in ProjectedIndices :
        \E scope \in SelectedScopes :
            scope.account = ProjectedRows[i].account
                /\ scope.region = ProjectedRows[i].region
                /\ scope.kind = CatalogKind
                /\ scope.status = "complete"
NoDuplicateIdentityAggregates == execution = "accepted" =>
    Cardinality({<<ProjectedRows[i].account, ProjectedRows[i].region,
                  ProjectedRows[i].id>> : i \in ProjectedIndices}) = Len(ProjectedRows)
        /\ (repeated /\ accountFilter = "all" /\ regionFilter = "all"
            => results = ExpectedResults)
MissingScopeCannotReportZero == SelectedScopes = {} => execution # "accepted"
ConflictingIdentityHasNoPublication == conflictingRepeat /\ execution = "idle"
    => results = EmptyResults
ProjectionPrecedesAdmission == execution # "idle" => projectionStatus = "ready"
RemovedLoadBalancerScopeIsUnknown == adverseSeen /\ scopes = RemovedScopes
    /\ accountFilter = "all" /\ regionFilter = "all" => execution # "accepted"
ReorderAndRepeatAreStable == execution = "accepted" /\ reordered /\ repeated
    /\ accountFilter = "all" /\ regionFilter = "all" => results = ExpectedResults
RecoveryPublishesFreshResult == execution = "accepted" /\ adverseRejectedSeen
    /\ scopes = AllScopes /\ accountFilter = "all" /\ regionFilter = "all"
    => results = ExpectedResults
ModelWitnessHappy == happySeen
ModelWitnessAdverse == adverseRejectedSeen
ModelWitnessStableInputs == stableInputsSeen
ModelWitnessConflictRejected == projectionStatus = "conflicting_identity"
NotReachedHappy == ~ModelWitnessHappy
NotReachedAdverse == ~ModelWitnessAdverse
NotReachedBoundary == ~(ModelWitnessStableInputs /\ ModelWitnessConflictRejected)
====
