---- MODULE StackQuestionsAILIB20 ----
EXTENDS Naturals, FiniteSets, Sequences, TLC

\* ID-specific bounded model of the captured fixture in tests/ailib20.rs.
\* These are the actual account/region/resource/status values from that fixture.
Accounts == {"111111111111", "222222222222"}
Regions == {"us-east-1", "us-west-2"}
Kind == "aws::cloudformation::stack"
A1 == "arn:aws:cloudformation:us-east-1:111111111111:stack/stack-a1/1"
A2 == "arn:aws:cloudformation:us-east-1:111111111111:stack/stack-a2/1"
A3 == "arn:aws:cloudformation:us-west-2:111111111111:stack/stack-a3/1"
B1 == "arn:aws:cloudformation:us-east-1:222222222222:stack/stack-b1/1"
B2 == "arn:aws:cloudformation:us-west-2:222222222222:stack/stack-b2/1"
Scopes == {<<"111111111111", "us-east-1", Kind>>,
           <<"111111111111", "us-west-2", Kind>>,
           <<"222222222222", "us-east-1", Kind>>,
           <<"222222222222", "us-west-2", Kind>>}
Fixture == <<[account |-> "111111111111", region |-> "us-east-1", kind |-> Kind,
              id |-> A1, state |-> "CREATE_COMPLETE", observed |-> TRUE, detail |-> "complete"],
            [account |-> "111111111111", region |-> "us-east-1", kind |-> Kind,
              id |-> A2, state |-> "UPDATE_COMPLETE", observed |-> TRUE, detail |-> "truncated"],
            [account |-> "111111111111", region |-> "us-west-2", kind |-> Kind,
              id |-> A3, state |-> "NULL", observed |-> TRUE, detail |-> "complete"],
            [account |-> "222222222222", region |-> "us-east-1", kind |-> Kind,
              id |-> B1, state |-> "FUTURE_STATUS_9", observed |-> TRUE, detail |-> "decode_failed"],
            [account |-> "222222222222", region |-> "us-west-2", kind |-> Kind,
              id |-> B2, state |-> "DELETE_COMPLETE", observed |-> TRUE, detail |-> "complete"]>>

VARIABLES coverage, input, outcome, published, missingRejectedSeen,
          recoveryPending, recoverySeen, repeatSeen
vars == <<coverage, input, outcome, published, missingRejectedSeen,
          recoveryPending, recoverySeen, repeatSeen>>

FixtureRows == {Fixture[i] : i \in 1..Len(Fixture)}

Init ==
    /\ coverage = [scope \in Scopes |-> TRUE]
    /\ input = Fixture
    /\ outcome = "idle"
    /\ published = <<>>
    /\ missingRejectedSeen = FALSE
    /\ recoveryPending = FALSE
    /\ recoverySeen = FALSE
    /\ repeatSeen = FALSE

InputScopes == {<<input[i].account, input[i].region, input[i].kind>>
    : i \in 1..Len(input)}
Covered == InputScopes # {} /\ \A scope \in InputScopes : coverage[scope]
\* Keep the first occurrence of each identity; later repeats add no aggregate.
UniqueIndices == {i \in 1..Len(input) : \A j \in 1..Len(input) :
    j < i => input[j].id # input[i].id}
UniqueInput == {input[i] : i \in UniqueIndices}

IdentifierRows == {<<input[i].account, input[i].region, input[i].id>> : i \in UniqueIndices}
AccountRows == {[account_id |-> account, resource_count |-> Cardinality(
    {i \in UniqueIndices : input[i].account = account})] : account \in Accounts}
RegionRows == {[region |-> region, resource_count |-> Cardinality(
    {i \in UniqueIndices : input[i].region = region})] : region \in Regions}
StateKeys == UNION {IF i \in UniqueIndices /\ input[i].observed
    THEN {<<input[i].account, input[i].region, input[i].state>>} ELSE {}
    : i \in 1..Len(input)}
StateRows == {[account_id |-> key[1], region |-> key[2], state |-> key[3],
                resource_count |-> Cardinality({i \in UniqueIndices : input[i].observed /\
                    <<input[i].account, input[i].region, input[i].state>> = key})]
                : key \in StateKeys}
MissingRows == UNION {IF i \in UniqueIndices /\ input[i].detail # "complete"
    THEN {<<input[i].account, input[i].region, input[i].id, input[i].detail>>} ELSE {}
    : i \in 1..Len(input)}
Results == [identifiers |-> IdentifierRows, count_by_account |-> AccountRows,
           count_by_region |-> RegionRows, by_state |-> StateRows,
           missing_details |-> MissingRows]
Expected == [identifiers |-> {
    <<"111111111111", "us-east-1", A1>>, <<"111111111111", "us-east-1", A2>>,
    <<"111111111111", "us-west-2", A3>>, <<"222222222222", "us-east-1", B1>>,
    <<"222222222222", "us-west-2", B2>>},
    count_by_account |-> {[account_id |-> "111111111111", resource_count |-> 3],
                         [account_id |-> "222222222222", resource_count |-> 2]},
    count_by_region |-> {[region |-> "us-east-1", resource_count |-> 3],
                        [region |-> "us-west-2", resource_count |-> 2]},
    by_state |-> {
      [account_id |-> "111111111111", region |-> "us-east-1", state |-> "CREATE_COMPLETE", resource_count |-> 1],
      [account_id |-> "111111111111", region |-> "us-east-1", state |-> "UPDATE_COMPLETE", resource_count |-> 1],
      [account_id |-> "111111111111", region |-> "us-west-2", state |-> "NULL", resource_count |-> 1],
      [account_id |-> "222222222222", region |-> "us-east-1", state |-> "FUTURE_STATUS_9", resource_count |-> 1],
      [account_id |-> "222222222222", region |-> "us-west-2", state |-> "DELETE_COMPLETE", resource_count |-> 1]},
    missing_details |-> {<<"111111111111", "us-east-1", A2, "truncated">>,
                        <<"222222222222", "us-east-1", B1, "decode_failed">>}]

Run ==
    /\ outcome' = IF Covered THEN "accepted" ELSE "rejected"
    /\ published' = IF Covered THEN <<Results>> ELSE <<>>
    /\ missingRejectedSeen' = (missingRejectedSeen \/ ~Covered)
    /\ recoveryPending' = (recoveryPending /\ ~(Covered /\ Results = Expected))
    /\ recoverySeen' = (recoverySeen \/ (recoveryPending /\ Covered /\ Results = Expected))
    /\ repeatSeen' = (repeatSeen \/ (Len(input) = 6 /\ Covered /\ Results = Expected))
    /\ UNCHANGED <<coverage, input>>

RemoveAccountAScope ==
    /\ coverage[<<"111111111111", "us-west-2", Kind>>]
    /\ coverage' = [coverage EXCEPT ![<<"111111111111", "us-west-2", Kind>>] = FALSE]
    /\ outcome' = "idle"
    /\ published' = <<>>
    /\ UNCHANGED <<input, missingRejectedSeen, recoveryPending, recoverySeen, repeatSeen>>
Restore ==
    /\ coverage' = [scope \in Scopes |-> TRUE]
    /\ outcome' = "idle"
    /\ published' = <<>>
    /\ recoveryPending' = (recoveryPending \/ (outcome = "rejected"))
    /\ UNCHANGED <<input, missingRejectedSeen, recoverySeen, repeatSeen>>
Reorder ==
    /\ input' = <<input[5], input[4], input[3], input[2], input[1]>>
    /\ outcome' = "idle"
    /\ published' = <<>>
    /\ UNCHANGED <<coverage, missingRejectedSeen, recoveryPending, recoverySeen, repeatSeen>>
RepeatIdentity ==
    /\ Len(input) = 5
    /\ input' = Append(input, input[1])
    /\ outcome' = "idle"
    /\ published' = <<>>
    /\ UNCHANGED <<coverage, missingRejectedSeen, recoveryPending, recoverySeen, repeatSeen>>
Next == Run \/ RemoveAccountAScope \/ Restore \/ Reorder \/ RepeatIdentity
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ coverage \in [Scopes -> BOOLEAN]
    /\ input \in Seq(FixtureRows)
    /\ (Len(input) = 5 \/ Len(input) = 6)
    /\ outcome \in {"idle", "accepted", "rejected"}
    /\ published \in {<<>>, <<Results>>}
    /\ missingRejectedSeen \in BOOLEAN
    /\ recoveryPending \in BOOLEAN
    /\ recoverySeen \in BOOLEAN
    /\ repeatSeen \in BOOLEAN
NoFalseAdmission == outcome = "accepted" => Covered
NoStaleSuccessOnRejection == outcome = "rejected" => published = <<>>
ExactFullFixtureResults == outcome = "accepted" /\ Len(input) = 5 /\ Covered => published = <<Expected>>
MissingScopeRejected == ~coverage[<<"111111111111", "us-west-2", Kind>>] => outcome # "accepted"
NoCrossAccountRows == outcome = "accepted" =>
    \A row \in UniqueInput : row.account \in Accounts /\ row.kind = Kind
NoDuplicateIdentityAggregates == outcome = "accepted" =>
    Cardinality({row.id : row \in UniqueInput}) = Cardinality(UniqueInput)
StableRepeatAndOrder == outcome = "accepted" /\ (Len(input) = 6 \/ input # Fixture) =>
    Results = Expected

AllScenariosReached == missingRejectedSeen /\ recoverySeen /\ repeatSeen
NotReachedAllScenarios == ~AllScenariosReached
NotReachedMissingScope == ~missingRejectedSeen
====
