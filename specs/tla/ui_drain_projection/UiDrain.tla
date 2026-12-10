---- MODULE UiDrain ----
EXTENDS Naturals, Sequences, TLC
CONSTANT Fault
VARIABLES events, done, observed
Kinds == {"status", "graph", "harness", "page", "more", "estate"}
Lane(k) == IF k = "harness" THEN "graph" ELSE k
Bucket == {"status", "graph", "page", "more", "estate"}
Empty == [b \in Bucket |-> 0]
Event == [kind : Kinds, rev : 0..2]
Accept(e) == e.rev # 0
Cap == 3
Init == /\ events = <<>>
        /\ done = FALSE
        /\ observed = <<>>

RECURSIVE Fold(_,_,_)
Fold(s,i,out) ==
    IF i > Len(s) THEN out ELSE
    LET e == s[i] IN
    IF ~(Accept(e) \/ Fault = "stale") THEN Fold(s,i+1,out) ELSE
    IF Lane(e.kind) = "page" /\ Fault # "retain"
    THEN Fold(s,i+1,[out EXCEPT !["page"] = i, !["more"] = 0])
    ELSE Fold(s,i+1,[out EXCEPT ![Lane(e.kind)] = i])

MaxOrZero(S) == CHOOSE n \in (S \cup {0}) : \A x \in S : n >= x
Last(b) == MaxOrZero({i \in 1..Len(events): Accept(events[i]) /\ Lane(events[i].kind) = b})
Expected == [b \in Bucket |-> IF b = "more" /\ Last("more") < Last("page") THEN 0 ELSE Last(b)]
Add == /\ ~done /\ Len(events) < Cap
       /\ \E e \in Event : events' = Append(events,e)
       /\ UNCHANGED <<done, observed>>
Order == <<"status","graph","page","more","estate">>
Render(out,order) == SelectSeq([i \in 1..Len(order) |-> out[order[i]]], LAMBDA n : n # 0)
KindId == [k \in Kinds |-> CASE k = "status" -> 0 [] k = "graph" -> 1
                               [] k = "harness" -> 2 [] k = "page" -> 3
                               [] k = "more" -> 4 [] OTHER -> 5]
RECURSIVE Encode(_, _)
Encode(s, base) == IF Len(s) = 0 THEN 0 ELSE base * Encode(SubSeq(s,1,Len(s)-1),base) + s[Len(s)]
InputCode == Encode([i \in 1..Len(events) |-> 1 + 3 * KindId[events[i].kind] + events[i].rev],19)
Drain == /\ ~done /\ done' = TRUE
         /\ observed' = Render(Fold(events,1,Empty),
               IF Fault = "wrong-order" THEN <<"page","more","estate","graph","status">> ELSE Order)
         /\ PrintT(<<"UIReceipt", InputCode, Encode(observed',4)>>)
         /\ UNCHANGED events
Next == Add \/ Drain \/ (done /\ UNCHANGED <<events,done,observed>>)
Spec == Init /\ [][Next]_<<events,done,observed>>
Exact == ~done \/ observed = Render(Expected,Order)
NeverResetAppend == ~(done /\ Last("page") > Last("more") /\ Last("more") > 0 /\ Last("more") \notin {observed[i] : i \in 1..Len(observed)})
NeverAppendAfter == ~(done /\ Last("more") > Last("page") /\ Last("page") > 0 /\ Last("more") \in {observed[i] : i \in 1..Len(observed)})
====
