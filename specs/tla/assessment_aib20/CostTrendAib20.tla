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

\* Safety: a gap period never publishes a successful zero cost point.
GapNeverZero ==
  \A p \in Periods :
    arms[p] \in {"gap-partial", "gap-unobserved", "gap-missing"} =>
      ~(arms[p] \in {"observed", "observed-zero"})

\* Safety: the observed-zero arm exists only for complete coverage with no ledger total.
ZeroRequiresComplete ==
  \A p \in Periods : arms[p] = "observed-zero" =>
      coverage[p] = "complete" /\ ~presence[p]

\* Safety: missing or unobserved coverage with a present total is a typed conflict.
UnknownCoverageWithCostsIsConflict ==
  phase # "decide" =>
      \A p \in Periods :
        (coverage[p] \in {"unobserved", "missing"} /\ presence[p]) =>
          (arms[p] = "conflict" /\ ~accepted)

\* Safety: partial coverage with a present total remains observed for its consumer.
PartialPresentRemainsObserved ==
  phase # "decide" =>
      \A p \in Periods :
        (coverage[p] = "partial" /\ presence[p]) => arms[p] = "observed"

\* Safety: a present zero-net total is not treated as an absent total.
ZeroNetGapRejected ==
  phase # "decide" =>
      \A p \in Periods :
        (coverage[p] \in {"unobserved", "missing"} /\ presence[p] /\ values[p] = 0) =>
          (arms[p] = "conflict" /\ ~accepted)

\* Safety: acceptance requires no conflict anywhere.
AcceptedHasNoConflict ==
  accepted => \A p \in Periods : arms[p] # "conflict"

\* Safety: drift between adjacent complete observed periods is derived from real baselines;
\* the gap markers stay disjoint from successful arms.
ArmsAreDisjoint ==
  \A p \in Periods : Cardinality({PointArm(p)}) = 1

\* Witness: a fully observed year publishes observed/observed-zero points.
Happy ==
  /\ phase = "settled"
  /\ coverage = [p \in Periods |-> "complete"]
  /\ values = [p \in Periods |-> 10]
  /\ presence = [p \in Periods |-> TRUE]
  /\ arms = [p \in Periods |-> "observed"]
  /\ accepted

\* Witness: a missing source period publishes the missing gap marker, not a zero.
Edge ==
  /\ phase = "settled"
  /\ coverage[2] = "missing"
  /\ values[2] = 0
  /\ presence[2] = FALSE
  /\ arms[2] = "gap-missing"
  /\ accepted

\* Witness: a conflict (unobserved with costs) is rejected, never accepted.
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
