---------------------------- MODULE AssessmentWebs03 ----------------------------
(***************************************************************************)
(* Scoped deployed-control witness projection for webs03.                  *)
(*                                                                         *)
(* Canonical evidence classification and its transition witnesses live in  *)
(* assessment_savings/AssessmentSavingsEbsWaste.tla.  This module does NOT *)
(* implement Assess, qualify volumes, or calculate excess.  Each input     *)
(* carries an already-classified canonical outcome; the projection only    *)
(* checks the ID-specific deployed publication controls: exact subject and *)
(* complete scope, price-storage provenance, exact priced quantity/amount, *)
(* and one effective interval shared by capacity, IOPS and throughput.     *)
(*                                                                         *)
(* Query and observation instants are independent inputs.  Production       *)
(* requires query.at <= observed_at_ms and the selected price interval to  *)
(* contain both instants. A quote later than the observation is rejected.  *)
(* Invalid priced bindings, timing, or component intervals publish nothing. *)
(* An expired common interval is rejected as invalid-price-interval; a      *)
(* query-time missing rate supplies the canonical unpriced/no-proven-rate   *)
(* outcome.  Canonical unknown and unpriced outcomes remain                 *)
(* explicit absent-amount findings; below, excluded, and rejected outcomes *)
(* publish nothing, so an adverse observation cannot inherit a prior amount.*)
(*                                                                         *)
(* Runtime refinement: queryAt models `query.at` passed to `price_storage`; *)
(* observedAt models `observed_at_ms` converted to epoch milliseconds.     *)
(* EffectiveIntervalValid matches validate_price_timing's check that query *)
(* and observation instants share the price's start-inclusive/end-exclusive *)
(* effective interval. The old expect-violation configs remain unchanged.  *)
(* NotReached* and Safety are reachability goals, not claims that the      *)
(* canonical classifier is duplicated here.                                *)
(***************************************************************************)
EXTENDS Naturals, Integers, FiniteSets

CONSTANT ThresholdThroughput, ThresholdIops, LookbackDays

NULL == "no-value"
ThroughputId == "webs03.excess_gp3_throughput"
IopsId == "webs03.excess_gp3_iops"
Ids == {ThroughputId, IopsId}

CanonicalConfiguration ==
  /\ ThresholdThroughput = 125
  /\ ThresholdIops = 3000
  /\ LookbackDays = 30

\* label identifies a witness, not a resource identity.  canonicalStatus and
\* canonicalReason are supplied by the canonical model; they are not derived
\* from provisioned/observed values in this projection.
Witness(label, id, canonicalStatus, canonicalReason, excess, savings,
        subject, scope, priceSubject, priceScope, priceSource,
        pricedQuantity, monthlyMicros, queryAt, observedAt, intervalStart, intervalEnd) ==
  [label |-> label, id |-> id,
   canonicalStatus |-> canonicalStatus, canonicalReason |-> canonicalReason,
   excess |-> excess, savings |-> savings,
   subject |-> subject, scope |-> scope,
   priceSubject |-> priceSubject, priceScope |-> priceScope,
   priceSource |-> priceSource, pricedQuantity |-> pricedQuantity,
   monthlyMicros |-> monthlyMicros, queryAt |-> queryAt, observedAt |-> observedAt,
   capacityStart |-> intervalStart, capacityEnd |-> intervalEnd,
   iopsStart |-> intervalStart, iopsEnd |-> intervalEnd,
   throughputStart |-> intervalStart, throughputEnd |-> intervalEnd]

ValidT == Witness("throughput", ThroughputId, "priced", "exact-component",
  375, 7500000, "vol-t", "scope-t", "vol-t", "scope-t", "price-storage",
  375, 7500000, 90, 100, 0, NULL)
ValidI == Witness("iops", IopsId, "priced", "exact-component",
  2000, 10000000, "vol-i", "scope-i", "vol-i", "scope-i", "price-storage",
  2000, 10000000, 90, 100, 0, NULL)

MissingObservationT == [ValidT EXCEPT
  !.label = "missing-observation", !.canonicalStatus = "unknown",
  !.canonicalReason = "missing-observation", !.excess = NULL, !.savings = NULL,
  !.pricedQuantity = -1, !.monthlyMicros = -1]
ActiveT == [ValidT EXCEPT
  !.label = "active", !.canonicalStatus = "below", !.canonicalReason = "below",
  !.excess = NULL, !.savings = NULL, !.pricedQuantity = -1, !.monthlyMicros = -1]
AtProvisionedT == [ActiveT EXCEPT !.label = "at-provisioned"]
AboveObservedT == [ActiveT EXCEPT !.label = "above-observed"]
AtObservedT == [ValidT EXCEPT !.label = "at-observed"]
AtObservedI == [ValidI EXCEPT !.label = "at-observed-iops"]
AboveProvisionedT == [ValidT EXCEPT
  !.label = "above-provisioned", !.excess = 1, !.savings = 7,
  !.pricedQuantity = 1, !.monthlyMicros = 7]
MissingPriceT == [ValidT EXCEPT
  !.label = "missing-price", !.canonicalStatus = "unpriced",
  !.canonicalReason = "no-proven-rate", !.savings = NULL,
  !.pricedQuantity = -1, !.monthlyMicros = -1]
MismatchedPriceI == [ValidI EXCEPT
  !.label = "quantity-mismatch", !.canonicalStatus = "unpriced",
  !.canonicalReason = "quantity-mismatch", !.savings = NULL,
  !.pricedQuantity = 1999, !.monthlyMicros = -1]

\* Bad subject/scope/source/interval inputs are deliberately inconsistent
\* canonical/priced inputs.  They witness deployed rejection rather than
\* asking this module to reclassify evidence.  ExpiredIntervalT retains the
\* priced canonical input but ends the interval at observation, so deployed
\* timing validation rejects it; MissingPriceT is the distinct no-rate witness.
BadSubjectT == [ValidT EXCEPT
  !.label = "bad-subject", !.priceSubject = "vol-other"]
BadScopeI == [ValidI EXCEPT
  !.label = "bad-scope", !.priceScope = "other-scope"]
BadSourceT == [ValidT EXCEPT
  !.label = "bad-source", !.priceSource = "quantity-only"]
BadIntervalT == [ValidT EXCEPT !.label = "bad-interval", !.iopsStart = 1]
QueryAfterObservationT == [ValidT EXCEPT
  !.label = "query-after-observation", !.queryAt = 101]
PriceAfterObservationT == [ValidT EXCEPT
  !.label = "price-after-observation",
  !.capacityStart = 101, !.iopsStart = 101, !.throughputStart = 101]
ExpiredIntervalT == [ValidT EXCEPT
  !.label = "expired-interval",
  !.capacityEnd = 100, !.iopsEnd = 100, !.throughputEnd = 100]

Inputs == {ValidT, ValidI, MissingObservationT, ActiveT, AtProvisionedT,
  AboveObservedT, AtObservedT, AtObservedI, AboveProvisionedT, MissingPriceT,
  MismatchedPriceI, BadSubjectT, BadScopeI, BadSourceT, BadIntervalT,
  QueryAfterObservationT, PriceAfterObservationT, ExpiredIntervalT}
Labels == {e.label : e \in Inputs}

Outcome(id, status, excess, savings, reason) ==
  [id |-> id, status |-> status, excess |-> excess,
   savings |-> savings, reason |-> reason]

ProvenanceBound(e) ==
  /\ e.priceSubject = e.subject
  /\ e.priceScope = e.scope
  /\ e.priceSource = "price-storage"

QuantityBound(e) ==
  /\ e.pricedQuantity = e.excess
  /\ e.monthlyMicros = e.savings
  /\ e.pricedQuantity >= 0
  /\ e.monthlyMicros >= 0

SameEffectiveInterval(e) ==
  /\ e.capacityStart = e.iopsStart
  /\ e.capacityStart = e.throughputStart
  /\ e.capacityEnd = e.iopsEnd
  /\ e.capacityEnd = e.throughputEnd

IntervalContains(start, end, at) ==
  /\ start <= at
  /\ IF end = NULL THEN TRUE ELSE at < end

EffectiveIntervalValid(e) ==
  /\ SameEffectiveInterval(e)
  /\ e.queryAt >= 0
  /\ e.queryAt <= e.observedAt
  /\ IntervalContains(e.capacityStart, e.capacityEnd, e.queryAt)
  /\ IntervalContains(e.capacityStart, e.capacityEnd, e.observedAt)

DeploymentValid(e) ==
  /\ ProvenanceBound(e)
  /\ QuantityBound(e)
  /\ EffectiveIntervalValid(e)

ProjectionReason(e) ==
  IF ~ProvenanceBound(e) \/ ~QuantityBound(e)
  THEN "invalid-price-binding"
  ELSE IF e.queryAt > e.observedAt
  THEN "invalid-price-instant"
  ELSE "invalid-price-interval"

\* Only the deployed outcome is projected.  In particular, no threshold or
\* utilization comparison appears here.
Project(e) ==
  IF e.canonicalStatus \in {"below", "excluded-protection", "excluded-retention"}
  THEN Outcome(e.id, "not-published", NULL, NULL, e.canonicalReason)
  ELSE IF e.canonicalStatus = "unknown"
  THEN Outcome(e.id, "unknown", NULL, NULL, e.canonicalReason)
  ELSE IF e.canonicalStatus = "unpriced"
  THEN Outcome(e.id, "unpriced", e.excess, NULL, e.canonicalReason)
  ELSE IF ~DeploymentValid(e)
  THEN Outcome(e.id, "not-published", NULL, NULL, ProjectionReason(e))
  ELSE Outcome(e.id, "priced", e.excess, e.savings, e.canonicalReason)

Publication(o) ==
  IF o.status \in {"priced", "unpriced", "unknown"} THEN {o} ELSE {}

VARIABLES input, previous, current, steps, seen
vars == <<input, previous, current, steps, seen>>

Init ==
  /\ input = ValidT
  /\ previous = ValidT
  /\ current = Project(ValidT)
  /\ steps = 0
  /\ seen = {}

Next ==
  \/ /\ steps < 12
     /\ \E e \in Inputs:
          /\ previous' = input
          /\ input' = e
          /\ current' = Project(e)
          /\ steps' = steps + 1
          /\ seen' = seen \cup {e.label}
  \/ /\ steps >= 12
     /\ UNCHANGED vars

Spec == Init /\ [][Next]_vars

ProjectionStatuses == {"priced", "unpriced", "unknown", "not-published"}
ProjectionReasons == {"exact-component", "missing-observation", "below",
  "no-proven-rate", "quantity-mismatch", "invalid-price-binding",
  "invalid-price-instant", "invalid-price-interval"}

TypeOK ==
  /\ CanonicalConfiguration
  /\ input \in Inputs
  /\ previous \in Inputs
  /\ current = Project(input)
  /\ steps \in 0..12
  /\ seen \in SUBSET Labels
  /\ current.id \in Ids
  /\ current.status \in ProjectionStatuses
  /\ current.reason \in ProjectionReasons
  /\ current.excess \in Int \cup {NULL}
  /\ current.savings \in Nat \cup {NULL}

CurrentMatchesInput == current = Project(input)

DeployedSafety ==
  /\ current = Project(input)
  /\ (current.status = "priced" =>
       DeploymentValid(input) /\ current.excess = input.excess
       /\ current.savings = input.monthlyMicros)
  /\ (current.status # "priced" => current.savings = NULL)
  /\ (current.status \in {"unknown", "not-published"} => current.excess = NULL)
  /\ Cardinality(Publication(current)) <= 1

NoStaleSuccess ==
  /\ (current.status = "unknown" =>
       current.savings = NULL /\ current.excess = NULL)
  /\ (current.status = "not-published" =>
       current.savings = NULL /\ Publication(current) = {})

PriceEvidenceBound ==
  /\ (current.status = "priced" => ProvenanceBound(input) /\ EffectiveIntervalValid(input))
  /\ (input.queryAt > input.observedAt =>
       current.status = "not-published" /\ current.savings = NULL)
  /\ (input.capacityStart > input.observedAt =>
       current.status = "not-published" /\ current.savings = NULL)
  /\ (input.label = "bad-subject" =>
       current.status = "not-published" /\ current.reason = "invalid-price-binding"
       /\ Publication(current) = {})
  /\ (input.label = "bad-scope" =>
       current.status = "not-published" /\ current.reason = "invalid-price-binding"
       /\ Publication(current) = {})
  /\ (input.label = "bad-source" =>
       current.status = "not-published" /\ current.reason = "invalid-price-binding"
       /\ Publication(current) = {})
  /\ (input.label = "bad-interval" =>
       current.status = "not-published" /\ current.reason = "invalid-price-interval"
       /\ Publication(current) = {})
  /\ (input.label = "query-after-observation" =>
       current.status = "not-published" /\ current.reason = "invalid-price-instant"
       /\ Publication(current) = {})
  /\ (input.label = "price-after-observation" =>
       current.status = "not-published" /\ current.reason = "invalid-price-interval"
       /\ Publication(current) = {})
  /\ (input.label = "expired-interval" =>
       current = Outcome(ThroughputId, "not-published", NULL, NULL, "invalid-price-interval")
       /\ Publication(current) = {})

AcceptedIdsRemainIsolated ==
  /\ (input.label = "throughput" =>
       current = Outcome(ThroughputId, "priced", 375, 7500000, "exact-component"))
  /\ (input.label = "iops" =>
       current = Outcome(IopsId, "priced", 2000, 10000000, "exact-component"))

BoundaryOutcomes ==
  /\ (input.label = "at-provisioned" => current.status = "not-published")
  /\ (input.label = "above-provisioned" =>
       current = Outcome(ThroughputId, "priced", 1, 7, "exact-component"))
  /\ (input.label = "at-observed" => current.status = "priced")
  /\ (input.label = "at-observed-iops" => current.status = "priced")
  /\ (input.label = "above-observed" => current.status = "not-published")

\* Canonical equivalents: AssessmentSavingsEbsWaste NotReachedHappy covers
\* the two ID witnesses; NotReachedAdverse covers unknown followed by active;
\* NotReachedEdge covers the provisioned/observed boundaries.  This projection
\* adds the deployed provenance and effective-interval controls that the
\* canonical evidence model does not yet represent.
NotReachedThroughput ==
  ~("throughput" \in seen /\ current.status = "priced"
    /\ current.id = ThroughputId /\ current.excess = 375
    /\ current.savings = 7500000)
NotReachedIops ==
  ~("iops" \in seen /\ current.status = "priced"
    /\ current.id = IopsId /\ current.excess = 2000
    /\ current.savings = 10000000)
NotReachedAdverseAfterSuccess ==
  ~("throughput" \in seen /\ previous.label = "missing-observation"
    /\ input.label = "active" /\ current.status = "not-published"
    /\ current.id = ThroughputId /\ current.savings = NULL)
NotReachedNoMatchAfterSuccess ==
  ~({"throughput", "at-provisioned", "at-observed", "at-observed-iops",
      "above-provisioned", "above-observed"} \subseteq seen
    /\ previous.label = "above-observed" /\ input.label = "active"
    /\ current.status = "not-published" /\ current.savings = NULL)
NotReachedEdge ==
  ~({"at-provisioned", "at-observed", "above-provisioned"} \subseteq seen
    /\ previous.label = "at-observed" /\ input.label = "above-provisioned"
    /\ current.status = "priced" /\ current.excess = 1 /\ current.savings = 7)

ReachedControlAdversaries ==
  {"bad-subject", "bad-scope", "bad-source", "bad-interval",
   "query-after-observation", "price-after-observation", "expired-interval"}
    \subseteq seen
\* Legacy Safety config name: its expected violation witnesses that all
\* adverse deployed-control cases are reachable.  DeployedSafety is the real
\* safety invariant and remains true for those projected unknown outcomes.
Safety == ~ReachedControlAdversaries
=============================================================================
