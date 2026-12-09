---------------------- MODULE ProbeChildFrontier ----------------------
EXTENDS Naturals, FiniteSets

CONSTANTS Plans, MaxFrames, LoopWaves
ASSUME Plans \in Nat \ {0} /\ MaxFrames \in Nat \ {0}
       /\ LoopWaves \in Nat \ {0}
Responses == {"Nonempty", "Empty", "Absent", "Unsupported", "Hard"}
VARIABLES step, op, depth, frontier, result, examined, finish
vars == <<step, op, depth, frontier, result, examined, finish>>

Init ==
  /\ step = 0 /\ op = 1 /\ depth = 0
  /\ frontier \in BOOLEAN
  /\ result = [i \in 1..Plans |-> "NoParentItems"]
  /\ examined = {} /\ finish = FALSE

Call(r) ==
  /\ ~finish /\ step < LoopWaves /\ op \in 1..Plans
  /\ frontier /\ depth < MaxFrames
  /\ result' = [result EXCEPT ![op] = r]
  /\ examined' = examined \cup {op}
  /\ step' = step + 1 /\ op' = op + 1 /\ depth' = depth + 1
  /\ frontier' = (r = "Nonempty") /\ UNCHANGED finish

ExamineMaxDepth ==
  /\ ~finish /\ step < LoopWaves /\ op \in 1..Plans
  /\ frontier /\ depth = MaxFrames
  /\ result' = [result EXCEPT ![op] = "Unbound"]
  /\ examined' = examined \cup {op}
  /\ finish' = TRUE
  /\ UNCHANGED <<step, op, depth, frontier>>

Stop ==
  /\ ~finish /\ (~frontier \/ op > Plans \/ step = LoopWaves)
  /\ finish' = TRUE
  /\ UNCHANGED <<step, op, depth, frontier, result, examined>>

Next == (\E r \in Responses : Call(r)) \/ ExamineMaxDepth \/ Stop
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ step \in 0..LoopWaves /\ op \in 1..(Plans + 1) /\ depth \in 0..MaxFrames
  /\ frontier \in BOOLEAN /\ finish \in BOOLEAN
  /\ result \in [1..Plans -> Responses \cup {"NoParentItems", "Unbound"}]
  /\ examined \subseteq 1..Plans

NoUnexaminedLiveFrontier ==
  (finish /\ frontier /\ op \in 1..Plans) =>
    (op \in examined /\ result[op] = "Unbound" /\ depth = MaxFrames)

DescendantWasNotCalledWithoutParent ==
  \A k \in 1..Plans :
     result[k] \in (Responses \cup {"Unbound"}) => k \in examined

HardAncestorSkipUnreachable ==
  ~(finish /\ \E k, j \in 1..Plans :
      k < j /\ result[k] = "Hard" /\ result[j] = "NoParentItems")

DeadBudgetExaminationUnreachable ==
  ~(finish /\ \E k \in 1..Plans : result[k] = "Unbound")
======================================================================
