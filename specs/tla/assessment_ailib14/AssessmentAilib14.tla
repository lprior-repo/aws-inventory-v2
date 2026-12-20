---- MODULE AssessmentAilib14 ----
EXTENDS Integers, Sequences, FiniteSets
NoPayload == 0

CONSTANT Scenario
Scenarios == {"happy", "adverse", "boundary"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-ailib14"
Kind == "AWS::SNS::Topic"
AcctA == "111111111111"
AcctB == "222222222222"
East == "us-east-1"
West == "us-west-2"
Questions == {"identifiers", "count_by_account", "count_by_region", "by_state", "missing_details"}
NoFilter == ""
CompleteCoverage == "complete"
UnknownCoverage == "unknown-missing"

Topic(id, account, region, fifo, state, observed, complete, reason) ==
    [id |-> id, account |-> account, region |-> region, fifo |-> fifo,
     state |-> state, observed |-> observed, complete |-> complete, reason |-> reason]

TOrders == Topic("arn:aws:sns:us-east-1:111111111111:orders", AcctA, East,
    "FALSE", "standard", TRUE, TRUE, "none")
TEventsFifo == Topic("arn:aws:sns:us-east-1:111111111111:events.fifo", AcctA, East,
    "true", "fifo", TRUE, FALSE, "truncated")
TBOrdersFifo == Topic("arn:aws:sns:us-west-2:222222222222:orders.fifo", AcctB, West,
    "true", "fifo", TRUE, FALSE, "decode_failed")
TAudit == Topic("arn:aws:sns:us-west-2:222222222222:audit", AcctB, West,
    "missing", NoPayload, FALSE, FALSE, "not_captured")
TPending == Topic("arn:aws:sns:us-west-2:222222222222:pending", AcctB, West,
    "unknown", NoPayload, FALSE, FALSE, "truncated")

BaselineRows == {TOrders, TEventsFifo, TBOrdersFifo, TAudit, TPending}
BoundaryInput == <<TAudit, TOrders, TPending, TEventsFifo, TBOrdersFifo, TEventsFifo>>
BoundaryRows == {BoundaryInput[i] : i \in DOMAIN BoundaryInput}

Sel(account, region, question) ==
    [account |-> account, region |-> region, question |-> question]
AllSels == {Sel(a, r, q) : a \in {NoFilter, AcctA, AcctB},
                               r \in {NoFilter, East, West},
                               q \in Questions}

HappyCalls == <<Sel(NoFilter, NoFilter, "identifiers"),
               Sel(NoFilter, NoFilter, "count_by_account"),
               Sel(NoFilter, NoFilter, "count_by_region"),
               Sel(NoFilter, NoFilter, "by_state"),
               Sel(NoFilter, NoFilter, "missing_details")>>
AdverseCalls == <<Sel(AcctA, NoFilter, "count_by_account"),
                 Sel(AcctA, NoFilter, "count_by_account"),
                 Sel(NoFilter, NoFilter, "identifiers"),
                 Sel(AcctA, NoFilter, "count_by_account"),
                 Sel(AcctB, West, "identifiers"),
                 Sel(NoFilter, NoFilter, "count_by_account")>>

Calls == CASE Scenario = "happy" -> HappyCalls
            [] Scenario = "adverse" -> AdverseCalls
            [] OTHER -> HappyCalls
CallLimit == Len(Calls)
Rows == IF Scenario = "boundary" THEN BoundaryRows ELSE BaselineRows
Scopes == {<<t.account, t.region>> : t \in BaselineRows}
FullCoverage == [s \in Scopes |-> CompleteCoverage]
AdverseCoverage == [s \in Scopes |-> IF s[1] = "111111111111" THEN UnknownCoverage ELSE CompleteCoverage]
Coverages == {FullCoverage, AdverseCoverage}

MatchingScopes(coverage, sel) ==
    {s \in Scopes :
        (sel.account = NoFilter \/ s[1] = sel.account) /\
        (sel.region = NoFilter \/ s[2] = sel.region)}

Admitted(coverage, sel) ==
    LET matching == MatchingScopes(coverage, sel)
    IN matching # {} /\ \A s \in matching : coverage[s] = CompleteCoverage

Projected(coverage) == {t \in Rows : coverage[<<t.account, t.region>>] = CompleteCoverage}

Selected(coverage, sel) ==
    {t \in Projected(coverage) :
        (sel.account = NoFilter \/ t.account = sel.account) /\
        (sel.region = NoFilter \/ t.region = sel.region)}

Payload(coverage, sel, rows) ==
    LET selected == {t \in rows : coverage[<<t.account, t.region>>] = CompleteCoverage /\
                                (sel.account = NoFilter \/ t.account = sel.account) /\
                                (sel.region = NoFilter \/ t.region = sel.region)}
        observed == {u \in selected : u.observed}
        incomplete == {v \in selected : v.complete = FALSE}
    IN CASE sel.question = "identifiers" ->
            {<<t.account, t.region, t.id>> : t \in selected}
      [] sel.question = "count_by_account" ->
            [a \in {u.account : u \in selected} |->
                Cardinality({s \in selected : s.account = a})]
      [] sel.question = "count_by_region" ->
            [r \in {u.region : u \in selected} |->
                Cardinality({t \in selected : t.region = r})]
      [] sel.question = "by_state" ->
            [g \in {<<u.account, u.region, u.state>> : u \in observed} |->
                Cardinality({s \in observed : <<s.account, s.region, s.state>> = g})]
      [] sel.question = "missing_details" ->
            {<<v.account, v.region, v.id, v.reason>> : v \in incomplete}
      [] OTHER -> NoPayload

Result(coverage, sel) ==
    IF ~Admitted(coverage, sel)
    THEN [status |-> "rejected", question |-> sel.question, payload |-> NoPayload]
    ELSE [status |-> "complete", question |-> sel.question,
          payload |-> Payload(coverage, sel, Rows)]

ResultDomain == {Result(c, s) : c \in Coverages, s \in AllSels}

VARIABLES phase, call, coverage, history, publication
vars == <<phase, call, coverage, history, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ coverage = FullCoverage
    /\ history = <<>>
    /\ publication = <<>>

WithdrawCoverage ==
    /\ Scenario = "adverse"
    /\ phase = "ready"
    /\ call = 3
    /\ coverage = FullCoverage
    /\ coverage' = AdverseCoverage
    /\ UNCHANGED <<phase, call, history, publication>>

RecoverCoverage ==
    /\ Scenario = "adverse"
    /\ phase = "ready"
    /\ call = 6
    /\ coverage = AdverseCoverage
    /\ coverage' = FullCoverage
    /\ UNCHANGED <<phase, call, history, publication>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ Scenario = "adverse" /\ call = 6 => coverage = FullCoverage
    /\ Scenario = "adverse" /\ call \in 3..5 => coverage = AdverseCoverage
    /\ LET result == Result(coverage, Calls[call])
       IN /\ history' = Append(history, result)
          /\ publication' = IF result.status = "complete"
                            THEN Append(publication, result)
                            ELSE publication
          /\ IF call < CallLimit
             THEN /\ phase' = "ready"
                  /\ call' = call + 1
             ELSE /\ phase' = "done"
                  /\ call' = call
          /\ UNCHANGED coverage

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ WithdrawCoverage \/ RecoverCoverage \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ coverage \in Coverages
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in Seq(ResultDomain)

CoverageAt(i) ==
    IF Scenario = "adverse" /\ i \in 1..2 THEN FullCoverage
    ELSE IF Scenario = "adverse" /\ i \in 3..5 THEN AdverseCoverage
    ELSE FullCoverage

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(CoverageAt(i), Calls[i])
    /\ (phase = "ready" /\ call = 1 => history = <<>>)

AdmissionExact ==
    /\ Admitted(FullCoverage, Sel(AcctA, NoFilter, "count_by_account"))
    /\ Admitted(FullCoverage, Sel(NoFilter, NoFilter, "count_by_account"))
    /\ ~Admitted(AdverseCoverage, Sel(AcctA, NoFilter, "count_by_account"))
    /\ ~Admitted(AdverseCoverage, Sel(NoFilter, NoFilter, "count_by_account"))
    /\ Admitted(AdverseCoverage, Sel(NoFilter, West, "identifiers"))
    /\ Admitted(AdverseCoverage, Sel(AcctB, West, "identifiers"))
    /\ ~Admitted(FullCoverage, Sel(AcctA, West, "identifiers"))

NoInventedZero ==
    /\ \A i \in 1..Len(history) : history[i].status = "rejected" => history[i].payload = NoPayload
    /\ \A i \in 1..Len(publication) : publication[i].status = "complete"

NoStalePublication ==
    publication = SelectSeq(history, LAMBDA result: result.status = "complete")

NoCrossAccount ==
    /\ \A i \in 1..Len(history) :
        history[i].status = "complete" /\ Calls[i].account # NoFilter =>
        IF history[i].question \in {"identifiers", "missing_details"}
        THEN \A e \in history[i].payload : e[1] = Calls[i].account
        ELSE IF history[i].question = "count_by_account"
        THEN \A a \in DOMAIN history[i].payload : a = Calls[i].account
        ELSE IF history[i].question = "by_state"
        THEN \A g \in DOMAIN history[i].payload : g[1] = Calls[i].account
        ELSE TRUE

DedupCardinality == Cardinality(BoundaryRows) = 5
DedupCountPermutation ==
    Payload(FullCoverage, Sel(NoFilter, NoFilter, "count_by_account"), BoundaryRows) =
    Payload(FullCoverage, Sel(NoFilter, NoFilter, "count_by_account"), BaselineRows)
ExpectedAccountCounts == [a \in {AcctA, AcctB} |-> IF a = AcctA THEN 2 ELSE 3]
DedupCountExpected ==
    Payload(FullCoverage, Sel(NoFilter, NoFilter, "count_by_account"), BaselineRows) =
    ExpectedAccountCounts
DedupIdentifiers ==
    Cardinality(Payload(FullCoverage, Sel(NoFilter, NoFilter, "identifiers"), BoundaryRows)) = 5
DedupDeterminism ==
    /\ DedupCardinality
    /\ DedupCountPermutation
    /\ DedupCountExpected
    /\ DedupIdentifiers

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 5
    /\ \A i \in 1..5 : history[i].status = "complete"
    /\ history[1].payload = {<<AcctA, East, "arn:aws:sns:us-east-1:111111111111:events.fifo">>,
                             <<AcctA, East, "arn:aws:sns:us-east-1:111111111111:orders">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:audit">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:orders.fifo">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:pending">>}
    /\ history[2].payload = ExpectedAccountCounts
    /\ history[3].payload = [r \in {East, West} |-> IF r = East THEN 2 ELSE 3]
    /\ Cardinality(DOMAIN history[4].payload) = 3
    /\ history[4].payload[<<AcctA, East, "fifo">>] = 1
    /\ history[4].payload[<<AcctA, East, "standard">>] = 1
    /\ history[4].payload[<<AcctB, West, "fifo">>] = 1
    /\ history[5].payload = {<<AcctA, East, "arn:aws:sns:us-east-1:111111111111:events.fifo", "truncated">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:audit", "not_captured">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:orders.fifo", "decode_failed">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:pending", "truncated">>}

AdverseWitness ==
    /\ Scenario = "adverse"
    /\ phase = "done"
    /\ Len(history) = 6
    /\ history[1].status = "complete"
    /\ history[1].payload = [a \in {AcctA} |-> 2]
    /\ history[2].status = "complete"
    /\ history[2].payload = [a \in {AcctA} |-> 2]
    /\ history[3].status = "rejected"
    /\ history[3].payload = NoPayload
    /\ history[4].status = "rejected"
    /\ history[4].payload = NoPayload
    /\ history[5].status = "complete"
    /\ history[5].payload = {<<AcctB, West, "arn:aws:sns:us-west-2:222222222222:audit">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:orders.fifo">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:pending">>}
    /\ history[6].status = "complete"
    /\ history[6].payload = ExpectedAccountCounts
    /\ publication = SelectSeq(history, LAMBDA result: result.status = "complete")
    /\ history[6].question = "count_by_account"
    /\ history[6].payload # history[1].payload
    /\ Len(publication) = 4

BoundaryWitness ==
    /\ Scenario = "boundary"
    /\ phase = "done"
    /\ Len(history) = 5
    /\ \A i \in 1..5 : history[i] = Result(FullCoverage, Calls[i])
    /\ history[2].payload = ExpectedAccountCounts
    /\ Cardinality(history[1].payload) = 5
    /\ history[4].payload =
         [g \in {<<u.account, u.region, u.state>> :
                   u \in {w \in Projected(FullCoverage) : w.observed}} |->
            Cardinality({s \in {w \in Projected(FullCoverage) : w.observed} :
                          <<s.account, s.region, s.state>> = g})]
    /\ Cardinality(DOMAIN history[4].payload) = 3

NotReachedHappy == ~HappyWitness
NotReachedAdverse == ~AdverseWitness
NotReachedBoundary == ~BoundaryWitness
====
