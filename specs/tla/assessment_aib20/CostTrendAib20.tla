---- MODULE CostTrendAib20 ----
EXTENDS Naturals, Integers, FiniteSets

CONSTANT Periods

Amounts == {-10, 0, 10}
Statuses == {"complete", "partial", "unobserved", "missing"}
Arms == {"observed", "observed-zero", "gap-partial", "gap-unobserved", "gap-missing", "conflict"}

VARIABLES phase, coverage, values, presence, arms, accepted
vars == <<phase, coverage, values, presence, arms, accepted>>

Init ==
  /\ phase = "decide"
  /\ coverage \in [Periods -> Statuses]
  /\ values \in [Periods -> Amounts]
  /\ presence \in [Periods -> BOOLEAN]
  /\ arms = [p \in Periods |-> "gap-missing"]
  /\ accepted = FALSE

PointArm(p) ==
  IF coverage[p] = "unobserved" /\ presence[p] THEN "conflict"
  ELSE IF coverage[p] = "unobserved" THEN "gap-unobserved"
  ELSE IF coverage[p] = "missing" /\ presence[p] THEN "conflict"
  ELSE IF presence[p] THEN "observed"
  ELSE IF coverage[p] = "complete" THEN "observed-zero"
  ELSE IF coverage[p] = "partial" THEN "gap-partial"
  ELSE "gap-missing"

DriftAllowed(p) ==
  /\ p > 1
  /\ coverage[p] = "complete"
  /\ coverage[p - 1] = "complete"
  /\ arms[p] \in {"observed", "observed-zero"}
  /\ arms[p - 1] \in {"observed", "observed-zero"}

Decide ==
  /\ phase = "decide"
  /\ arms' = [p \in Periods |-> PointArm(p)]
  /\ accepted' = \A p \in Periods : arms'[p] # "conflict"
  /\ phase' = "settled"
  /\ UNCHANGED <<coverage, values, presence>>

Settle ==
  /\ phase = "settled"
  /\ UNCHANGED vars

Next == Decide \/ Settle
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"decide", "settled"}
  /\ coverage \in [Periods -> Statuses]
  /\ values \in [Periods -> Amounts]
  /\ presence \in [Periods -> BOOLEAN]
  /\ arms \in [Periods -> Arms]
  /\ accepted \in BOOLEAN

GapNeverZero ==
  \A p \in Periods :
    arms[p] \in {"gap-partial", "gap-unobserved", "gap-missing"} =>
      ~(arms[p] \in {"observed", "observed-zero"})

ZeroRequiresComplete ==
  \A p \in Periods : arms[p] = "observed-zero" =>
      coverage[p] = "complete" /\ ~presence[p]

UnknownCoverageWithCostsIsConflict ==
  phase # "decide" =>
      \A p \in Periods :
        (coverage[p] \in {"unobserved", "missing"} /\ presence[p]) =>
          (arms[p] = "conflict" /\ ~accepted)

PartialPresentRemainsObserved ==
  phase # "decide" =>
      \A p \in Periods :
        (coverage[p] = "partial" /\ presence[p]) => arms[p] = "observed"

ZeroNetGapRejected ==
  phase # "decide" =>
      \A p \in Periods :
        (coverage[p] \in {"unobserved", "missing"} /\ presence[p] /\ values[p] = 0) =>
          (arms[p] = "conflict" /\ ~accepted)

AcceptedHasNoConflict ==
  accepted => \A p \in Periods : arms[p] # "conflict"

ArmsAreDisjoint ==
  \A p \in Periods : Cardinality({PointArm(p)}) = 1

PointArmsMatchCoverage ==
  phase = "settled" =>
    \A p \in Periods :
      arms[p] = CASE coverage[p] = "complete" ->
                       IF presence[p] THEN "observed" ELSE "observed-zero"
                  [] coverage[p] = "partial" ->
                       IF presence[p] THEN "observed" ELSE "gap-partial"
                  [] coverage[p] = "unobserved" ->
                       IF presence[p] THEN "conflict" ELSE "gap-unobserved"
                  [] OTHER ->
                       IF presence[p] THEN "conflict" ELSE "gap-missing"

AcceptanceMatchesCoverage ==
  phase = "settled" =>
    accepted = (\A p \in Periods :
      ~(presence[p] /\ coverage[p] \in {"missing", "unobserved"}))

Happy ==
  /\ phase = "settled"
  /\ coverage = [p \in Periods |-> "complete"]
  /\ values = [p \in Periods |-> 10]
  /\ presence = [p \in Periods |-> TRUE]
  /\ arms = [p \in Periods |-> "observed"]
  /\ accepted

Edge ==
  /\ phase = "settled"
  /\ coverage[2] = "missing"
  /\ values[2] = 0
  /\ presence[2] = FALSE
  /\ arms[2] = "gap-missing"
  /\ accepted

Failure ==
  /\ phase = "settled"
  /\ coverage[1] = "unobserved"
  /\ values[1] = 10
  /\ presence[1] = TRUE
  /\ arms[1] = "conflict"
  /\ ~accepted

MissingWithCosts ==
  /\ phase = "settled"
  /\ coverage[2] = "missing"
  /\ values[2] = 10
  /\ presence[2] = TRUE
  /\ arms[2] = "conflict"
  /\ ~accepted

ZeroNetGapRejection ==
  /\ phase = "settled"
  /\ coverage[2] = "missing"
  /\ values[2] = 0
  /\ presence[2] = TRUE
  /\ arms[2] = "conflict"
  /\ ~accepted

NotReachedHappy == ~Happy
NotReachedEdge == ~Edge
NotReachedFailure == ~Failure
NotReachedMissingWithCosts == ~MissingWithCosts
NotReachedZeroNetGapRejection == ~ZeroNetGapRejection
====
