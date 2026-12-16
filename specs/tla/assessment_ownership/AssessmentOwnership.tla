---- MODULE AssessmentOwnership ----
EXTENDS Sequences, Naturals
Sources == {"direct", "inherited"}
Evidence == {"present", "empty", "failed"}
VARIABLES order, reads, verdict
vars == <<order, reads, verdict>>
Init ==
  /\ order = <<>> /\ reads = [s \in Sources |-> "pending"]
  /\ verdict = "pending"
Observe(s) ==
  /\ reads[s] = "pending" /\ order' = Append(order, s)
  /\ \E e \in Evidence : reads' = [reads EXCEPT ![s] = e]
  /\ UNCHANGED verdict
Ready == Len(order) = 2
Resolve ==
  /\ Ready /\ verdict = "pending"
  /\ verdict' = CASE reads["direct"] = "present" -> "teamA"
                  [] reads["direct"] = "failed" -> "unknown"
                  [] OTHER -> CASE reads["inherited"] = "present" -> "teamB"
                                [] reads["inherited"] = "empty" -> "none"
                                [] OTHER -> "unknown"
  /\ UNCHANGED <<order, reads>>
Next == (\E s \in Sources : Observe(s)) \/ Resolve \/ (verdict # "pending" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ order \in Seq(Sources) /\ Len(order) <= 2
  /\ reads \in [Sources -> Evidence \cup {"pending"}]
  /\ verdict \in {"pending", "teamA", "teamB", "none", "unknown"}
NoPrematureDecision == verdict # "pending" => (\A s \in Sources : reads[s] \in Evidence)
Grounded == verdict # "pending" =>
  /\ (verdict = "none" <=> (\A s \in Sources : reads[s] = "empty"))
  /\ (verdict = "teamA" <=> reads["direct"] = "present")
  /\ (verdict = "teamB" <=> reads["direct"] = "empty" /\ reads["inherited"] = "present")
ReachedHappy == verdict = "none"
ReachedFailure == reads["direct"] = "failed" /\ reads["inherited"] = "empty" /\ verdict = "unknown"
ReachedEdge == order = <<"inherited", "direct">> /\ reads["inherited"] = "present" /\ verdict = "teamA"
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
