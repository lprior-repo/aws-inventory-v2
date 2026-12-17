---- MODULE AssessmentAii02Pages ----
EXTENDS Naturals, Sequences, FiniteSets

VARIABLES validRegion, requests, cursor, staged, published, outcome, reason, discarded, responses, received
vars == <<validRegion, requests, cursor, staged, published, outcome, reason, discarded, responses, received>>
Tokens == {"A", "B", "C", "D"}
First == "start"
Limit == 4
Seen == {requests[i] : i \in 1..Len(requests)}

Init ==
    /\ validRegion \in BOOLEAN
    /\ requests = <<>>
    /\ responses = <<>>
    /\ received = 0
    /\ cursor = First
    /\ staged = 0
    /\ published = 0
    /\ outcome = IF validRegion THEN "fetch" ELSE "partial"
    /\ reason = IF validRegion THEN "none" ELSE "invalid-region"
    /\ discarded = 0

Fetch ==
    /\ validRegion
    /\ UNCHANGED validRegion
    /\ outcome = "fetch"
    /\ Len(requests) < Limit
    /\ requests' = Append(requests, cursor)

Reject(why) ==
    /\ outcome' = IF why = "request" THEN "unreadable" ELSE "partial"
    /\ reason' = why
    /\ discarded' = received'
    /\ staged' = 0
    /\ published' = 0
    /\ UNCHANGED cursor

Page(next, rows) ==
    /\ Fetch
    /\ responses' = Append(responses, <<next, rows>>)
    /\ received' = received + rows
    /\ IF next = "end" THEN
           /\ outcome' = "complete"
           /\ published' = staged + rows
           /\ staged' = 0
           /\ UNCHANGED <<cursor, reason, discarded>>
       ELSE IF next = cursor THEN Reject("repeat")
       ELSE IF next \in Seen THEN Reject("cycle")
       ELSE IF Len(requests') = Limit THEN Reject("limit")
       ELSE
           /\ staged' = staged + rows
           /\ cursor' = next
           /\ UNCHANGED <<outcome, reason, published, discarded>>

Next ==
    \/ \E next \in Tokens \cup {"end"}, rows \in 0..1 : Page(next, rows)
    \/ \E failure \in {"request", "interrupted", "malformed"} :
           Fetch /\ UNCHANGED <<responses, received>> /\ Reject(failure)
    \/ outcome # "fetch" /\ UNCHANGED vars

Spec == Init /\ [][Next]_vars

Safety ==
    /\ Cardinality(Seen) = Len(requests)
    /\ Len(requests) <= Limit
    /\ outcome = "fetch" => (cursor \notin Seen /\ Len(requests) < Limit)
    /\ outcome # "complete" => published = 0
    /\ outcome # "fetch" => staged = 0
    /\ (outcome = "unreadable") = (reason = "request")
    /\ (outcome = "partial") = (reason \in {"repeat", "cycle", "interrupted", "malformed", "invalid-region", "limit"})
    /\ (~validRegion) = (reason = "invalid-region")
    /\ ~validRegion => (requests = <<>> /\ responses = <<>> /\ published = 0 /\ outcome = "partial" /\ ~ENABLED Fetch)
    /\ \A i \in 1..Len(responses) : responses[i][2] \in 0..1
    /\ received = Cardinality({i \in 1..Len(responses) : responses[i][2] = 1})
    /\ (outcome = "complete") = (\E i \in 1..Len(responses) : responses[i][1] = "end")
    /\ received = staged + published + discarded
    /\ outcome = "complete" => (Len(requests) = Len(responses) /\ published = received)
    /\ \A i \in 2..Len(requests) : requests[i] = responses[i - 1][1]
    /\ discarded > 0 => (outcome \in {"unreadable", "partial"} /\ published = 0)

NotReachedCycle == ~(requests = <<First, "A", "B">> /\ reason = "cycle" /\ discarded = 2 /\ published = 0)
NotReachedInterruption == ~(requests = <<First, "A">> /\ reason = "interrupted" /\ outcome = "partial" /\ discarded = 1 /\ published = 0)
NotReachedLastPage == ~(Len(requests) = Limit /\ outcome = "complete" /\ published = Limit)
NotReachedLimit == ~(Len(requests) = Limit /\ reason = "limit" /\ published = 0)
NotReachedEmptyContinuation == ~(responses = <<<<"A", 0>>, <<"end", 1>>>> /\ requests = <<First, "A">> /\ published = 1)
NotReachedInvalidRegion == ~(reason = "invalid-region" /\ outcome = "partial" /\ requests = <<>>)
====
