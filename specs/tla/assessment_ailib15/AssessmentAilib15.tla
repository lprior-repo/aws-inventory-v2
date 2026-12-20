---- MODULE AssessmentAilib15 ----
EXTENDS Naturals, FiniteSets, Sequences, TLC

Accounts == {"111111111111", "222222222222"}
Regions == {"us-east-1", "us-west-2"}
NativeKind == "aws::ecs::cluster"
ScopeA == <<"111111111111", "us-east-1", NativeKind>>
ScopeB == <<"222222222222", "us-west-2", NativeKind>>
Scopes == {ScopeA, ScopeB}
ResourceIds == {"alpha", "beta", "gamma", "delta", "epsilon"}
\* SqlNull is a distinct model value for SQL NULL, not the text "NULL".
SqlNull == "SQL_NULL"
Statuses == {"ACTIVE", "PROVISIONING", SqlNull}

Fixture == [id \in ResourceIds |->
    CASE id = "alpha" -> [account |-> "111111111111", region |-> "us-east-1",
                           kind |-> NativeKind, id |-> "alpha", state |-> "ACTIVE",
                           state_observed |-> TRUE, detail |-> "complete"]
      [] id = "beta" -> [account |-> "111111111111", region |-> "us-east-1",
                          kind |-> NativeKind, id |-> "beta", state |-> "PROVISIONING",
                          state_observed |-> TRUE, detail |-> "truncated"]
      [] id = "gamma" -> [account |-> "222222222222", region |-> "us-west-2",
                           kind |-> NativeKind, id |-> "gamma", state |-> "ACTIVE",
                           state_observed |-> TRUE, detail |-> "decode_failed"]
      [] id = "delta" -> [account |-> "222222222222", region |-> "us-west-2",
                           kind |-> NativeKind, id |-> "delta", state |-> SqlNull,
                           state_observed |-> FALSE, detail |-> "not_captured"]
      [] id = "epsilon" -> [account |-> "222222222222", region |-> "us-west-2",
                             kind |-> NativeKind, id |-> "epsilon", state |-> SqlNull,
                             state_observed |-> TRUE, detail |-> "complete"]]
ConflictingAlpha == [Fixture["alpha"] EXCEPT !.state = "PROVISIONING"]
FixtureOrder == <<"alpha", "beta", "gamma", "delta", "epsilon">>
\* Count maps are functions even when empty; bare {} would make TLC compare
\* incompatible empty-set and empty-function values in TypeOK.
EmptyResult == [identifiers |-> {},
                count_by_account |-> [account \in {} |-> 0],
                count_by_region |-> [region \in {} |-> 0],
                by_state |-> {}, missing_details |-> {}]
ExpectedAll == [identifiers |-> {
                    <<"111111111111", "us-east-1", "alpha">>,
                    <<"111111111111", "us-east-1", "beta">>,
                    <<"222222222222", "us-west-2", "gamma">>,
                    <<"222222222222", "us-west-2", "delta">>,
                    <<"222222222222", "us-west-2", "epsilon">>},
                count_by_account |-> [account \in Accounts |->
                    IF account = "111111111111" THEN 2 ELSE 3],
                count_by_region |-> [region \in Regions |->
                    IF region = "us-east-1" THEN 2 ELSE 3],
                by_state |-> {
                    <<"111111111111", "us-east-1", "ACTIVE", 1>>,
                    <<"111111111111", "us-east-1", "PROVISIONING", 1>>,
                    <<"222222222222", "us-west-2", SqlNull, 1>>,
                    <<"222222222222", "us-west-2", "ACTIVE", 1>>},
                missing_details |-> {
                    <<"111111111111", "us-east-1", "beta", "truncated">>,
                    <<"222222222222", "us-west-2", "gamma", "decode_failed">>,
                    <<"222222222222", "us-west-2", "delta", "not_captured">>}]

VARIABLES coverage, accountFilter, regionFilter, order, execution, results,
          removed, reordered, repeated, acceptedWitness, adverseWitness, boundaryWitness,
          payloadCollision, failedAfterSuccess
vars == <<coverage, accountFilter, regionFilter, order, execution, results,
          removed, reordered, repeated, acceptedWitness, adverseWitness, boundaryWitness,
          payloadCollision, failedAfterSuccess>>

Init ==
    /\ coverage = [scope \in Scopes |-> "complete"]
    /\ accountFilter = "all"
    /\ regionFilter = "all"
    /\ order = FixtureOrder
    /\ execution = "idle"
    /\ results = EmptyResult
    /\ removed = FALSE
    /\ reordered = FALSE
    /\ repeated = FALSE
    /\ acceptedWitness = FALSE
    /\ adverseWitness = FALSE
    /\ boundaryWitness = FALSE
    /\ payloadCollision = FALSE
    /\ failedAfterSuccess = FALSE

SelectedScopes == {scope \in Scopes :
    (accountFilter = "all" \/ accountFilter = scope[1])
        /\ (regionFilter = "all" \/ regionFilter = scope[2])}
CoverageComplete == SelectedScopes # {} /\
    \A scope \in SelectedScopes : coverage[scope] = "complete"
InputRows == {Fixture[order[index]] : index \in 1..Len(order)}
    \cup (IF payloadCollision THEN {ConflictingAlpha} ELSE {})
ProjectedRows == {row \in InputRows :
    <<row.account, row.region, row.kind>> \in SelectedScopes
        /\ coverage[<<row.account, row.region, row.kind>>] = "complete"
        /\ row.kind = NativeKind}
UniqueIdentities == {<<row.account, row.region, row.kind, row.id>> : row \in ProjectedRows}
AccountsInResult == {row.account : row \in ProjectedRows}
RegionsInResult == {row.region : row \in ProjectedRows}
AccountCounts == [account \in AccountsInResult |->
    Cardinality({row \in ProjectedRows : row.account = account})]
RegionCounts == [region \in RegionsInResult |->
    Cardinality({row \in ProjectedRows : row.region = region})]
StateGroups == {<<row.account, row.region, row.state,
                  Cardinality({candidate \in ProjectedRows : candidate.state_observed
                      /\ candidate.account = row.account
                      /\ candidate.region = row.region
                      /\ candidate.state = row.state})>>
                : row \in {r \in ProjectedRows : r.state_observed}}
MissingDetails == {<<row.account, row.region, row.id, row.detail>>
                   : row \in {r \in ProjectedRows : r.detail # "complete"}}
BuiltResults == [identifiers |-> {<<row.account, row.region, row.id>> : row \in ProjectedRows},
                 count_by_account |-> AccountCounts,
                 count_by_region |-> RegionCounts,
                 by_state |-> StateGroups,
                 missing_details |-> MissingDetails]
Admitted == CoverageComplete /\ ~payloadCollision

Run ==
    /\ execution' = (IF Admitted THEN "accepted" ELSE "rejected")
    /\ results' = (IF Admitted THEN BuiltResults ELSE EmptyResult)
    /\ acceptedWitness' = (acceptedWitness \/ (Admitted /\ BuiltResults = ExpectedAll))
    /\ adverseWitness' = (adverseWitness \/ (removed /\ ~Admitted /\ results' = EmptyResult))
    /\ boundaryWitness' = (boundaryWitness \/
        (Admitted /\ (reordered \/ repeated) /\ BuiltResults = ExpectedAll))
    /\ failedAfterSuccess' = (failedAfterSuccess \/ (acceptedWitness /\ ~Admitted))
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, order, removed,
                    reordered, repeated, payloadCollision>>

RemoveScopeCoverage ==
    /\ coverage[ScopeB] = "complete"
    /\ coverage' = [coverage EXCEPT ![ScopeB] = "unknown"]
    /\ removed' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResult
    /\ UNCHANGED <<accountFilter, regionFilter, order, reordered, repeated,
                    acceptedWitness, adverseWitness, boundaryWitness, payloadCollision,
                    failedAfterSuccess>>
RestoreScopeCoverage ==
    /\ removed
    /\ coverage' = [scope \in Scopes |-> "complete"]
    /\ removed' = FALSE
    /\ execution' = "idle"
    /\ results' = EmptyResult
    /\ UNCHANGED <<accountFilter, regionFilter, order, reordered, repeated,
                    acceptedWitness, adverseWitness, boundaryWitness, payloadCollision,
                    failedAfterSuccess>>
SelectAccountA ==
    /\ accountFilter' = "111111111111"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResult
    /\ UNCHANGED <<coverage, order, removed, reordered, repeated,
                    acceptedWitness, adverseWitness, boundaryWitness, payloadCollision,
                    failedAfterSuccess>>
SelectDisjointFilters ==
    /\ (accountFilter # "111111111111" \/ regionFilter # "us-west-2")
    /\ accountFilter' = "111111111111"
    /\ regionFilter' = "us-west-2"
    /\ execution' = "idle"
    /\ results' = EmptyResult
    /\ UNCHANGED <<coverage, order, removed, reordered, repeated,
                    acceptedWitness, adverseWitness, boundaryWitness, payloadCollision,
                    failedAfterSuccess>>
SelectAll ==
    /\ accountFilter' = "all"
    /\ regionFilter' = "all"
    /\ execution' = "idle"
    /\ results' = EmptyResult
    /\ UNCHANGED <<coverage, order, removed, reordered, repeated,
                    acceptedWitness, adverseWitness, boundaryWitness, payloadCollision,
                    failedAfterSuccess>>
ReorderInputs ==
    /\ ~reordered
    /\ order' = <<order[5], order[4], order[3], order[2], order[1]>>
    /\ reordered' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResult
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, removed, repeated,
                    acceptedWitness, adverseWitness, boundaryWitness, payloadCollision,
                    failedAfterSuccess>>
RepeatIdentity ==
    /\ ~repeated
    /\ Len(order) < 6
    /\ order' = Append(order, "alpha")
    /\ repeated' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResult
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, removed, reordered,
                    acceptedWitness, adverseWitness, boundaryWitness, payloadCollision,
                    failedAfterSuccess>>
CollidePayload ==
    /\ ~payloadCollision
    /\ ~repeated
    /\ Len(order) < 6
    /\ order' = Append(order, "alpha")
    /\ payloadCollision' = TRUE
    /\ repeated' = TRUE
    /\ execution' = "idle"
    /\ results' = EmptyResult
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, removed, reordered,
                    acceptedWitness, adverseWitness, boundaryWitness, failedAfterSuccess>>
RepairPayloadCollision ==
    /\ payloadCollision
    /\ execution = "rejected"
    /\ payloadCollision' = FALSE
    /\ execution' = "idle"
    /\ results' = EmptyResult
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, order, removed, reordered, repeated,
                    acceptedWitness, adverseWitness, boundaryWitness, failedAfterSuccess>>
RunAfterReorderOrRepeat ==
    /\ execution = "idle"
    /\ (reordered \/ repeated)
    /\ execution' = (IF Admitted THEN "accepted" ELSE "rejected")
    /\ results' = (IF Admitted THEN BuiltResults ELSE EmptyResult)
    /\ acceptedWitness' = (acceptedWitness \/ (Admitted /\ BuiltResults = ExpectedAll))
    /\ adverseWitness' = (adverseWitness \/ (removed /\ ~Admitted /\ results' = EmptyResult))
    /\ boundaryWitness' = (boundaryWitness \/
        (Admitted /\ BuiltResults = ExpectedAll))
    /\ failedAfterSuccess' = (failedAfterSuccess \/ (acceptedWitness /\ ~Admitted))
    /\ UNCHANGED <<coverage, accountFilter, regionFilter, order, removed,
                    reordered, repeated, payloadCollision>>
Next == Run \/ RunAfterReorderOrRepeat \/ RemoveScopeCoverage \/ RestoreScopeCoverage
        \/ SelectAccountA \/ SelectDisjointFilters \/ SelectAll \/ ReorderInputs \/ RepeatIdentity
        \/ CollidePayload \/ RepairPayloadCollision
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ coverage \in [Scopes -> {"complete", "unknown"}]
    /\ accountFilter \in Accounts \cup {"all"}
    /\ regionFilter \in Regions \cup {"all"}
    /\ order \in Seq(ResourceIds)
    /\ 5 <= Len(order) /\ Len(order) <= 6
    /\ execution \in {"idle", "accepted", "rejected"}
    /\ results \in {EmptyResult} \cup {BuiltResults}
    /\ removed \in BOOLEAN
    /\ reordered \in BOOLEAN
    /\ repeated \in BOOLEAN
    /\ acceptedWitness \in BOOLEAN
    /\ adverseWitness \in BOOLEAN
    /\ boundaryWitness \in BOOLEAN
    /\ payloadCollision \in BOOLEAN
    /\ failedAfterSuccess \in BOOLEAN
NoFalseAdmission == execution = "accepted" => Admitted
NoStaleSuccessOnRejection == execution = "rejected" => results = EmptyResult
ExactSuccessfulRows == execution = "accepted" => results = BuiltResults
CompleteFixtureExact == execution = "accepted" /\ SelectedScopes = Scopes
    => results = ExpectedAll
NoCrossAccountMatch == execution = "accepted" =>
    \A row \in ProjectedRows : <<row.account, row.region, row.kind>> \in SelectedScopes
NoDuplicateAggregates == execution = "accepted" =>
    Cardinality(UniqueIdentities) = Cardinality(ProjectedRows)
        /\ (repeated /\ SelectedScopes = Scopes => BuiltResults = ExpectedAll)
EmptySelectionIsNotZero == SelectedScopes = {} => execution # "accepted"
ReorderRepeatAreStable == execution = "accepted" /\ (reordered \/ repeated)
    /\ SelectedScopes = Scopes => results = ExpectedAll
PayloadCollisionBlocksPublication == payloadCollision =>
    (execution # "accepted" /\ results = EmptyResult)
ReachedHappy == acceptedWitness /\ execution = "accepted" /\ results = ExpectedAll
    /\ SelectedScopes = Scopes /\ ~payloadCollision
ReachedDisjointFilters ==
    /\ execution = "rejected"
    /\ accountFilter = "111111111111"
    /\ regionFilter = "us-west-2"
    /\ SelectedScopes = {}
    /\ ~Admitted
    /\ results = EmptyResult
ReachedAdverse == adverseWitness /\ execution = "rejected" /\ results = EmptyResult /\ removed
ReachedBoundary == boundaryWitness /\ execution = "accepted" /\ (reordered \/ repeated)
    /\ results = ExpectedAll
ReachedPayloadCollision == payloadCollision /\ execution = "rejected" /\ results = EmptyResult
ReachedFailureAfterSuccess == failedAfterSuccess /\ execution = "rejected"
    /\ results = EmptyResult
ReachedRecovery == failedAfterSuccess /\ execution = "accepted" /\ results = ExpectedAll
    /\ ~removed /\ ~payloadCollision
NotReachedDisjointFilters == ~ReachedDisjointFilters
NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedBoundary == ~ReachedBoundary
NotReachedPayloadCollision == ~ReachedPayloadCollision
NotReachedFailureAfterSuccess == ~ReachedFailureAfterSuccess
NotReachedRecovery == ~ReachedRecovery
NotReachedAllThreeWitnesses == ~(acceptedWitness /\ adverseWitness /\ boundaryWitness)
====
