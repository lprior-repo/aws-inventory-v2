------------------------- MODULE CompletionMark -------------------------
EXTENDS Integers, FiniteSets, TLC
CONSTANT Fault, Trace
VARIABLES q, o, prior, result

Keys == {1,2}
OutcomeKeys == Keys \cup {3,4}
Work == {"absent","unclaimed","current","mismatch"}
Outcomes == {"missing","complete","failed","unobserved"}
Times == {-5, 0, 8}
Pair(c,e) == [completed |-> c, ended |-> e]
Missing == [kind |-> "missing", at |-> 0]
OutcomeValues == {Missing} \cup [kind : Outcomes \ {"missing"}, at : Times]
\* 3 = same sweep's orphan outcome, 4 = other sweep's outcome for matching raw key 1.
\* Exactly one queue/outcome per (sweep_id, scope_key), production PK.
\* "unclaimed" = both generations zero; "current" = both positive and equal;
\* "mismatch" = distinct, including positive queue generation with older authority.
Join == {k \in Keys : q[k] # "absent" /\ o[k].kind # "missing"}
Effective == {k \in Keys : q[k] = "current"}
Authority(k) == IF Fault = "mismatch" THEN q[k] \in {"current","mismatch"} ELSE k \in Effective
IsBlocked(k) == Authority(k) /\
  (IF Fault = "missing" /\ o[k].kind = "missing" THEN FALSE ELSE o[k].kind # "complete")
EndKeys == CASE Fault = "authorityOnly" -> Join \cap Effective
             [] Fault = "joinLeak" -> (Join \cup {3,4}) \ {k \in OutcomeKeys : o[k].kind = "missing"}
             [] OTHER -> Join
Values == {o[k].at : k \in EndKeys}
Latest == IF Values = {} THEN 7 ELSE CHOOSE t \in Values : \A v \in Values : v <= t
Compute == IF (prior.completed # 0 /\ Fault # "rewrite") \/ (\E k \in Keys : IsBlocked(k))
           THEN prior ELSE Pair(1,Latest)
Init ==
  /\ q \in [Keys -> Work]
  /\ o \in {<<a,b,c,d>> : a \in OutcomeValues, b \in OutcomeValues,
                           c \in {Missing,[kind |-> "failed",at |-> 8]},
                           d \in {Missing,[kind |-> "complete",at |-> 8]}}
  /\ prior \in {Pair(0,2),Pair(1,3),Pair(2,4)}
  /\ result = Pair(-1,0)
Next ==
  /\ result = Pair(-1,0)
  /\ result' = Compute
  /\ IF Trace THEN PrintT(<<"RECEIPT", q[1], q[2], o[1].kind, o[1].at, o[2].kind,
                            o[2].at, o[3].kind, o[4].kind, prior.completed,
                            prior.ended, result'.completed, result'.ended>>) ELSE TRUE
  /\ UNCHANGED <<q,o,prior>>
Spec == Init /\ [][Next]_<<q,o,prior,result>>
Safety == result = Pair(-1,0) \/
  LET blocked == \E k \in Effective : o[k].kind # "complete"
      ts == {o[k].at : k \in Join}
  IN IF prior.completed # 0 \/ blocked
     THEN result = prior
     ELSE /\ result.completed = 1
          /\ IF ts = {} THEN result.ended = 7
             ELSE result.ended \in ts /\ \A t \in ts : t <= result.ended
ReachClaimedMissing == ~(result = prior /\ prior.completed = 0 /\ q[1]="current" /\ o[1].kind="missing")
ReachUnclaimedLatest == ~(result = Pair(1,8) /\ prior.completed = 0 /\ q[1]="unclaimed" /\ o[1] = [kind |-> "unobserved",at |-> 8])
ReachNegativeTimestamp == ~(result = Pair(1,-5) /\ prior.completed = 0)
=============================================================================
