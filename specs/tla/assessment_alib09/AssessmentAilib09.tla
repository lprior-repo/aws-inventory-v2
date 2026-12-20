---- MODULE AssessmentAilib09 ----
EXTENDS Naturals, FiniteSets, Sequences, TLC

\* ID-specific bounded model of the five offline Amazon RDS database questions
\* registered by crates/assessment/src/query/library/ailib09.rs (Pack 9, query
\* IDs 91..95) and admitted by crates/assessment/src/query/library/decision.rs.
\* The fixture mirrors crates/assessment/tests/ailib09.rs: four captured DB
\* instances across exactly two accounts and two regions, every record carrying
\* an observed DBInstanceStatus value, with mixed detail evidence.

NativeKind == "AWS::RDS::DBInstance"
PackName == "ailib09"
QuestionSlugs == <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
QuestionIds == <<91, 92, 93, 94, 95>>
QuestionNames == {PackName \o "." \o QuestionSlugs[i] : i \in 1..5}
ExpectedNames == {"ailib09.identifiers", "ailib09.count_by_account",
                  "ailib09.count_by_region", "ailib09.by_state", "ailib09.missing_details"}

AccountA == "111111111111"
AccountB == "222222222222"
RegionEast == "us-east-1"
RegionWest == "us-west-2"

RowById == [id \in {"db-a1", "db-a2", "db-b1", "db-b2"} |->
    CASE id = "db-a1" -> [id |-> id, account |-> AccountA, region |-> RegionEast, kind |-> NativeKind,
                          state |-> "available", detail |-> "complete"]
     [] id = "db-a2" -> [id |-> id, account |-> AccountA, region |-> RegionEast, kind |-> NativeKind,
                          state |-> "modifying", detail |-> "truncated"]
     [] id = "db-b1" -> [id |-> id, account |-> AccountB, region |-> RegionWest, kind |-> NativeKind,
                          state |-> "available", detail |-> "decode_failed"]
     [] id = "db-b2" -> [id |-> id, account |-> AccountB, region |-> RegionWest, kind |-> NativeKind,
                          state |-> "backing-up", detail |-> "complete"]]

FixtureOrder == <<"db-a1", "db-a2", "db-b1", "db-b2">>
ReversedOrder == <<"db-b2", "db-b1", "db-a2", "db-a1">>
RepeatedOrder == <<"db-a1", "db-a2", "db-b1", "db-b2", "db-a1">>
OrderVariants == {FixtureOrder, ReversedOrder, RepeatedOrder}

ScopeA == <<AccountA, RegionEast, NativeKind>>
ScopeB == <<AccountB, RegionWest, NativeKind>>
ScopeKeys == {ScopeA, ScopeB}
CoverageStates == {"complete", "unknown"}
AccountFilters == {AccountA, AccountB, "all", "unmatched"}
RegionFilters == {RegionEast, RegionWest, "all", "unmatched"}
AllComplete == [key \in ScopeKeys |-> "complete"]

VARIABLES coverage, accountFilter, regionFilter, order, identityConsistent,
          reordered, repeated, adverseSeen, execution, results,
          happySeen, adverseRejectedSeen, emptyScopeRejectedSeen, recoverySeen,
          reorderSeen, repeatSeen, identityConflictSeen, identityRecoverySeen
vars == <<coverage, accountFilter, regionFilter, order, identityConsistent,
          reordered, repeated, adverseSeen, execution, results,
          happySeen, adverseRejectedSeen, emptyScopeRejectedSeen, recoverySeen,
          reorderSeen, repeatSeen, identityConflictSeen, identityRecoverySeen>>

Init ==
    /\ coverage = AllComplete
    /\ accountFilter = "all"
    /\ regionFilter = "all"
    /\ order = FixtureOrder
    /\ identityConsistent = TRUE
    /\ reordered = FALSE
    /\ repeated = FALSE
    /\ adverseSeen = FALSE
    /\ execution = "idle"
    /\ results = <<>>
    /\ happySeen = FALSE
    /\ adverseRejectedSeen = FALSE
    /\ emptyScopeRejectedSeen = FALSE
    /\ recoverySeen = FALSE
    /\ reorderSeen = FALSE
    /\ repeatSeen = FALSE
    /\ identityConflictSeen = FALSE
    /\ identityRecoverySeen = FALSE

ScopeOf(row) == <<row.account, row.region, row.kind>>
\* Fields of the flat fixture records are accessed directly; ScopeOf is the
\* (account, region, kind) identity of one captured row.
SelectedScopes == {key \in ScopeKeys :
    (accountFilter = "all" \/ accountFilter = key[1])
        /\ (regionFilter = "all" \/ regionFilter = key[2])
        /\ key[3] = NativeKind}
CoverageComplete == SelectedScopes # {} /\ \A key \in SelectedScopes : coverage[key] = "complete"
Admitted == CoverageComplete /\ identityConsistent

InputRows == [index \in 1..Len(order) |-> RowById[order[index]]]
Eligible == {index \in 1..Len(order) :
    ScopeOf(InputRows[index]) \in SelectedScopes
        /\ coverage[ScopeOf(InputRows[index])] = "complete"
        /\ InputRows[index].kind = NativeKind}
\* Production canonical_resources sorts by full identity and collapses exact
\* repeats; sets model the deduplicated projected rows.
Projected == {InputRows[index] : index \in Eligible}
\* Full resource identity: account, region, kind and the captured native id.
UniqueIdent == {<<InputRows[index].account, InputRows[index].region,
                  InputRows[index].kind, InputRows[index].id>> : index \in Eligible}

BuiltResults ==
    [identifiers |-> {<<row.account, row.region, row.id>> : row \in Projected},
     count_by_account |-> [account \in {row.account : row \in Projected} |->
        Cardinality({row \in Projected : row.account = account})],
     count_by_region |-> [region \in {row.region : row \in Projected} |->
        Cardinality({row \in Projected : row.region = region})],
     by_state |-> {<<row.account, row.region, row.state,
                      Cardinality({other \in Projected : other.account = row.account
                          /\ other.region = row.region /\ other.state = row.state})>>
                    : row \in Projected},
     missing_details |-> {<<row.account, row.region, row.id, row.detail>>
                           : row \in {r \in Projected : r.detail # "complete"}}]

IdentifiersExpected == {<<AccountA, RegionEast, "db-a1">>, <<AccountA, RegionEast, "db-a2">>,
                        <<AccountB, RegionWest, "db-b1">>, <<AccountB, RegionWest, "db-b2">>}
CountByAccountExpected == [account \in {AccountA, AccountB} |-> 2]
CountByRegionExpected == [region \in {RegionEast, RegionWest} |-> 2]
ByStateExpected == {<<AccountA, RegionEast, "available", 1>>,
                    <<AccountA, RegionEast, "modifying", 1>>,
                    <<AccountB, RegionWest, "available", 1>>,
                    <<AccountB, RegionWest, "backing-up", 1>>}
MissingDetailsExpected == {<<AccountA, RegionEast, "db-a2", "truncated">>,
                           <<AccountB, RegionWest, "db-b1", "decode_failed">>}
ExpectedAll == [identifiers |-> IdentifiersExpected,
                count_by_account |-> CountByAccountExpected,
                count_by_region |-> CountByRegionExpected,
                by_state |-> ByStateExpected,
                missing_details |-> MissingDetailsExpected]

Run ==
    /\ execution' = IF Admitted THEN "accepted" ELSE "rejected"
    /\ results' = IF Admitted THEN <<BuiltResults>> ELSE <<>>
    /\ happySeen' = (happySeen \/ (Admitted /\ accountFilter = "all" /\ regionFilter = "all"
                                  /\ BuiltResults = ExpectedAll))
    /\ adverseRejectedSeen' = (adverseRejectedSeen \/ (adverseSeen /\ accountFilter = "all"
                                  /\ regionFilter = "all" /\ ~Admitted))
    /\ emptyScopeRejectedSeen' = (emptyScopeRejectedSeen \/ (SelectedScopes = {} /\ ~Admitted))
    /\ recoverySeen' = (recoverySeen \/ (adverseRejectedSeen /\ adverseSeen /\ Admitted
                                  /\ coverage = AllComplete /\ BuiltResults = ExpectedAll))
    /\ reorderSeen' = (reorderSeen \/ (Admitted /\ order = ReversedOrder /\ accountFilter = "all"
                                  /\ regionFilter = "all" /\ BuiltResults = ExpectedAll))
    /\ repeatSeen' = (repeatSeen \/ (Admitted /\ order = RepeatedOrder /\ accountFilter = "all"
                                  /\ regionFilter = "all" /\ BuiltResults = ExpectedAll))
    /\ identityConflictSeen' = (identityConflictSeen \/ ~identityConsistent)
    /\ identityRecoverySeen' = (identityRecoverySeen \/ (identityConflictSeen /\ identityConsistent
                                  /\ Admitted /\ accountFilter = "all" /\ regionFilter = "all"
                                  /\ BuiltResults = ExpectedAll))
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, order, identityConsistent,
                    reordered, repeated, adverseSeen>>

RemoveScopeA ==
    /\ coverage[ScopeA] = "complete"
    /\ coverage' = [coverage EXCEPT ![ScopeA] = "unknown"]
    /\ adverseSeen' = TRUE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<accountFilter, regionFilter, order, identityConsistent, reordered,
                    repeated, happySeen, adverseRejectedSeen, emptyScopeRejectedSeen,
                    recoverySeen, reorderSeen, repeatSeen, identityConflictSeen,
                    identityRecoverySeen>>

RestoreCoverage ==
    /\ adverseSeen
    /\ coverage' = AllComplete
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<accountFilter, regionFilter, order, identityConsistent, reordered,
                    repeated, adverseSeen, happySeen, adverseRejectedSeen,
                    emptyScopeRejectedSeen, recoverySeen, reorderSeen, repeatSeen,
                    identityConflictSeen, identityRecoverySeen>>

SelectFilter ==
    /\ accountFilter' \in AccountFilters
    /\ regionFilter' \in RegionFilters
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, order, identityConsistent, reordered, repeated, adverseSeen,
                    happySeen, adverseRejectedSeen, emptyScopeRejectedSeen, recoverySeen,
                    reorderSeen, repeatSeen, identityConflictSeen, identityRecoverySeen>>

ReorderInput ==
    /\ ~reordered
    /\ order' = ReversedOrder
    /\ reordered' = TRUE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, identityConsistent, repeated,
                    adverseSeen, happySeen, adverseRejectedSeen, emptyScopeRejectedSeen,
                    recoverySeen, reorderSeen, repeatSeen, identityConflictSeen, identityRecoverySeen>>

RepeatIdentity ==
    /\ ~repeated
    /\ order' = RepeatedOrder
    /\ repeated' = TRUE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, identityConsistent,
                    reordered, adverseSeen, happySeen, adverseRejectedSeen,
                    emptyScopeRejectedSeen, recoverySeen, reorderSeen, repeatSeen,
                    identityConflictSeen, identityRecoverySeen>>

ConflictIdentity ==
    /\ identityConsistent
    /\ identityConsistent' = FALSE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, order, reordered, repeated,
                    adverseSeen, happySeen, adverseRejectedSeen, emptyScopeRejectedSeen,
                    recoverySeen, reorderSeen, repeatSeen, identityConflictSeen,
                    identityRecoverySeen>>

RecoverIdentity ==
    /\ ~identityConsistent
    /\ identityConsistent' = TRUE
    /\ execution' = "idle"
    /\ results' = <<>>
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, order, reordered, repeated,
                    adverseSeen, happySeen, adverseRejectedSeen, emptyScopeRejectedSeen,
                    recoverySeen, reorderSeen, repeatSeen, identityConflictSeen,
                    identityRecoverySeen>>

Next == Run \/ RemoveScopeA \/ RestoreCoverage \/ SelectFilter \/ ReorderInput \/
        RepeatIdentity \/ ConflictIdentity \/ RecoverIdentity
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ coverage \in [ScopeKeys -> CoverageStates]
    /\ accountFilter \in AccountFilters
    /\ regionFilter \in RegionFilters
    /\ order \in OrderVariants
    /\ identityConsistent \in BOOLEAN
    /\ reordered \in BOOLEAN
    /\ repeated \in BOOLEAN
    /\ adverseSeen \in BOOLEAN
    /\ execution \in {"idle", "accepted", "rejected"}
    /\ results \in {<<>>, <<BuiltResults>>}
    /\ happySeen \in BOOLEAN
    /\ adverseRejectedSeen \in BOOLEAN
    /\ emptyScopeRejectedSeen \in BOOLEAN
    /\ recoverySeen \in BOOLEAN
    /\ reorderSeen \in BOOLEAN
    /\ repeatSeen \in BOOLEAN
    /\ identityConflictSeen \in BOOLEAN
    /\ identityRecoverySeen \in BOOLEAN

NoFalseAdmission == execution = "accepted" => Admitted
NoStaleSuccessOnRejection == execution = "rejected" => results = <<>>
ExactPublishedResults == execution = "accepted" => results = <<BuiltResults>>
FullFixtureRowsExact ==
    /\ execution = "accepted"
    /\ accountFilter = "all"
    /\ regionFilter = "all"
    /\ coverage = AllComplete
    => results = <<ExpectedAll>>
NoCrossAccountRows == execution = "accepted" =>
    \A row \in Projected : row.account \in {key[1] : key \in SelectedScopes}
        /\ row.region \in {key[2] : key \in SelectedScopes}
        /\ row.kind = NativeKind
NoAcceptedRunUnderRemovedScope ==
    /\ (execution = "accepted" /\ accountFilter = "all" /\ regionFilter = "all")
        => coverage = AllComplete
\* Accepted runs publish no duplicated aggregates: the projected identity set has
\* exactly as many elements as the projected row set, and a repeated-identity run
\* on the full complete fixture still publishes the exact expected five results.
NoDuplicateIdentityAggregates ==
    /\ ((execution = "accepted" /\ accountFilter = "all" /\ regionFilter = "all"
            /\ coverage = AllComplete)
        => Cardinality(UniqueIdent) = Cardinality(Projected))
    /\ ((execution = "accepted" /\ repeated /\ accountFilter = "all"
            /\ regionFilter = "all" /\ coverage = AllComplete)
        => results = <<ExpectedAll>>)
ReorderRepeatStable ==
    /\ ((execution = "accepted"
        /\ (reordered \/ repeated)
        /\ accountFilter = "all"
        /\ regionFilter = "all"
        /\ coverage = AllComplete)
        => results = <<ExpectedAll>>)
ModelRegistrationIsConsistent ==
    /\ QuestionNames = ExpectedNames
    /\ QuestionIds = <<91, 92, 93, 94, 95>>
    /\ Cardinality(QuestionNames) = 5

NotReachedHappyFiveExact == ~happySeen
NotReachedAdverseRejection == ~adverseRejectedSeen
NotReachedReorderRepeatStable == ~(reorderSeen /\ repeatSeen)
====

