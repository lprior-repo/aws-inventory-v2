---- MODULE AssessmentRetire ----
EXTENDS Naturals, FiniteSets, Sequences
CONSTANT Sources, Rounds
Observation(selected, success, complete, comparable, seen) ==
  [eligible |-> selected, ok |-> success, full |-> complete, same |-> comparable, found |-> seen]
Miss == Observation(TRUE, TRUE, TRUE, TRUE, FALSE)
Denied == Observation(TRUE, FALSE, FALSE, TRUE, FALSE)
Results == {Miss, Denied, Observation(TRUE, TRUE, FALSE, TRUE, FALSE),
            Observation(FALSE, FALSE, FALSE, TRUE, FALSE),
            Observation(TRUE, TRUE, TRUE, FALSE, FALSE),
            Observation(TRUE, TRUE, TRUE, TRUE, TRUE)}
VARIABLES history, count, replayed, retired
vars == <<history, count, replayed, retired>>
Init ==
  /\ history = <<>> /\ replayed = FALSE /\ retired = FALSE
  /\ count = [s \in Sources |-> 0]
NextCount(s, sweep, result) ==
  IF sweep <= Len(history) THEN count[s]
  ELSE IF result.found THEN 0
  ELSE IF result.eligible /\ result.ok /\ result.full /\ result.same /\ count[s] < 2
       THEN count[s] + 1 ELSE count[s]
Complete ==
  /\ ~retired /\ Len(history) < Rounds
  /\ \E event \in [Sources -> Results] :
       /\ history' = Append(history, event)
       /\ count' = [s \in Sources |-> NextCount(s, Len(history) + 1, event[s])]
       /\ retired' = (\A s \in Sources : count'[s] = 2)
  /\ replayed' = FALSE
Replay ==
  /\ Len(history) > 0 /\ ~replayed /\ ~retired
  /\ replayed' = TRUE
  /\ \E sweep \in 1..Len(history) :
       count' = [s \in Sources |-> NextCount(s, sweep, history[sweep][s])]
  /\ UNCHANGED <<history, retired>>
Next == Complete \/ Replay \/ ((retired \/ Len(history) = Rounds) /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ history \in Seq([Sources -> Results]) /\ Len(history) <= Rounds
  /\ count \in [Sources -> 0..2] /\ retired \in BOOLEAN /\ replayed \in BOOLEAN
DistinctMisses(s) ==
  {i \in 1..Len(history) : history[i][s] = Miss /\
    (\A j \in (i+1)..Len(history) : ~history[j][s].found)}
CorrectCount ==
  \A s \in Sources : LET n == Cardinality(DistinctMisses(s)) IN count[s] = IF n >= 2 THEN 2 ELSE n
RetireOracle == retired <=> (\A s \in Sources : Cardinality(DistinctMisses(s)) >= 2)
ReachedHappy == retired /\ Len(history) = 2
ReachedFailure ==
  /\ Len(history) = 2 /\ ~retired
  /\ \E s \in Sources : history[1][s] = Miss /\ history[2][s] = Denied /\ count[s] = 1
ReachedEdge == replayed /\ Len(history) = 1 /\ (\A s \in Sources : count[s] = 1) /\ ~retired

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

====
