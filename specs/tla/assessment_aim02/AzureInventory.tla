---- MODULE AzureInventory ----
EXTENDS Naturals, Sequences, FiniteSets

Scopes == {"S1", "S2", "InvalidSelection"}
ValidScopes == {"S1", "S2"}
Unselected == {"S3"}
Pages == {"P1", "P2"}
Tokens == {"none", "t1", "t2", "empty", "long"}
Rows == {"a", "b", "c"}
Outcomes == {"Unobserved", "Open", "Complete", "Partial", "Failed", "Inaccessible"}
Errors == {"InvalidSelection", "ScopeMismatch", "TokenEmpty", "TokenTooLong", "TokenCycle", "RowShape", "MissingResponse", "ResponseTooLarge", "HttpStatus"}
Phases == {"reading", "done"}
SeqToSet(sequence) == {sequence[index] : index \in 1..Len(sequence)}

Page(scope, page, token, rows, scopeMatches, rowsValid, status, withinLimit) ==
    [op |-> "page", scope |-> scope, page |-> page, token |-> token, rows |-> rows,
     scopeMatches |-> scopeMatches, rowsValid |-> rowsValid, status |-> status,
     withinLimit |-> withinLimit]
Missing(scope) == [op |-> "missing", scope |-> scope]
Mismatch(scope) == [op |-> "mismatch", scope |-> scope]
Scenario(name, events) == [name |-> name, events |-> events]

Scenarios == {
    Scenario("happy", <<
        Page("S1", "P1", "t1", <<"a", "b">>, TRUE, TRUE, 200, TRUE),
        Page("S1", "P2", "none", <<"b", "c">>, TRUE, TRUE, 200, TRUE)
    >>),
    Scenario("empty-scope", <<Page("S2", "P1", "none", <<>>, TRUE, TRUE, 200, TRUE)>>),
    Scenario("denied", <<Page("S1", "P1", "none", <<>>, TRUE, TRUE, 403, TRUE)>>),
    Scenario("http-status", <<Page("S1", "P1", "none", <<>>, TRUE, TRUE, 404, TRUE)>>),
    Scenario("response-too-large", <<Page("S1", "P1", "none", <<>>, TRUE, TRUE, 200, FALSE)>>),
    Scenario("token-empty", <<Page("S1", "P1", "empty", <<>>, TRUE, TRUE, 200, TRUE)>>),
    Scenario("token-too-long", <<Page("S1", "P1", "long", <<>>, TRUE, TRUE, 200, TRUE)>>),
    Scenario("token-cycle", <<
        Page("S1", "P1", "t1", <<"a">>, TRUE, TRUE, 200, TRUE),
        Page("S1", "P2", "t1", <<"b">>, TRUE, TRUE, 200, TRUE)
    >>),
    Scenario("scope-mismatch", <<Page("S1", "P1", "none", <<>>, FALSE, TRUE, 200, TRUE)>>),
    Scenario("row-shape", <<Page("S1", "P1", "none", <<>>, TRUE, FALSE, 200, TRUE)>>),
    Scenario("missing-response", <<Missing("S1")>>),
    Scenario("unselected-scope", <<Mismatch("S3")>>),
    Scenario("exhausted-token", <<Page("S1", "P1", "t1", <<"a">>, TRUE, TRUE, 200, TRUE)>>),
    Scenario("page-bound", <<
        Page("S1", "P1", "t1", <<"a">>, TRUE, TRUE, 200, TRUE),
        Page("S1", "P2", "t2", <<"b">>, TRUE, TRUE, 200, TRUE)
    >>),
    Scenario("edge", <<Page("S1", "P1", "none", <<"a">>, TRUE, TRUE, 200, TRUE)>>),
    Scenario("recovery", <<
        Page("S1", "P1", "none", <<"a">>, TRUE, TRUE, 200, TRUE),
        Page("S2", "P1", "none", <<>>, TRUE, TRUE, 200, TRUE)
    >>),
    Scenario("final-page-discards-later", <<
        Page("S1", "P1", "none", <<"a">>, TRUE, TRUE, 200, TRUE),
        Page("S1", "P2", "long", <<"b">>, TRUE, TRUE, 200, TRUE)
    >>)
}

VARIABLES scenario, phase, scopeState, accepted, captured, seen, stopped, observed,
          finalPages, failed, failureRows, failureCapture, mismatched, cursor
vars == <<scenario, phase, scopeState, accepted, captured, seen, stopped, observed,
          finalPages, failed, failureRows, failureCapture, mismatched, cursor>>
StateVars == <<scopeState, accepted, captured, seen, stopped, observed, finalPages,
               failed, failureRows, failureCapture, mismatched>>
CurrentEvent == IF cursor <= Len(scenario.events)
                THEN scenario.events[cursor]
                ELSE [op |-> "end", scope |-> ""]

Init ==
    /\ scenario \in Scenarios
    /\ phase = "reading"
    /\ scopeState = [s \in Scopes |-> IF s \in ValidScopes THEN "Unobserved" ELSE "Failed"]
    /\ accepted = [s \in Scopes |-> {}]
    /\ captured = [s \in Scopes |-> <<>>]
    /\ seen = [s \in Scopes |-> {}]
    /\ stopped = [s \in Scopes |-> IF s \in ValidScopes THEN FALSE ELSE TRUE]
    /\ observed = [s \in Scopes |-> {}]
    /\ finalPages = [s \in Scopes |-> {}]
    /\ failed = [s \in Scopes |-> IF s \in ValidScopes THEN {} ELSE {"InvalidSelection"}]
    /\ failureRows = [s \in Scopes |-> {}]
    /\ failureCapture = [s \in Scopes |-> <<>>]
    /\ mismatched = {}
    /\ cursor = 1

PageFailure(response, s) ==
    IF response.status < 200 \/ response.status >= 300 THEN "HttpStatus"
    ELSE IF ~response.withinLimit THEN "ResponseTooLarge"
    ELSE IF response.token = "empty" THEN "TokenEmpty"
    ELSE IF response.token = "long" THEN "TokenTooLong"
    ELSE IF response.token # "none" /\ response.token \in seen[s] THEN "TokenCycle"
    ELSE IF ~response.scopeMatches THEN "ScopeMismatch"
    ELSE IF ~response.rowsValid THEN "RowShape"
    ELSE "NoFailure"

RejectPage(s, reason) ==
    /\ scopeState' = [scopeState EXCEPT ![s] = "Failed"]
    /\ failed' = [failed EXCEPT ![s] = @ \cup {reason}]
    /\ failureRows' = [failureRows EXCEPT ![s] = accepted[s]]
    /\ failureCapture' = [failureCapture EXCEPT ![s] = captured[s]]
    /\ stopped' = [stopped EXCEPT ![s] = TRUE]
    /\ UNCHANGED <<accepted, captured, seen, observed, finalPages, mismatched>>

DenyPage(s) ==
    /\ scopeState' = [scopeState EXCEPT ![s] = "Inaccessible"]
    /\ stopped' = [stopped EXCEPT ![s] = TRUE]
    /\ UNCHANGED <<accepted, captured, seen, observed, finalPages, failed,
                   failureRows, failureCapture, mismatched>>

CommitPage(response, s) ==
    /\ scopeState' = [scopeState EXCEPT ![s] = IF response.token = "none" THEN "Complete" ELSE "Open"]
    /\ accepted' = [accepted EXCEPT ![s] = @ \cup SeqToSet(response.rows)]
    /\ captured' = [captured EXCEPT ![s] = Append(@, response.rows)]
    /\ seen' = [seen EXCEPT ![s] = IF response.token = "none" THEN @ ELSE @ \cup {response.token}]
    /\ observed' = [observed EXCEPT ![s] = @ \cup {response.page}]
    /\ finalPages' = [finalPages EXCEPT ![s] = IF response.token = "none" THEN @ \cup {response.page} ELSE @]
    /\ stopped' = [stopped EXCEPT ![s] = response.token = "none" \/ Cardinality(observed[s]) + 1 = 2]
    /\ UNCHANGED <<failed, failureRows, failureCapture, mismatched>>

PageEvent ==
    LET event == CurrentEvent
        s == event.scope
    IN
        /\ phase = "reading"
        /\ cursor <= Len(scenario.events)
        /\ event.op = "page"
        /\ s \in ValidScopes
        /\ ~stopped[s]
        /\ IF event.status = 403
              THEN DenyPage(s)
              ELSE IF PageFailure(event, s) # "NoFailure"
                   THEN RejectPage(s, PageFailure(event, s))
                   ELSE CommitPage(event, s)
        /\ cursor' = cursor + 1
        /\ UNCHANGED <<scenario, phase>>

MissingEvent ==
    LET event == CurrentEvent
        s == event.scope
    IN
        /\ phase = "reading"
        /\ cursor <= Len(scenario.events)
        /\ event.op = "missing"
        /\ s \in ValidScopes
        /\ ~stopped[s]
        /\ RejectPage(s, "MissingResponse")
        /\ cursor' = cursor + 1
        /\ UNCHANGED <<scenario, phase>>

MismatchEvent ==
    LET event == CurrentEvent
    IN
        /\ phase = "reading"
        /\ cursor <= Len(scenario.events)
        /\ event.op = "mismatch"
        /\ event.scope \in Unselected
        /\ mismatched' = mismatched \cup {event.scope}
        /\ cursor' = cursor + 1
        /\ UNCHANGED <<scenario, phase, scopeState, accepted, captured, seen, stopped,
                       observed, finalPages, failed, failureRows, failureCapture>>

SkipTerminalEvent ==
    LET event == CurrentEvent
        s == event.scope
    IN
        /\ phase = "reading"
        /\ cursor <= Len(scenario.events)
        /\ event.op \in {"page", "missing"}
        /\ s \in ValidScopes
        /\ stopped[s]
        /\ cursor' = cursor + 1
        /\ UNCHANGED <<scenario, phase, StateVars>>

EndInput ==
    /\ phase = "reading"
    /\ cursor > Len(scenario.events)
    /\ scopeState' = [s \in Scopes |-> IF scopeState[s] = "Open" THEN "Partial" ELSE scopeState[s]]
    /\ phase' = "done"
    /\ UNCHANGED <<scenario, accepted, captured, seen, stopped, observed, finalPages,
                   failed, failureRows, failureCapture, mismatched, cursor>>

Done == phase = "done" /\ UNCHANGED vars

Next == PageEvent \/ MissingEvent \/ MismatchEvent \/ SkipTerminalEvent \/ EndInput \/ Done
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ scenario \in Scenarios
    /\ phase \in Phases
    /\ scopeState \in [Scopes -> Outcomes]
    /\ accepted \in [Scopes -> SUBSET Rows]
    /\ captured \in [Scopes -> Seq(Seq(Rows))]
    /\ seen \in [Scopes -> SUBSET Tokens]
    /\ stopped \in [Scopes -> BOOLEAN]
    /\ observed \in [Scopes -> SUBSET Pages]
    /\ finalPages \in [Scopes -> SUBSET Pages]
    /\ failed \in [Scopes -> SUBSET Errors]
    /\ failureRows \in [Scopes -> SUBSET Rows]
    /\ failureCapture \in [Scopes -> Seq(Seq(Rows))]
    /\ mismatched \subseteq Unselected
    /\ cursor \in 1..(Len(scenario.events) + 1)

NoUnverifiedCompletion ==
    \A s \in Scopes : scopeState[s] = "Complete" =>
        (finalPages[s] # {} /\ failed[s] = {} /\ stopped[s])
FinalPageTerminal ==
    \A s \in Scopes : finalPages[s] # {} => stopped[s] /\ failed[s] = {}
NoRowsWithoutPage ==
    \A s \in Scopes : observed[s] = {} => accepted[s] = {}
FailedPageIsAtomic ==
    \A s \in Scopes : failed[s] # {} =>
        accepted[s] = failureRows[s] /\ captured[s] = failureCapture[s]
FailureIsTerminal ==
    \A s \in Scopes : failed[s] # {} => scopeState[s] = "Failed" /\ stopped[s]
MismatchCannotCreateScope ==
    \A s \in mismatched : s \notin Scopes

ReachedHappy ==
    /\ scopeState["S1"] = "Complete"
    /\ accepted["S1"] = {"a", "b", "c"}
    /\ captured["S1"] = << <<"a", "b">>, <<"b", "c">> >>
ReachedFailure ==
    /\ scopeState["S1"] = "Failed"
    /\ failed["S1"] # {}
    /\ accepted["S1"] = failureRows["S1"]
ReachedEdge == scopeState["S2"] = "Unobserved" /\ scopeState["S1"] = "Complete"
ReachedRecovery ==
    /\ scopeState["S1"] = "Complete"
    /\ scopeState["S2"] = "Complete"
    /\ failed["S1"] = {}
    /\ failed["S2"] = {}
    /\ stopped["S1"]
    /\ stopped["S2"]
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
====
