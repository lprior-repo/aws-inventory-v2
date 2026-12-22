---------------------------- MODULE AssessmentWebs03 ----------------------------
EXTENDS Naturals, Integers, FiniteSets, Sequences

CONSTANT ThresholdThroughput, ThresholdIops, LookbackDays

NULL == -1
ThroughputId == "webs03.excess_gp3_throughput"
IopsId == "webs03.excess_gp3_iops"
Ids == {ThroughputId, IopsId}

CanonicalConfiguration ==
  /\ ThresholdThroughput = 125
  /\ ThresholdIops = 3000
  /\ LookbackDays = 30

Witness(label, id,
        subject, scope, priceSubject, priceScope, priceSource,
        pricedQuantity, monthlyMicros, queryAt, observedAt, intervalStart, intervalEnd) ==
  [label |-> label, id |-> id,
   subject |-> subject, scope |-> scope,
   priceSubject |-> priceSubject, priceScope |-> priceScope,
   priceSource |-> priceSource, pricedQuantity |-> pricedQuantity,
   monthlyMicros |-> monthlyMicros, queryAt |-> queryAt, observedAt |-> observedAt,
   capacityStart |-> intervalStart, capacityEnd |-> intervalEnd,
   iopsStart |-> intervalStart, iopsEnd |-> intervalEnd,
   throughputStart |-> intervalStart, throughputEnd |-> intervalEnd,
   provisioned |-> IF id = ThroughputId THEN 500 ELSE 5000,
   observed |-> IF id = ThroughputId THEN 120 ELSE 2900,
   lookbackDays |-> 30, volumeKind |-> "gp3", configSource |-> "config",
   metricSource |-> "cloudwatch",
   unit |-> IF id = ThroughputId THEN "mibs" ELSE "iops",
   dependencyScope |-> "known", protection |-> "unprotected", retention |-> "none",
   expectedExcess |-> IF id = ThroughputId THEN 375 ELSE 2000,
   expectedSavings |-> IF id = ThroughputId THEN 7500000 ELSE 10000000]

ValidT == Witness("throughput", ThroughputId,
  "vol-t", "scope-t", "vol-t", "scope-t", "price-storage",
  375, 7500000, 90, 100, 0, NULL)
ValidI == Witness("iops", IopsId,
  "vol-i", "scope-i", "vol-i", "scope-i", "price-storage",
  2000, 10000000, 90, 100, 0, NULL)

MissingObservationT == [ValidT EXCEPT
  !.label = "missing-observation", !.observed = NULL,
  !.pricedQuantity = -1, !.monthlyMicros = -1]
MissingIntervalT == [ValidT EXCEPT
  !.label = "missing-interval", !.lookbackDays = 0,
  !.pricedQuantity = -1, !.monthlyMicros = -1]
MissingScopeT == [ValidT EXCEPT
  !.label = "missing-scope", !.dependencyScope = "unknown",
  !.pricedQuantity = -1, !.monthlyMicros = -1]
MissingObservationI == [ValidI EXCEPT
  !.label = "missing-observation-iops", !.observed = NULL,
  !.pricedQuantity = -1, !.monthlyMicros = -1]
MissingIntervalI == [ValidI EXCEPT
  !.label = "missing-interval-iops", !.lookbackDays = 0,
  !.pricedQuantity = -1, !.monthlyMicros = -1]
MissingScopeI == [ValidI EXCEPT
  !.label = "missing-scope-iops", !.dependencyScope = "unknown",
  !.pricedQuantity = -1, !.monthlyMicros = -1]
ActiveT == [ValidT EXCEPT !.label = "active", !.observed = 126,
  !.pricedQuantity = -1, !.monthlyMicros = -1]
ActiveI == [ValidI EXCEPT !.label = "active-iops", !.observed = 3001,
  !.pricedQuantity = -1, !.monthlyMicros = -1]
ActiveObservedT == [ValidT EXCEPT !.label = "active-observed", !.observed = 126,
  !.pricedQuantity = -1, !.monthlyMicros = -1]
ActiveObservedI == [ValidI EXCEPT !.label = "active-observed-iops", !.observed = 3001,
  !.pricedQuantity = -1, !.monthlyMicros = -1]
AtProvisionedT == [ActiveT EXCEPT !.label = "at-provisioned", !.provisioned = 125]
AboveObservedT == [ActiveT EXCEPT !.label = "above-observed"]
AtObservedT == [ValidT EXCEPT !.label = "at-observed", !.observed = 125]
AtObservedI == [ValidI EXCEPT !.label = "at-observed-iops", !.observed = 3000]
AboveProvisionedT == [ValidT EXCEPT
  !.label = "above-provisioned", !.provisioned = 126,
  !.pricedQuantity = 1, !.monthlyMicros = 7]
MissingPriceT == [ValidT EXCEPT
  !.label = "missing-price",
  !.pricedQuantity = -1, !.monthlyMicros = -1]
MismatchedPriceI == [ValidI EXCEPT
  !.label = "quantity-mismatch", !.pricedQuantity = 1999,
  !.monthlyMicros = -1]
ProtectedT == [ValidT EXCEPT !.label = "protected", !.protection = "protected"]
RetainedI == [ValidI EXCEPT !.label = "retained", !.retention = "retained"]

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


Outcome(id, status, excess, savings, reason) ==
  [id |-> id, status |-> status, excess |-> excess,
   savings |-> savings, reason |-> reason]

ProvenanceBound(e) ==
  /\ e.priceSubject = e.subject
  /\ e.priceScope = e.scope
  /\ e.priceSource = "price-storage"

QuantityBound(e) ==
  /\ e.pricedQuantity = e.provisioned -
       (IF e.id = ThroughputId THEN ThresholdThroughput ELSE ThresholdIops)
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

Project(e) ==
  LET threshold == IF e.id = ThroughputId THEN ThresholdThroughput ELSE ThresholdIops
      eligibleUnit == IF e.id = ThroughputId THEN "mibs" ELSE "iops"
      evidenceValid ==
        /\ e.volumeKind = "gp3"
        /\ e.configSource = "config"
        /\ e.metricSource = "cloudwatch"
        /\ e.unit = eligibleUnit
        /\ e.lookbackDays >= LookbackDays
        /\ e.dependencyScope = "known"
        /\ e.protection # "unknown"
        /\ e.retention # "unknown"
        /\ e.provisioned >= 0
        /\ e.observed # NULL
        /\ e.observed >= 0
  IN
    IF e.protection = "protected"
    THEN Outcome(e.id, "not-published", NULL, NULL, "protected")
    ELSE IF e.retention = "retained"
    THEN Outcome(e.id, "not-published", NULL, NULL, "retained")
    ELSE IF e.protection = "unknown"
    THEN Outcome(e.id, "unknown", NULL, NULL, "unknown-protection")
    ELSE IF e.retention = "unknown"
    THEN Outcome(e.id, "unknown", NULL, NULL, "unknown-retention")
    ELSE IF ~evidenceValid
    THEN Outcome(e.id, "unknown", NULL, NULL,
      IF e.volumeKind # "gp3" THEN "ineligible-kind"
      ELSE IF e.configSource # "config" THEN "missing-config"
      ELSE IF e.metricSource # "cloudwatch" THEN "missing-metric-source"
      ELSE IF e.unit # eligibleUnit THEN "unit-mismatch"
      ELSE IF e.lookbackDays < LookbackDays THEN "missing-interval"
      ELSE IF e.dependencyScope # "known" THEN "missing-scope"
      ELSE IF e.provisioned < 0 THEN "invalid-evidence"
      ELSE IF e.observed = NULL THEN "missing-observation"
      ELSE "invalid-evidence")
    ELSE IF e.provisioned <= threshold
    THEN Outcome(e.id, "not-published", NULL, NULL, "at-or-below-provisioned")
    ELSE IF e.observed > threshold
    THEN Outcome(e.id, "not-published", NULL, NULL, "below")
    ELSE IF e.pricedQuantity = -1 /\ e.monthlyMicros = -1
    THEN Outcome(e.id, "unpriced", e.provisioned - threshold, NULL, "no-proven-rate")
    ELSE IF e.pricedQuantity >= 0 /\ e.pricedQuantity # e.provisioned - threshold
    THEN Outcome(e.id, "unpriced", e.provisioned - threshold, NULL, "quantity-mismatch")
    ELSE IF ~DeploymentValid(e)
    THEN Outcome(e.id, "not-published", NULL, NULL, ProjectionReason(e))
    ELSE IF e.pricedQuantity # e.provisioned - threshold
    THEN Outcome(e.id, "unpriced", e.provisioned - threshold, NULL, "quantity-mismatch")
    ELSE Outcome(e.id, "priced", e.provisioned - threshold, e.monthlyMicros, "exact-component")

Publication(o) ==
  IF o.status \in {"priced", "unpriced", "unknown"} THEN {o} ELSE {}

ScenarioInputs == <<
  [AtProvisionedT EXCEPT !.label = "initial"], ValidT, MissingObservationT, ValidT, MissingIntervalT, ValidT, MissingScopeT,
  ValidT, ActiveObservedT, ValidT, ActiveT,
  ValidI, MissingObservationI, ValidI, MissingIntervalI, ValidI, MissingScopeI,
  ValidI, ActiveObservedI, ValidI, ActiveI,
  AtProvisionedT, AboveObservedT, AtObservedT, AboveProvisionedT, AtObservedI,
  MissingPriceT, MismatchedPriceI, ProtectedT, RetainedI,
  BadSubjectT, BadScopeI, BadSourceT, BadIntervalT, QueryAfterObservationT,
  PriceAfterObservationT, ExpiredIntervalT
>>
Inputs == {ScenarioInputs[index] : index \in 1..Len(ScenarioInputs)}

VARIABLE scenarioIndex
vars == <<scenarioIndex>>
input == ScenarioInputs[scenarioIndex]

AfterPreviousId == IF scenarioIndex = 1 THEN "" ELSE ScenarioInputs[scenarioIndex - 1].id
AfterPreviousLabel == IF scenarioIndex = 1 THEN "" ELSE ScenarioInputs[scenarioIndex - 1].label

current == Project(input)

ThroughputWitnessVisited == input.label = "throughput"
IopsWitnessVisited == input.label = "iops"


Init ==
  /\ scenarioIndex = 1

Next ==
  /\ scenarioIndex <= Len(ScenarioInputs)
  /\ scenarioIndex' = IF scenarioIndex = Len(ScenarioInputs) THEN scenarioIndex ELSE scenarioIndex + 1

Spec == Init /\ [][Next]_vars

ProjectionStatuses == {"priced", "unpriced", "unknown", "not-published"}
ProjectionReasons == {"exact-component", "missing-observation", "missing-interval",
  "missing-scope", "below", "no-proven-rate", "quantity-mismatch", "invalid-price-binding",
  "invalid-price-instant", "invalid-price-interval", "ineligible-kind", "unit-mismatch",
  "invalid-evidence", "at-or-below-provisioned", "protected", "retained",
  "missing-config", "missing-metric-source", "unknown-protection", "unknown-retention"}

TypeOK ==
  /\ CanonicalConfiguration
  /\ input \in Inputs
  /\ scenarioIndex \in 1..Len(ScenarioInputs)
  /\ input.id \in Ids
  /\ input.provisioned \in Int
  /\ input.observed \in (Int \cup {NULL})
  /\ input.lookbackDays \in Nat
  /\ input.volumeKind \in {"gp3", "other"}
  /\ input.configSource \in {"config", "other"}
  /\ input.metricSource \in {"cloudwatch", "other"}
  /\ input.unit \in {"mibs", "iops", "other"}
  /\ input.dependencyScope \in {"known", "unknown"}
  /\ input.protection \in {"unprotected", "protected", "unknown"}
  /\ input.retention \in {"none", "retained", "unknown"}
  /\ current.id \in Ids
  /\ current.status \in ProjectionStatuses
  /\ current.reason \in ProjectionReasons
  /\ current.excess \in (Int \cup {NULL})
  /\ current.savings \in (Nat \cup {NULL})
  /\ input.pricedQuantity \in Int
  /\ input.monthlyMicros \in (Int \cup {NULL})

CurrentMatchesInput == current = Project(input)

DeployedSafety ==
  /\ current = Project(input)
  /\ (current.status = "priced" =>
       DeploymentValid(input)
       /\ current.excess = input.provisioned -
           (IF input.id = ThroughputId THEN ThresholdThroughput ELSE ThresholdIops)
       /\ input.observed <=
           (IF input.id = ThroughputId THEN ThresholdThroughput ELSE ThresholdIops)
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
       current = Outcome(ThroughputId, "priced", input.expectedExcess, input.expectedSavings, "exact-component"))
  /\ (input.label = "iops" =>
       current = Outcome(IopsId, "priced", input.expectedExcess, input.expectedSavings, "exact-component"))
  /\ (input.label = "active-observed" =>
       current = Outcome(ThroughputId, "not-published", NULL, NULL, "below"))
  /\ (input.label = "missing-observation" =>
       current = Outcome(ThroughputId, "unknown", NULL, NULL, "missing-observation"))
  /\ (input.label = "active" =>
       current = Outcome(ThroughputId, "not-published", NULL, NULL, "below"))

BoundaryOutcomes ==
  /\ (input.label = "at-provisioned" => current.status = "not-published")
  /\ (input.label = "above-provisioned" =>
       current = Outcome(ThroughputId, "priced", 1, 7, "exact-component"))
  /\ (input.label = "at-observed" => current.status = "priced")
  /\ (input.label = "at-observed-iops" => current.status = "priced")
  /\ (input.label = "above-observed" => current.status = "not-published")

NotReachedThroughput == ~ThroughputWitnessVisited
NotReachedIops == ~IopsWitnessVisited
NotReachedAdverseAfterSuccess ==
  ~(\E adverse \in {MissingObservationT, MissingIntervalT, MissingScopeT,
                    MissingObservationI, MissingIntervalI, MissingScopeI}:
      AfterPreviousLabel \in {"throughput", "iops"}
      /\ input = adverse
      /\ input.id = AfterPreviousId
      /\ current.status = "unknown"
      /\ current.savings = NULL
      /\ current.excess = NULL)
NotReachedNoMatchAfterSuccess ==
  ~(\E active \in {ActiveObservedT, ActiveObservedI}:
      AfterPreviousLabel \in {"throughput", "iops"}
      /\ input = active
      /\ input.id = AfterPreviousId
      /\ current.status = "not-published"
      /\ current.savings = NULL
      /\ current.excess = NULL)
NotReachedEdge ==
  ~(AfterPreviousLabel = "at-observed" /\ input.label = "above-provisioned"
    /\ current.status = "priced" /\ current.excess = 1 /\ current.savings = 7)

ReachedControlAdversaries == input.label = "expired-interval"

Safety == ~ReachedControlAdversaries
=============================================================================
