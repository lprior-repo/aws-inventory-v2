-------------------- MODULE RetirementScopeEvidence --------------------
EXTENDS Naturals

CONSTANTS RequireCompleted, IgnorePrefix
VARIABLES scenario, phase, staged, durable
vars == <<scenario, phase, staged, durable>>

(* A is the sole scope for the tracked root. B belongs to an independent scope. *)
Rows == {
  [label |-> "UnrelatedPartial", a |-> "complete", b |-> "partial", current |-> TRUE,
   prefix |-> TRUE, pending |-> FALSE, observed |-> FALSE, prior |-> 1],
  [label |-> "BelowThreshold", a |-> "complete", b |-> "partial", current |-> TRUE,
   prefix |-> TRUE, pending |-> FALSE, observed |-> FALSE, prior |-> 0],
  [label |-> "OwnPartial", a |-> "partial", b |-> "complete", current |-> TRUE,
   prefix |-> TRUE, pending |-> FALSE, observed |-> FALSE, prior |-> 1],
  [label |-> "PrefixMissing", a |-> "complete", b |-> "complete", current |-> TRUE,
   prefix |-> FALSE, pending |-> FALSE, observed |-> FALSE, prior |-> 1],
  [label |-> "CurrentSight", a |-> "complete", b |-> "partial", current |-> TRUE,
   prefix |-> TRUE, pending |-> FALSE, observed |-> TRUE, prior |-> 0],
  [label |-> "StaleAuthority", a |-> "complete", b |-> "complete", current |-> FALSE,
   prefix |-> TRUE, pending |-> FALSE, observed |-> FALSE, prior |-> 1],
  [label |-> "PendingOther", a |-> "complete", b |-> "partial", current |-> TRUE,
   prefix |-> TRUE, pending |-> TRUE, observed |-> FALSE, prior |-> 1],
  [label |-> "BothComplete", a |-> "complete", b |-> "complete", current |-> TRUE,
   prefix |-> TRUE, pending |-> FALSE, observed |-> FALSE, prior |-> 1]
}
Names == {r.label : r \in Rows}
row == CHOOSE r \in Rows : r.label = scenario
Result(m, n, p) == [marker |-> m, misses |-> n, present |-> p]
Before == Result(FALSE, row.prior, TRUE)

(* Independent fixture oracle, not used by the transitions. *)
Expected ==
  CASE scenario = "UnrelatedPartial" -> Result(FALSE, 2, FALSE)
    [] scenario = "BelowThreshold" -> Result(FALSE, 1, TRUE)
    [] scenario = "OwnPartial" -> Result(FALSE, 1, TRUE)
    [] scenario = "PrefixMissing" -> Result(TRUE, 1, TRUE)
    [] scenario = "CurrentSight" -> Result(FALSE, 0, TRUE)
    [] scenario = "StaleAuthority" -> Result(TRUE, 1, TRUE)
    [] scenario = "PendingOther" -> Before
    [] scenario = "BothComplete" -> Result(TRUE, 2, FALSE)

Init ==
  /\ scenario \in Names
  /\ phase = "ready"
  /\ staged = Before
  /\ durable = Before

Stage ==
  /\ phase = "ready"
  /\ ~row.pending
  /\ LET mark == (~row.current \/ row.a = "complete") /\ row.b = "complete"
         count == row.current /\ row.a = "complete" /\ (IgnorePrefix \/ row.prefix)
                  /\ ~row.observed /\ (~RequireCompleted \/ mark)
         misses == IF count THEN row.prior + 1 ELSE row.prior
     IN staged' = Result(mark, misses, misses < 2)
  /\ phase' = "staged"
  /\ UNCHANGED <<scenario, durable>>

Skip ==
  /\ phase = "ready" /\ row.pending
  /\ phase' = "skipped" /\ UNCHANGED <<scenario, staged, durable>>

Commit ==
  /\ phase = "staged" /\ phase' = "committed" /\ durable' = staged
  /\ UNCHANGED <<scenario, staged>>

Abort ==
  /\ phase = "staged" /\ phase' = "aborted"
  /\ staged' = Before /\ UNCHANGED <<scenario, durable>>

Stop ==
  /\ phase \in {"skipped", "committed", "aborted"}
  /\ UNCHANGED vars

Next == Stage \/ Skip \/ Commit \/ Abort \/ Stop
Spec == Init /\ [][Next]_vars

ValidResult(values) ==
  /\ values.marker \in BOOLEAN
  /\ values.misses \in 0..2
  /\ values.present \in BOOLEAN

TypeOK ==
  /\ scenario \in Names
  /\ phase \in {"ready", "staged", "skipped", "committed", "aborted"}
  /\ ValidResult(staged) /\ ValidResult(durable)

DurableOnlyOnCommit == phase # "committed" => durable = Before
ExactScopeOutcome == phase = "committed" => durable = Expected
NoUnmarkedRetirement == durable.present \/ durable.marker
NoStagedRetirementAbort == ~(scenario = "UnrelatedPartial" /\ phase = "aborted")
=========================================================================
