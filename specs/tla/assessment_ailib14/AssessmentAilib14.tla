---- MODULE AssessmentAilib14 ----
EXTENDS Integers, Sequences, FiniteSets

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
    "missing", NULL, FALSE, FALSE, "not_captured")
TPending == Topic("arn:aws:sns:us-west-2:222222222222:pending", AcctB, West,
    "unknown", NULL, FALSE, FALSE, "truncated")

BaselineRows == <<TOrders, TEventsFifo, TBOrdersFifo, TAudit, TPending>>
BoundaryRows == <<TAudit, TOrders, TPending, TEventsFifo, TBOrdersFifo, TEventsFifo>>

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
                 Sel(NoFilter, NoFilter, "count_by_account"),
                 Sel(NoFilter, NoFilter, "identifiers"),
                 Sel(AcctA, NoFilter, "count_by_account"),
                 Sel(AcctB, West, "identifiers"),
                 Sel(NoFilter, NoFilter, "count_by_account")>>

Calls == CASE Scenario = "happy" -> HappyCalls
            [] Scenario = "adverse" -> AdverseCalls
            [] OTHER -> HappyCalls
CallLimit == Len(Calls)
Rows == IF Scenario = "boundary" THEN BoundaryRows ELSE BaselineRows
Scopes == {<<t.account, t.region>> : t \in Rows}
FullCoverage == [s \in Scopes |-> CompleteCoverage]
AdverseCoverage == [s \in Scopes |-> IF s[1] = AcctA THEN UnknownCoverage ELSE CompleteCoverage]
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
    IN CASE sel.question = "identifiers" ->
            {<<t.account, t.region, t.id>> : t \in selected}
      [] sel.question = "count_by_account" ->
            [a \in {t.account : t \in selected} |->
                Cardinality({t \in selected : t.account = a})]
      [] sel.question = "count_by_region" ->
            [r \in {t.region : t \in selected} |->
                Cardinality({t \in selected : t.region = r})]
      [] sel.question = "by_state" ->
            [g \in {<<t.account, t.region, t.state>> : t \in selected /\ t.observed = TRUE} |->
                Cardinality({t \in selected : <<t.account, t.region, t.state>> = g})]
      [] sel.question = "missing_details" ->
            {<<t.account, t.region, t.id, t.reason>> : t \in selected /\ t.complete = FALSE}
      [] OTHER -> NULL

Result(coverage, sel) ==
    IF ~Admitted(coverage, sel)
    THEN [status |-> "rejected", question |-> sel.question, payload |-> NULL]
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
    /\ call = 2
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
    /\ Scenario = "adverse" /\ call \in 2..5 => coverage = AdverseCoverage
    /\ LET result == Result(coverage, Calls[call])
       IN /\ history' = Append(history, result)
          /\ publication' = IF result.status = "complete"
                            THEN Append(publication, result.question)
                            ELSE publication
          /\ IF call < CallLimit
             THEN /\ phase' = "ready"
                  /\ call' = call + 1
             ELSE /\ phase' = "done"
                  /\ call' = call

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
    /\ publication \in Seq(Questions)

CoverageAt(i) ==
    IF Scenario = "adverse" /\ i = 1 THEN FullCoverage
    ELSE IF Scenario = "adverse" /\ i \in 2..5 THEN AdverseCoverage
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
    /\ ~Admitted(AdverseCoverage, Sel(NoFilter, West, "identifiers"))
    /\ Admitted(AdverseCoverage, Sel(AcctB, West, "identifiers"))
    /\ ~Admitted(FullCoverage, Sel(AcctA, West, "identifiers"))

NoInventedZero ==
    /\ \A i \in 1..Len(history) : history[i].status = "rejected" => history[i].payload = NULL
    /\ \A i \in 1..Len(history) : history[i].status = "complete" => history[i].payload # NULL
    /\ \A i \in 1..Len(publication) : history[i].status = "complete"

NoCrossAccount ==
    /\ \A i \in 1..Len(history) :
        history[i].status = "complete" /\ Calls[i].account # NoFilter =>
            CASE history[i].question
              OF "identifiers", "missing_details" ->
                    \A e \in history[i].payload : e[1] = Calls[i].account
               [] "count_by_account" ->
                    \A a \in DOMAIN history[i].payload : a = Calls[i].account
               [] "by_state" ->
                    \A g \in DOMAIN history[i].payload : g[1] = Calls[i].account
               [] OTHER -> TRUE

DedupDeterminism ==
    /\ Cardinality({t \in BoundaryRows : TRUE}) = 5
    /\ Payload(FullCoverage, Sel(NoFilter, NoFilter, "count_by_account"), BoundaryRows) =
       Payload(FullCoverage, Sel(NoFilter, NoFilter, "count_by_account"), BaselineRows)
    /\ Payload(FullCoverage, Sel(NoFilter, NoFilter, "count_by_account"), BaselineRows) =
       [AcctA |-> 2, AcctB |-> 3]
    /\ Cardinality(Payload(FullCoverage, Sel(NoFilter, NoFilter, "identifiers"), BoundaryRows)) = 5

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
    /\ history[2].payload = [AcctA |-> 2, AcctB |-> 3]
    /\ history[3].payload = [East |-> 2, West |-> 3]
    /\ history[4].payload = [<<AcctA, East, "fifo">> |-> 1,
                             <<AcctA, East, "standard">> |-> 1,
                             <<AcctB, West, "fifo">> |-> 1]
    /\ history[5].payload = {<<AcctA, East, "arn:aws:sns:us-east-1:111111111111:events.fifo", "truncated">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:audit", "not_captured">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:orders.fifo", "decode_failed">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:pending", "truncated">>}

AdverseWitness ==
    /\ Scenario = "adverse"
    /\ phase = "done"
    /\ Len(history) = 6
    /\ history[1].status = "complete"
    /\ history[1].payload = [AcctA |-> 2]
    /\ history[2].status = "rejected"
    /\ history[3].status = "rejected"
    /\ history[4].status = "rejected"
    /\ history[5].status = "complete"
    /\ history[5].payload = {<<AcctB, West, "arn:aws:sns:us-west-2:222222222222:audit">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:orders.fifo">>,
                             <<AcctB, West, "arn:aws:sns:us-west-2:222222222222:pending">>}
    /\ history[6].status = "complete"
    /\ history[6].payload = [AcctA |-> 2, AcctB |-> 3]

BoundaryWitness ==
    /\ Scenario = "boundary"
    /\ phase = "done"
    /\ Len(history) = 5
    /\ \A i \in 1..5 : history[i] = Result(FullCoverage, Calls[i])
    /\ history[2].payload = [AcctA |-> 2, AcctB |-> 3]
    /\ Cardinality(history[1].payload) = 5

NotReachedHappy == ~HappyWitness
NotReachedAdverse == ~AdverseWitness
NotReachedBoundary == ~BoundaryWitness
====
