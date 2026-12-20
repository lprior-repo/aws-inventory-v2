---- MODULE AssessmentAilib06 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-ailib06"
CatalogKind == "AWS::EC2::EIP"

AccountA == "111111111111"
AccountB == "222222222222"
East == "us-east-1"
West == "us-west-2"

Questions == {"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details"}
Scopes == {<<"", "">>,
           <<AccountA, "">>,
           <<AccountA, East>>,
           <<AccountB, "">>,
           <<AccountB, West>>}

Row(acct, reg, id, assoc, inst, eni, detail) ==
    [account |-> acct,
     region |-> reg,
     resource_id |-> id,
     association_id |-> assoc,
     instance_id |-> inst,
     network_interface_id |-> eni,
     detail |-> detail]

RowA1 == Row(AccountA, East, "198.51.100.10", "eipassoc-a1", "i-a1", "", "complete")
RowA2 == Row(AccountA, East, "198.51.100.11", "", "", "", "complete")
RowA3 == Row(AccountA, West, "198.51.100.12", "eipassoc-a2", "i-a2", "", "truncated")
RowB1 == Row(AccountB, West, "198.51.100.20", "eipassoc-b1", "", "eni-b1", "complete")
RowB2 == Row(AccountB, West, "198.51.100.21", "", "", "", "complete")
RowB3 == Row(AccountB, West, "198.51.100.22", "", "", "", "decode_failed")

CanonicalRows == <<RowA1, RowA2, RowA3, RowB1, RowB2, RowB3>>
PermutedRows == <<RowB2, RowA1, RowB3, RowA2, RowB1, RowA3>>
EdgeRows == Append(PermutedRows, RowA1)

AllScopes == {<<AccountA, East>>, <<AccountA, West>>, <<AccountB, West>>}

ScopeComplete(scope, scenario) ==
    ~(scenario = "failure" /\ scope = <<AccountA, West>>)

RequiredScopes(sel) ==
    IF sel = <<"", "">>
    THEN AllScopes
    ELSE {scope \in AllScopes :
            scope[1] = sel[1] /\ (sel[2] = "" \/ scope[2] = sel[2])}

AllRequiredComplete(sel, scenario) ==
    \A scope \in RequiredScopes(sel) : ScopeComplete(scope, scenario)

HasEvidence(row) ==
    row.association_id # "" \/ row.instance_id # "" \/ row.network_interface_id # ""

StateOf(row) ==
    IF HasEvidence(row)
    THEN "associated"
    ELSE IF row.detail = "complete"
         THEN "unassociated"
         ELSE "unobserved"

Scoped(row, sel) ==
    (sel[1] = "" \/ row.account = sel[1]) /\ (sel[2] = "" \/ row.region = sel[2])

IdRow(row) ==
    [account_id |-> row.account,
     region |-> row.region,
     resource_id |-> row.resource_id]

IdentExpected(sel) ==
    CASE sel = <<"", "">> ->
        <<IdRow(RowA1), IdRow(RowA2), IdRow(RowA3), IdRow(RowB1), IdRow(RowB2), IdRow(RowB3)>>
  [] sel = <<AccountA, East>> -> <<IdRow(RowA1), IdRow(RowA2)>>
  [] sel = <<AccountA, "">> -> <<IdRow(RowA1), IdRow(RowA2), IdRow(RowA3)>>
  [] sel = <<AccountB, "">> -> <<IdRow(RowB1), IdRow(RowB2), IdRow(RowB3)>>
  [] sel = <<AccountB, West>> -> <<IdRow(RowB1), IdRow(RowB2), IdRow(RowB3)>>

CountAccount(acct, n) == [account_id |-> acct, resource_count |-> n]

CountExpected(sel) ==
    CASE sel = <<"", "">> -> <<CountAccount(AccountA, 3), CountAccount(AccountB, 3)>>
  [] sel = <<AccountA, "">> -> <<CountAccount(AccountA, 3)>>
  [] sel = <<AccountA, East>> -> <<CountAccount(AccountA, 2)>>
  [] sel = <<AccountB, "">> -> <<CountAccount(AccountB, 3)>>
  [] sel = <<AccountB, West>> -> <<CountAccount(AccountB, 3)>>

CountRegion(reg, n) == [region |-> reg, resource_count |-> n]

RegionExpected(sel) ==
    CASE sel = <<"", "">> -> <<CountRegion(East, 2), CountRegion(West, 4)>>
  [] sel = <<AccountA, "">> -> <<CountRegion(East, 2), CountRegion(West, 1)>>
  [] sel = <<AccountA, East>> -> <<CountRegion(East, 2)>>
  [] sel = <<AccountB, "">> -> <<CountRegion(West, 3)>>
  [] sel = <<AccountB, West>> -> <<CountRegion(West, 3)>>

StateGroup(acct, reg, state, n) ==
    [account_id |-> acct,
     region |-> reg,
     state |-> state,
     resource_count |-> n]

StateExpected(sel) ==
    CASE sel = <<"", "">> ->
        <<StateGroup(AccountA, East, "associated", 1),
          StateGroup(AccountA, East, "unassociated", 1),
          StateGroup(AccountA, West, "associated", 1),
          StateGroup(AccountB, West, "associated", 1),
          StateGroup(AccountB, West, "unassociated", 1)>>
  [] sel = <<AccountA, "">> ->
        <<StateGroup(AccountA, East, "associated", 1),
          StateGroup(AccountA, East, "unassociated", 1),
          StateGroup(AccountA, West, "associated", 1)>>
  [] sel = <<AccountA, East>> ->
        <<StateGroup(AccountA, East, "associated", 1),
          StateGroup(AccountA, East, "unassociated", 1)>>
  [] sel = <<AccountB, "">> ->
        <<StateGroup(AccountB, West, "associated", 1),
          StateGroup(AccountB, West, "unassociated", 1)>>
  [] sel = <<AccountB, West>> ->
        <<StateGroup(AccountB, West, "associated", 1),
          StateGroup(AccountB, West, "unassociated", 1)>>

MissingDetail(acct, reg, id, reason) ==
    [account_id |-> acct,
     region |-> reg,
     resource_id |-> id,
     detail_missing_reason |-> reason]

MissingExpected(sel) ==
    CASE sel = <<"", "">> ->
        <<MissingDetail(AccountA, West, "198.51.100.12", "truncated"),
          MissingDetail(AccountB, West, "198.51.100.22", "decode_failed")>>
  [] sel = <<AccountA, "">> ->
        <<MissingDetail(AccountA, West, "198.51.100.12", "truncated")>>
  [] sel = <<AccountA, East>> -> <<>>
  [] sel = <<AccountB, "">> ->
        <<MissingDetail(AccountB, West, "198.51.100.22", "decode_failed")>>
  [] sel = <<AccountB, West>> ->
        <<MissingDetail(AccountB, West, "198.51.100.22", "decode_failed")>>

Identity(row) == <<row.account, row.region, row.resource_id>>

UniqueRows(input_rows) == {input_rows[i] : i \in 1..Len(input_rows)}

SelectedRows(sel, input_rows) ==
    {row \in UniqueRows(input_rows) : Scoped(row, sel)}

InputRows(scenario) == IF scenario = "edge" THEN EdgeRows ELSE CanonicalRows

ResultRows(question, sel, input_rows) ==
    LET selected == SelectedRows(sel, input_rows)
        accounts == {row.account : row \in selected}
        regions == {row.region : row \in selected}
        state_keys == {<<row.account, row.region, StateOf(row)>> :
            row \in {candidate \in selected : StateOf(candidate) # "unobserved"}}
    IN CASE question = "identifiers" ->
            {IdRow(row) : row \in selected}
     [] question = "count_by_account" ->
            {CountAccount(acct, Cardinality({Identity(row) :
                row \in {candidate \in selected : candidate.account = acct}})) : acct \in accounts}
     [] question = "count_by_region" ->
            {CountRegion(reg, Cardinality({Identity(row) :
                row \in {candidate \in selected : candidate.region = reg}})) : reg \in regions}
     [] question = "by_state" ->
            {StateGroup(key[1], key[2], key[3], Cardinality({Identity(row) :
                row \in {candidate \in selected :
                    candidate.account = key[1] /\ candidate.region = key[2]
                        /\ StateOf(candidate) = key[3]}})) : key \in state_keys}
     [] question = "missing_details" ->
            {MissingDetail(row.account, row.region, row.resource_id, row.detail) :
                row \in {candidate \in selected : candidate.detail # "complete"}}

SequenceSet(sequence) == {sequence[i] : i \in 1..Len(sequence)}

ExpectedRows(question, sel) ==
    CASE question = "identifiers" -> IdentExpected(sel)
    [] question = "count_by_account" -> CountExpected(sel)
    [] question = "count_by_region" -> RegionExpected(sel)
    [] question = "by_state" -> StateExpected(sel)
    [] question = "missing_details" -> MissingExpected(sel)

RunResult(question, sel, scenario) ==
    IF AllRequiredComplete(sel, scenario)
    THEN [status |-> "exact",
          question |-> question,
          scope |-> sel,
          rows |-> ResultRows(question, sel, InputRows(scenario))]
    ELSE [status |-> "rejected",
          question |-> question,
          scope |-> sel,
          rows |-> <<>>]

NoResult ==
    [status |-> "none", question |-> "", scope |-> <<"", "">>, rows |-> <<>>]

Full == <<"", "">>

Calls ==
    CASE Scenario = "happy" ->
        <<RunResult("identifiers", Full, "happy"),
          RunResult("count_by_account", Full, "happy"),
          RunResult("count_by_region", Full, "happy"),
          RunResult("by_state", Full, "happy"),
          RunResult("missing_details", Full, "happy")>>
  [] Scenario = "failure" ->
        <<RunResult("count_by_account", Full, "happy"),
          RunResult("identifiers", Full, "failure"),
          RunResult("count_by_account", Full, "failure"),
          RunResult("count_by_region", Full, "failure"),
          RunResult("by_state", Full, "failure"),
          RunResult("missing_details", Full, "failure"),
          RunResult("count_by_account", <<AccountB, "">>, "failure"),
          RunResult("identifiers", <<AccountA, East>>, "failure"),
          RunResult("count_by_region", <<AccountA, East>>, "failure"),
          RunResult("identifiers", <<AccountA, East>>, "failure"),
          RunResult("identifiers", <<AccountB, West>>, "failure"),
          RunResult("identifiers", Full, "happy"),
          RunResult("count_by_account", Full, "happy"),
          RunResult("count_by_region", Full, "happy"),
          RunResult("by_state", Full, "happy"),
          RunResult("missing_details", Full, "happy")>>
  [] Scenario = "edge" ->
        <<RunResult("identifiers", Full, "happy"),
          RunResult("count_by_account", Full, "happy"),
          RunResult("count_by_region", Full, "happy"),
          RunResult("by_state", Full, "happy"),
          RunResult("missing_details", Full, "happy"),
          RunResult("identifiers", Full, "edge"),
          RunResult("count_by_account", Full, "edge"),
          RunResult("count_by_region", Full, "edge"),
          RunResult("by_state", Full, "edge"),
          RunResult("missing_details", Full, "edge")>>

CallLimit == Len(Calls)

ResultDomain == {NoResult} \cup {Calls[i] : i \in 1..CallLimit}

VARIABLES phase, call, public_result, consumer_result, history
vars == <<phase, call, public_result, consumer_result, history>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Calls[call] IN
       /\ public_result' = result
       /\ consumer_result' = result
       /\ history' = Append(history, result)
       /\ IF call < CallLimit
          THEN /\ phase' = "ready"
               /\ call' = call + 1
          ELSE /\ phase' = "done"
               /\ call' = call

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Calls[i]

RejectedNeverZero ==
    \A i \in 1..Len(history) :
        history[i].status = "rejected" => history[i].rows = <<>>

ExactRowsMatchSpec ==
    \A i \in 1..Len(history) :
        history[i].status = "exact" =>
            history[i].rows = SequenceSet(ExpectedRows(history[i].question, history[i].scope))

Acct(row) == IF "account_id" \in DOMAIN row THEN row.account_id ELSE ""
RegionOf(row) == IF "region" \in DOMAIN row THEN row.region ELSE ""

RowInScope(row, sel) ==
    /\ ("account_id" \notin DOMAIN row \/ sel[1] = "" \/ Acct(row) = sel[1])
    /\ ("region" \notin DOMAIN row \/ sel[2] = "" \/ RegionOf(row) = sel[2])

RowsMatchScope(rows, sel) ==
    \A row \in rows : RowInScope(row, sel)

NoCrossAccountMatch ==
    \A i \in 1..Len(history) :
        history[i].status = "exact" =>
            RowsMatchScope(history[i].rows, history[i].scope)

FailureAdverseGating ==
    (Scenario = "failure" /\ phase = "done") =>
        /\ history[1].status = "exact"
        /\ history[1].scope = Full
        /\ \A i \in 2..6 :
             /\ history[i].status = "rejected"
             /\ history[i].scope = Full
             /\ history[i].rows = <<>>
        /\ \A i \in 7..11 : history[i].status = "exact"
        /\ \A i \in 12..16 :
             /\ history[i].status = "exact"
             /\ history[i].scope = Full
        /\         history[12] = RunResult("identifiers", Full, "happy")
        /\ Cardinality(history[12].rows) = 6

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => public_result = history[Len(history)])

EdgeRepeatDeterminism ==
    (Scenario = "edge" /\ phase = "done") =>
        /\ \A j \in 1..5 : history[j + 5] = history[j]
        /\ Cardinality({EdgeRows[j] : j \in 1..Len(EdgeRows)}) = 6
        /\ Len(EdgeRows) = 7

NoInventedZeroOnMissingScope ==
    (Scenario = "failure" /\ phase = "done") =>
        /\ public_result.status = "exact"
        /\ public_result.rows # {}
        /\ \A i \in 2..6 : history[i].status = "rejected"
        /\ \A i \in 2..6 : history[i].rows = <<>>

NotReachedHappy == ~(Scenario = "happy" /\ phase = "done")
NotReachedFailure == ~(Scenario = "failure" /\ phase = "done")
NotReachedEdge == ~(Scenario = "edge" /\ phase = "done")

=============================================================================