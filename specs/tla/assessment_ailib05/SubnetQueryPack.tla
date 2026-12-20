---- MODULE SubnetQueryPack ----
EXTENDS Naturals, Sequences, FiniteSets

Accounts == {"111111111111", "222222222222"}
Regions == {"us-east-1", "us-west-2"}
AccountA == "111111111111"
AccountB == "222222222222"
East == "us-east-1"
West == "us-west-2"
Subject == "subnets"
NativeKind == "aws::ec2::subnet"
CatalogKind == "AWS::EC2::Subnet"
PackNumber == 5
PackName == "ailib05"
QuestionSlugs == <<"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details">>
QuestionOrdinals == <<1, 2, 3, 4, 5>>
QuestionIds == <<51, 52, 53, 54, 55>>
ExpectedQuestionNames == <<"ailib05.identifiers", "ailib05.count_by_account",
                           "ailib05.count_by_region", "ailib05.by_state",
                           "ailib05.missing_details">>
QuestionId == [ordinal \in 1..5 |-> PackNumber * 10 + QuestionOrdinals[ordinal]]
Registration == [ordinal \in 1..5 |->
    [name |-> PackName \o "." \o QuestionSlugs[ordinal],
     id |-> PackNumber * 10 + QuestionOrdinals[ordinal]]]
ExpectedRegistration == [ordinal \in 1..5 |->
    [name |-> ExpectedQuestionNames[ordinal], id |-> QuestionIds[ordinal]]]
RegistrationIsExact == Subject = "subnets" /\ NativeKind = "aws::ec2::subnet"
    /\ CatalogKind = "AWS::EC2::Subnet" /\ PackNumber = 5
    /\ QuestionOrdinals = <<1, 2, 3, 4, 5>>
    /\ QuestionId = <<51, 52, 53, 54, 55>>
    /\ QuestionIds = <<51, 52, 53, 54, 55>>
    /\ ExpectedQuestionNames = <<"ailib05.identifiers", "ailib05.count_by_account",
                                "ailib05.count_by_region", "ailib05.by_state",
                                "ailib05.missing_details">>
    /\ Registration = ExpectedRegistration

ScopeA == <<AccountA, East>>
ScopeB == <<AccountB, West>>
ScopeAOtherRegion == <<AccountA, West>>
AllScopes == {ScopeA, ScopeB}
ResourceIds == {"a1", "a2", "b1", "b2"}
Resources == [id \in ResourceIds |->
    CASE id = "a1" -> [account |-> AccountA, region |-> East, kind |-> CatalogKind,
                        resource_id |-> "subnet-a1", state |-> "available",
                        state_observed |-> TRUE, details_complete |-> TRUE,
                        missing_reason |-> ""]
      [] id = "a2" -> [account |-> AccountA, region |-> East, kind |-> CatalogKind,
                        resource_id |-> "subnet-a2", state |-> "pending",
                        state_observed |-> TRUE, details_complete |-> FALSE,
                        missing_reason |-> "truncated"]
      [] id = "b1" -> [account |-> AccountB, region |-> West, kind |-> CatalogKind,
                        resource_id |-> "subnet-b1", state |-> "NULL",
                        state_observed |-> FALSE, details_complete |-> FALSE,
                        missing_reason |-> "decode_failed"]
      [] id = "b2" -> [account |-> AccountB, region |-> West, kind |-> CatalogKind,
                        resource_id |-> "subnet-b2", state |-> "NULL",
                        state_observed |-> TRUE, details_complete |-> TRUE,
                        missing_reason |-> ""]]
FixtureOrder == <<"a1", "a2", "b1", "b2">>
IdentityTuple(id) == <<Resources[id].account, Resources[id].region,
                      Resources[id].kind, Resources[id].resource_id>>
DistinctIds(order) == {order[i] : i \in 1..Len(order)}
IdentityCount(order) == Cardinality({IdentityTuple(id) : id \in DistinctIds(order)})
DuplicateFree(order) == IdentityCount(order) = Len(order)
StableInputOrder == <<"b2", "b1", "a2", "a1", "a1">>
IdentityPayloadConsistent == \A left \in ResourceIds : \A right \in ResourceIds :
    IdentityTuple(left) = IdentityTuple(right) => Resources[left] = Resources[right]
StableInputIsDuplicateOnly == ~DuplicateFree(StableInputOrder) /\
    Cardinality(DistinctIds(StableInputOrder)) = Cardinality(DistinctIds(FixtureOrder))
    /\ IdentityCount(StableInputOrder) = IdentityCount(FixtureOrder)
EmptyResults == [identifiers |-> {}, count_by_account |-> {}, count_by_region |-> {},
                 by_state |-> {}, missing_details |-> {}]
Identifiers(ids) == {<<Resources[id].account, Resources[id].region,
                        Resources[id].resource_id>> : id \in ids}
AccountCounts(ids) == UNION { {[account |-> account, resource_count |->
    Cardinality({id \in ids : Resources[id].account = account})]}
    : account \in ({Resources[id].account : id \in ids})}
RegionCounts(ids) == UNION { {[region |-> region, resource_count |->
    Cardinality({id \in ids : Resources[id].region = region})]}
    : region \in ({Resources[id].region : id \in ids})}
StateKeys(ids) == {<<Resources[id].account, Resources[id].region, Resources[id].state>>
    : id \in {i \in ids : Resources[i].state_observed}}
StateCounts(ids) == UNION { {[account_id |-> key[1], region |-> key[2], state |-> key[3],
    resource_count |-> Cardinality({id \in {i \in ids : Resources[i].state_observed}
        : <<Resources[id].account, Resources[id].region, Resources[id].state>> = key})]}
    : key \in StateKeys(ids)}
MissingDetails(ids) == {<<Resources[id].account, Resources[id].region,
                         Resources[id].resource_id, Resources[id].missing_reason>>
                        : id \in {i \in ids : ~Resources[i].details_complete}}
BuiltResults(order) == LET ids == DistinctIds(order) IN
    [identifiers |-> Identifiers(ids), count_by_account |-> AccountCounts(ids),
     count_by_region |-> RegionCounts(ids), by_state |-> StateCounts(ids),
     missing_details |-> MissingDetails(ids)]
ObservedAbsentAndMissingAreDistinct ==
    Resources["b2"].state_observed /\ Resources["b2"].details_complete
    /\ ~Resources["b1"].state_observed /\ ~Resources["b1"].details_complete
    /\ Resources["b2"].state = "NULL" /\ Resources["b1"].state = "NULL"
MissingSubnetExcludedFromStateCount ==
    Cardinality({id \in DistinctIds(FixtureOrder) :
        id = "b1" /\ Resources[id].state_observed}) = 0
    /\ Cardinality({id \in DistinctIds(FixtureOrder) :
        Resources[id].state_observed
        /\ <<Resources[id].account, Resources[id].region, Resources[id].state>>
            = <<AccountB, West, "NULL">>}) = 1

ExpectedResults == [identifiers |-> {
    <<AccountA, East, "subnet-a1">>, <<AccountA, East, "subnet-a2">>,
    <<AccountB, West, "subnet-b1">>, <<AccountB, West, "subnet-b2">>},
    count_by_account |-> {[account |-> AccountA, resource_count |-> 2],
                          [account |-> AccountB, resource_count |-> 2]},
    count_by_region |-> {[region |-> East, resource_count |-> 2],
                         [region |-> West, resource_count |-> 2]},
    by_state |-> {[account_id |-> AccountA, region |-> East,
                   state |-> "available", resource_count |-> 1],
                  [account_id |-> AccountA, region |-> East,
                   state |-> "pending", resource_count |-> 1],
                  [account_id |-> AccountB, region |-> West,
                   state |-> "NULL", resource_count |-> 1]},
    missing_details |-> {<<AccountA, East, "subnet-a2", "truncated">>,
                        <<AccountB, West, "subnet-b1", "decode_failed">>}]

VARIABLES completeScopes, inputOrder, execution, results, reordered, repeated,
          adverseSeen, happySeen, adverseRejectedSeen, stableInputsSeen
vars == <<completeScopes, inputOrder, execution, results, reordered, repeated,
          adverseSeen, happySeen, adverseRejectedSeen, stableInputsSeen>>
Init == /\ completeScopes = AllScopes
        /\ inputOrder = FixtureOrder
        /\ execution = "idle"
        /\ results = EmptyResults
        /\ reordered = FALSE /\ repeated = FALSE
        /\ adverseSeen = FALSE /\ happySeen = FALSE
        /\ adverseRejectedSeen = FALSE /\ stableInputsSeen = FALSE
Admitted == RegistrationIsExact /\ completeScopes = AllScopes
Run == /\ execution' = IF Admitted THEN "accepted" ELSE "rejected"
       /\ results' = IF Admitted THEN BuiltResults(inputOrder) ELSE EmptyResults
       /\ happySeen' = (happySeen \/ (Admitted /\ ~reordered /\ ~repeated
                                      /\ BuiltResults(inputOrder) = ExpectedResults))
       /\ adverseRejectedSeen' = (adverseRejectedSeen \/ (adverseSeen /\ ~Admitted))
       /\ stableInputsSeen' = (stableInputsSeen \/ (Admitted /\ reordered /\ repeated
                                        /\ BuiltResults(inputOrder) = ExpectedResults))
       /\ UNCHANGED <<completeScopes, inputOrder, reordered, repeated, adverseSeen>>
RemoveOneScope == /\ completeScopes = AllScopes
                   /\ completeScopes' = {ScopeB}
                   /\ adverseSeen' = TRUE
                   /\ execution' = "idle" /\ results' = EmptyResults
                   /\ UNCHANGED <<inputOrder, reordered, repeated, happySeen,
                                  adverseRejectedSeen, stableInputsSeen>>
ReorderInputs == /\ ~reordered /\ ~repeated
                 /\ inputOrder' = <<"b2", "b1", "a2", "a1">>
                 /\ reordered' = TRUE /\ execution' = "idle" /\ results' = EmptyResults
                 /\ UNCHANGED <<completeScopes, repeated, adverseSeen, happySeen,
                                adverseRejectedSeen, stableInputsSeen>>
RepeatIdentity == /\ ~repeated /\ reordered
                  /\ inputOrder' = Append(inputOrder, "a1")
                  /\ repeated' = TRUE /\ execution' = "idle" /\ results' = EmptyResults
                  /\ UNCHANGED <<completeScopes, reordered, adverseSeen, happySeen,
                                 adverseRejectedSeen, stableInputsSeen>>
Stutter == UNCHANGED vars
Next == Run \/ RemoveOneScope \/ ReorderInputs \/ RepeatIdentity \/ Stutter
Spec == Init /\ [][Next]_vars
TypeOK == /\ completeScopes \subseteq AllScopes
          /\ inputOrder \in {FixtureOrder, <<"b2", "b1", "a2", "a1">>, StableInputOrder}
          /\ execution \in {"idle", "accepted", "rejected"}
          /\ results \in {EmptyResults, BuiltResults(inputOrder), ExpectedResults}
          /\ reordered \in BOOLEAN /\ repeated \in BOOLEAN /\ adverseSeen \in BOOLEAN
          /\ happySeen \in BOOLEAN /\ adverseRejectedSeen \in BOOLEAN
          /\ stableInputsSeen \in BOOLEAN /\ RegistrationIsExact
          /\ StableInputIsDuplicateOnly
          /\ ObservedAbsentAndMissingAreDistinct
          /\ MissingSubnetExcludedFromStateCount
          /\ IdentityPayloadConsistent
NoFalseAdmission == execution = "accepted" => Admitted
NoStaleSuccessOnRejection == execution = "rejected" => results = EmptyResults
AcceptedResultIsComputed == execution = "accepted" => results = BuiltResults(inputOrder)
FullFixtureIsExact == execution = "accepted" => results = ExpectedResults
MissingScopeCannotInventZero == completeScopes # AllScopes => execution # "accepted"
NoDuplicateAggregateIdentities == execution = "accepted" =>
    IdentityCount(inputOrder) = Cardinality(DistinctIds(FixtureOrder))
DuplicateConsistentPayload == execution = "accepted" => IdentityPayloadConsistent
NoCrossAccountOrKind == execution = "accepted" =>
    \A id \in DistinctIds(inputOrder) :
        <<Resources[id].account, Resources[id].region>> \in completeScopes
            /\ Resources[id].kind = CatalogKind
StableOrderAndRepeat == execution = "accepted" /\ reordered /\ repeated
    => inputOrder = StableInputOrder /\ results = ExpectedResults
RegionSpecificCoverageRejected == completeScopes = {ScopeB} => execution # "accepted"
AllThreeWitnessesReachable == happySeen /\ adverseRejectedSeen /\ stableInputsSeen
ModelWitnessHappy == happySeen
ModelWitnessAdverse == adverseRejectedSeen
ModelWitnessStableInputs == stableInputsSeen
NotReachedHappy == ~ModelWitnessHappy
NotReachedAdverse == ~ModelWitnessAdverse
NotReachedStableInputs == ~ModelWitnessStableInputs
====