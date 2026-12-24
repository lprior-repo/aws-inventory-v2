---- MODULE AssessmentSavingsEbsWaste ----
EXTENDS Naturals, Integers, FiniteSets

NULL == -1
ThroughputId == "webs03.excess_gp3_throughput"
IopsId == "webs03.excess_gp3_iops"
Ids == {ThroughputId, IopsId}
Statuses == {"priced", "unpriced", "below", "excluded-protection", "excluded-retention", "unknown"}
Reasons == {"exact-component", "no-proven-rate", "quantity-mismatch", "missing-required", "ineligible", "missing-observation", "missing-interval", "insufficient-lookback", "invalid", "invalid-price-binding", "unknown-scope", "unknown-protection", "unknown-retention", "protection", "retention", "below"}
Threshold(id) == IF id = ThroughputId THEN 125 ELSE 3000
ExpectedUnit(id) == IF id = ThroughputId THEN "MiBs" ELSE "IOPS"

Evidence(id, kind, config, metric, unit, provisioned, observed, lookback, scope, protection, retention, priceQuantity, monthlyMicros, subject, priceSubject, priceScope, priceSource) ==
  [id |-> id, kind |-> kind, config |-> config, metric |-> metric, unit |-> unit,
   provisioned |-> provisioned, observed |-> observed, lookback |-> lookback,
   scope |-> scope, protection |-> protection, retention |-> retention,
   priceQuantity |-> priceQuantity, monthlyMicros |-> monthlyMicros,
   subject |-> subject, priceSubject |-> priceSubject,
   priceScope |-> priceScope, priceSource |-> priceSource]

Outcome(id, status, excess, savings, reason) ==
  [id |-> id, status |-> status, excess |-> excess, savings |-> savings, reason |-> reason]

\* Savings CSV projection follows RedactionPolicy cost consent. Unknown and
\* unpriced outcomes never become zero-cost claims.
CSVAmount(outcome, consent) ==
  IF consent /\ outcome.status = "priced" THEN outcome.savings ELSE NULL

\* observed is the maximum dimension utilization over the complete lookback.
\* monthlyMicros is a proven total for priceQuantity, never a hygiene-flag saving.
ValidT == Evidence(ThroughputId, "gp3", "config", "cloudwatch", "MiBs", 500, 120, 30, "known", "unprotected", "none", 375, 7500000, "vol-t", "vol-t", "known", "price-storage")
ValidI == Evidence(IopsId, "gp3", "config", "cloudwatch", "IOPS", 5000, 2900, 30, "known", "unprotected", "none", 2000, 10000000, "vol-i", "vol-i", "known", "price-storage")
MissingFieldT == [ValidT EXCEPT !.kind = "missing"]
MissingObservationI == [ValidI EXCEPT !.observed = -1]
ShortLookbackT == [ValidT EXCEPT !.lookback = 29]
UnknownScopeI == [ValidI EXCEPT !.scope = "unknown"]
ActiveT == [ValidT EXCEPT !.observed = 126]
ActiveI == [ValidI EXCEPT !.observed = 3001]
ProtectedI == [ValidI EXCEPT !.protection = "protected"]
RetainedT == [ValidT EXCEPT !.retention = "retained"]
MissingPriceT == [ValidT EXCEPT !.priceQuantity = -1, !.monthlyMicros = -1]
MismatchedPriceI == [ValidI EXCEPT !.priceQuantity = 1999]
MismatchedPriceSubjectT == [ValidT EXCEPT !.priceSubject = "vol-other"]
MismatchedPriceScopeI == [ValidI EXCEPT !.priceScope = "other-scope"]
AtProvisionedT == [ValidT EXCEPT !.provisioned = 125, !.priceQuantity = 0, !.monthlyMicros = 0]
AboveProvisionedT == [ValidT EXCEPT !.provisioned = 126, !.priceQuantity = 1, !.monthlyMicros = 7]
AtObservedT == [ValidT EXCEPT !.observed = 125]
AboveObservedT == [ValidT EXCEPT !.observed = 126]
AtObservedI == [ValidI EXCEPT !.observed = 3000]

Inputs == {ValidT, ValidI, MissingFieldT, MissingObservationI, ShortLookbackT,
  UnknownScopeI, ActiveT, ActiveI, ProtectedI, RetainedT, MissingPriceT,
  MismatchedPriceI, MismatchedPriceSubjectT, MismatchedPriceScopeI,
  AtProvisionedT, AboveProvisionedT, AtObservedT, AboveObservedT, AtObservedI}

MissingRequired(e) ==
  \/ e.kind = "missing" \/ e.config = "missing" \/ e.metric = "missing" \/ e.unit = "missing"
Eligible(e) ==
  /\ e.kind = "gp3" /\ e.config = "config" /\ e.metric = "cloudwatch"
  /\ e.unit = ExpectedUnit(e.id)
InvalidPrice(e) ==
  ~((e.priceQuantity = -1 /\ e.monthlyMicros = -1) \/
    (e.priceQuantity >= 0 /\ e.monthlyMicros >= 0))
\* A quantity alone is not price evidence: the resolved component must be
\* bound to this subject, this complete scope, and the storage price source.
PriceBound(e) ==
  /\ e.priceSubject = e.subject
  /\ e.priceScope = e.scope
  /\ e.priceSource = "price-storage"
Excess(e) == e.provisioned - Threshold(e.id)

Assess(e) ==
  IF MissingRequired(e) THEN Outcome(e.id, "unknown", NULL, NULL, "missing-required")
  ELSE IF ~Eligible(e) THEN Outcome(e.id, "unknown", NULL, NULL, "ineligible")
  ELSE IF e.observed = -1 THEN Outcome(e.id, "unknown", NULL, NULL, "missing-observation")
  ELSE IF e.lookback = -1 THEN Outcome(e.id, "unknown", NULL, NULL, "missing-interval")
  ELSE IF e.provisioned < 0 \/ e.observed < 0 \/ InvalidPrice(e)
    THEN Outcome(e.id, "unknown", NULL, NULL, "invalid")
  ELSE IF e.lookback < 30 THEN Outcome(e.id, "unknown", NULL, NULL, "insufficient-lookback")
  ELSE IF e.scope = "unknown" THEN Outcome(e.id, "unknown", NULL, NULL, "unknown-scope")
  ELSE IF e.protection = "unknown" THEN Outcome(e.id, "unknown", NULL, NULL, "unknown-protection")
  ELSE IF e.retention = "unknown" THEN Outcome(e.id, "unknown", NULL, NULL, "unknown-retention")
  ELSE IF e.protection = "protected" THEN Outcome(e.id, "excluded-protection", NULL, NULL, "protection")
  ELSE IF e.retention = "retained" THEN Outcome(e.id, "excluded-retention", NULL, NULL, "retention")
  ELSE IF e.provisioned <= Threshold(e.id) \/ e.observed > Threshold(e.id)
    THEN Outcome(e.id, "below", NULL, NULL, "below")
  ELSE IF e.priceQuantity # -1 /\ ~PriceBound(e)
    THEN Outcome(e.id, "unknown", NULL, NULL, "invalid-price-binding")
  ELSE IF e.priceQuantity = -1
    THEN Outcome(e.id, "unpriced", Excess(e), NULL, "no-proven-rate")
  ELSE IF e.priceQuantity # Excess(e)
    THEN Outcome(e.id, "unpriced", Excess(e), NULL, "quantity-mismatch")
  ELSE Outcome(e.id, "priced", Excess(e), e.monthlyMicros, "exact-component")

Publication(o) ==
  IF o.status \in {"below", "excluded-protection", "excluded-retention"} THEN {} ELSE {o}

MissingEvidence(e) ==
  \/ MissingRequired(e) \/ e.observed = -1 \/ e.lookback = -1 \/ e.lookback < 30
  \/ e.scope = "unknown" \/ e.protection = "unknown" \/ e.retention = "unknown"
ActiveValid(e) ==
  /\ Eligible(e) /\ e.provisioned >= 0 /\ e.observed > Threshold(e.id)
  /\ e.lookback >= 30 /\ e.scope = "known"
  /\ e.protection = "unprotected" /\ e.retention = "none" /\ ~InvalidPrice(e)
PricedInputValid(e) ==
  /\ Eligible(e) /\ e.provisioned > Threshold(e.id)
  /\ e.observed >= 0 /\ e.observed <= Threshold(e.id) /\ e.lookback >= 30
  /\ e.scope = "known" /\ e.protection = "unprotected" /\ e.retention = "none"
  /\ PriceBound(e)
  /\ e.priceQuantity = Excess(e) /\ e.monthlyMicros >= 0

VARIABLES input, previous, current, csvAmount, costConsent, steps,
  seenThroughput, seenIops, seenUnknown, seenActive, seenAtProvisioned,
  seenAtObserved, seenAbove
vars == <<input, previous, current, csvAmount, costConsent, steps,
  seenThroughput, seenIops, seenUnknown, seenActive, seenAtProvisioned,
  seenAtObserved, seenAbove>>

Init ==
  /\ input = ValidT /\ previous = ValidT /\ current = Assess(ValidT)
  /\ costConsent = TRUE /\ csvAmount = CSVAmount(current, costConsent) /\ steps = 0
  /\ seenThroughput = TRUE /\ seenIops = FALSE /\ seenUnknown = FALSE /\ seenActive = FALSE
  /\ seenAtProvisioned = FALSE /\ seenAtObserved = FALSE /\ seenAbove = FALSE

Next ==
  \/ /\ steps < 6
     /\ \E e \in Inputs: \E consent \in BOOLEAN:
          LET o == Assess(e) IN
            /\ previous' = input /\ input' = e /\ current' = o
            /\ costConsent' = consent /\ csvAmount' = CSVAmount(o, consent)
            /\ steps' = steps + 1
            /\ seenThroughput' = (seenThroughput \/ (e = ValidT /\ o.status = "priced"))
            /\ seenIops' = (seenIops \/ (e = ValidI /\ o.status = "priced"))
            /\ seenUnknown' = (seenUnknown \/ o.status = "unknown")
            /\ seenActive' = (seenActive \/ (o.status = "below" /\ e.observed > Threshold(e.id)))
            /\ seenAtProvisioned' = (seenAtProvisioned \/ (e = AtProvisionedT))
            /\ seenAtObserved' = (seenAtObserved \/ (e = AtObservedT \/ e = AtObservedI))
            /\ seenAbove' = (seenAbove \/ (e = AboveProvisionedT))
  \/ /\ steps >= 6 /\ UNCHANGED vars

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ input \in Inputs /\ previous \in Inputs /\ current = Assess(input)
  /\ costConsent \in BOOLEAN /\ csvAmount \in Nat \cup {NULL}
  /\ steps \in 0..6 /\ current.id \in Ids /\ current.status \in Statuses
  /\ current.reason \in Reasons
  /\ current.excess \in Int \cup {NULL} /\ current.savings \in Nat \cup {NULL}
  /\ seenThroughput \in BOOLEAN /\ seenIops \in BOOLEAN
  /\ seenUnknown \in BOOLEAN /\ seenActive \in BOOLEAN
  /\ seenAtProvisioned \in BOOLEAN /\ seenAtObserved \in BOOLEAN /\ seenAbove \in BOOLEAN
CurrentMatchesInput == current = Assess(input)
NoUnverifiedSavings ==
  /\ (current.status = "priced" =>
       PricedInputValid(input) /\ current.excess = Excess(input) /\ current.savings = input.monthlyMicros)
  /\ (current.status # "priced" => current.savings = NULL)
PublishedSavingsMatchConsent == csvAmount = CSVAmount(current, costConsent)
OutputNeverHasUnverifiedAmount ==
  /\ (costConsent = FALSE => csvAmount = NULL)
  /\ (current.status # "priced" => csvAmount = NULL)
NoStalePricedOutput ==
  /\ (costConsent = FALSE => csvAmount = NULL)
  /\ (current.status = "priced" =>
       PricedInputValid(input) /\ current.savings = input.monthlyMicros)
  /\ (current.status # "priced" => csvAmount = NULL /\ current.savings = NULL)
MissingEvidenceUnknown ==
  MissingEvidence(input) =>
    /\ current.status = "unknown" /\ current.excess = NULL /\ current.savings = NULL
ActiveCounterexampleNoMatch ==
  ActiveValid(input) =>
    /\ current.status = "below" /\ current.savings = NULL /\ Publication(current) = {}
ExclusionsPublishNothing ==
  current.status \in {"below", "excluded-protection", "excluded-retention"} =>
    /\ current.savings = NULL /\ Publication(current) = {}
OnePublicationPerSubjectAndId == Cardinality(Publication(current)) <= 1
AcceptedIdsRemainIsolated ==
  /\ (input = ValidT => current = Outcome(ThroughputId, "priced", 375, 7500000, "exact-component"))
  /\ (input = ValidI => current = Outcome(IopsId, "priced", 2000, 10000000, "exact-component"))
BoundaryOutcomes ==
  /\ (input = AtProvisionedT => current.status = "below")
  /\ (input = AboveProvisionedT => current = Outcome(ThroughputId, "priced", 1, 7, "exact-component"))
  /\ (input = AtObservedT => current.status = "priced")
  /\ (input = AboveObservedT => current.status = "below")
  /\ (input = AtObservedI => current.status = "priced")
  /\ (input = ProtectedI => current.status = "excluded-protection")
  /\ (input = RetainedT => current.status = "excluded-retention")
UnpricedReasonsRemainExplicit ==
  /\ (input = MissingPriceT =>
       current = Outcome(ThroughputId, "unpriced", 375, NULL, "no-proven-rate"))
  /\ (input = MismatchedPriceI =>
       current = Outcome(IopsId, "unpriced", 2000, NULL, "quantity-mismatch"))
PriceEvidenceBound ==
  /\ (current.status = "priced" => PriceBound(input))
  /\ (input = MismatchedPriceSubjectT =>
       current = Outcome(ThroughputId, "unknown", NULL, NULL, "invalid-price-binding"))
  /\ (input = MismatchedPriceScopeI =>
       current = Outcome(IopsId, "unknown", NULL, NULL, "invalid-price-binding"))

ReachedHappy == seenThroughput /\ seenIops
ReachedAdverse ==
  seenThroughput /\ seenUnknown /\ seenActive /\
  current.status = "below" /\ current.savings = NULL /\ Publication(current) = {}
ReachedEdge ==
  seenAtProvisioned /\ seenAtObserved /\ seenAbove /\
  previous = input /\ input = AboveProvisionedT /\
  current.status = "priced" /\ Cardinality(Publication(current)) = 1
NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedEdge == ~ReachedEdge
====
