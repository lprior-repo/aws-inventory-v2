---- MODULE Wdynamodb03 ----
EXTENDS Naturals, Integers, FiniteSets
CONSTANT Scenario
Scenarios == {"billing", "missing-rate", "negative-rate-delta", "missing-interval", "missing-scope", "missing-demand", "active-demand", "active-mode", "threshold", "duplicate", "mismatched-quantity", "negative-quantity", "negative-premium-provisioned", "negative-premium-on-demand"}
MonthlyHours == 720
Ids == {"autoscaling_minimum_premium", "provisioned_vs_on_demand"}
VARIABLES phase, checkId, deployed, provisioned, intervalKnown, scopeKnown,
          demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
          intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
          resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity,
          provisionedRequests, onDemandRequests
vars == <<phase, checkId, deployed, provisioned, intervalKnown, scopeKnown,
          demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
          intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
          resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity,
          provisionedRequests, onDemandRequests>>
Init ==
  /\ phase = "ready"
  /\ checkId = IF Scenario \in {"billing", "threshold", "mismatched-quantity", "negative-quantity", "negative-rate-delta"} THEN "provisioned_vs_on_demand" ELSE "autoscaling_minimum_premium"
  /\ deployed = TRUE
  /\ provisioned = TRUE
  /\ intervalKnown = Scenario # "missing-interval"
  /\ scopeKnown = Scenario # "missing-scope"
  /\ demandKnown = Scenario # "missing-demand"
  /\ costsKnown = Scenario \in {"billing", "threshold", "mismatched-quantity", "negative-quantity", "negative-rate-delta"}
  /\ readMin = IF Scenario = "threshold" THEN 5 ELSE 3
  /\ writeMin = IF Scenario = "threshold" THEN 5 ELSE 3
  /\ readDemand = IF Scenario = "active-demand" THEN readMin ELSE IF Scenario = "threshold" THEN 0 ELSE 1
  /\ writeDemand = IF Scenario = "active-demand" THEN writeMin ELSE IF Scenario = "threshold" THEN 0 ELSE 1
  /\ intervalHours = IF Scenario \in {"billing", "threshold", "negative-quantity"} THEN 720 ELSE 24
  /\ rateKnown = FALSE
  /\ quantityComparable = Scenario # "mismatched-quantity"
  /\ provisionedCost = IF Scenario = "threshold" THEN 20 ELSE IF Scenario = "negative-rate-delta" THEN 80 ELSE IF Scenario \in {"billing", "mismatched-quantity", "negative-quantity"} THEN 100 ELSE 0
  /\ onDemandCost = IF Scenario = "threshold" THEN 10 ELSE IF Scenario = "negative-rate-delta" THEN 100 ELSE IF Scenario \in {"billing", "mismatched-quantity", "negative-quantity"} THEN 80 ELSE 0
  /\ rateDelta = IF Scenario = "threshold" THEN 10 ELSE IF Scenario = "negative-rate-delta" THEN -20 ELSE IF Scenario \in {"billing", "mismatched-quantity", "negative-quantity"} THEN 20 ELSE 0
  /\ billingQuantity = IF Scenario = "negative-quantity" THEN -1 ELSE IF Scenario \in {"billing", "threshold", "mismatched-quantity", "negative-rate-delta"} THEN 1 ELSE 0
  /\ provisionedRequests = IF Scenario = "negative-premium-provisioned" THEN -1 ELSE 2
  /\ onDemandRequests = IF Scenario = "negative-premium-on-demand" THEN -1 ELSE 2
  /\ candidates = IF Scenario = "duplicate" THEN {"autoscaling_minimum_premium", "provisioned_vs_on_demand"} ELSE {checkId}
  /\ resultId = "none"
  /\ savings = 0
  /\ evidenceValid = FALSE
  /\ stale = FALSE
  /\ duplicateCount = IF Scenario = "duplicate" THEN 2 ELSE 1
monthlyBillingDelta == rateDelta * billingQuantity * MonthlyHours \div intervalHours
EligibleBilling ==
  deployed /\ provisioned /\ intervalKnown /\ scopeKnown /\ costsKnown
  /\ quantityComparable /\ billingQuantity >= 0
  /\ rateDelta > 0 /\ billingQuantity > 0
  /\ intervalHours > 0 /\ monthlyBillingDelta >= 10
Evaluate ==
  /\ phase = "ready"
  /\ resultId' = checkId
  /\ evidenceValid' = intervalKnown /\ scopeKnown
     /\ (IF checkId = "autoscaling_minimum_premium" THEN demandKnown /\ provisionedRequests >= 0 /\ onDemandRequests >= 0 ELSE costsKnown /\ quantityComparable /\ billingQuantity >= 0)
  /\ savings' = IF checkId = "provisioned_vs_on_demand" /\ EligibleBilling
       THEN monthlyBillingDelta ELSE 0
  /\ stale' = FALSE
  /\ phase' = "evaluated"
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
       intervalHours, rateKnown, provisionedCost, onDemandCost, candidates, duplicateCount, quantityComparable, rateDelta, billingQuantity, provisionedRequests, onDemandRequests>>
Publish ==
  /\ phase = "evaluated"
  /\ phase' = "published"
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
       intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
       resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity, provisionedRequests, onDemandRequests>>
Next == Evaluate \/ Publish
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"ready", "evaluated", "published"}
  /\ checkId \in Ids /\ resultId \in Ids \/ {"none"}
  /\ candidates \subseteq Ids /\ duplicateCount \in 1..2
  /\ savings \in Nat /\ deployed \in BOOLEAN /\ provisioned \in BOOLEAN
  /\ quantityComparable \in BOOLEAN /\ rateKnown \in BOOLEAN /\ rateDelta \in Int
  /\ billingQuantity \in Int /\ provisionedRequests \in Int /\ onDemandRequests \in Int
NoUnprovenSavings == savings > 0 => evidenceValid
NoWrongComponent == savings > 0 =>
  (checkId = "autoscaling_minimum_premium" => savings = 0)
  /\ (checkId = "provisioned_vs_on_demand" => savings = monthlyBillingDelta)
NoWrongIdOrStale == savings > 0 => resultId = checkId /\ ~stale /\ checkId \in candidates
DuplicateOnce == duplicateCount = 1 \/ (Scenario = "duplicate" /\ resultId = checkId)
ReachedHappy == Scenario = "billing" /\ phase = "published" /\ resultId = "provisioned_vs_on_demand" /\ intervalHours = 720 /\ savings = 20
ReachedAdverse == Scenario = "missing-demand" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedMissingRateAdverse == Scenario = "missing-rate" /\ phase = "published" /\ savings = 0 /\ evidenceValid /\ ~rateKnown
ReachedNegativeRateDelta == Scenario = "negative-rate-delta" /\ phase = "published" /\ savings = 0 /\ evidenceValid /\ rateDelta < 0
ReachedBoundary == Scenario = "threshold" /\ phase = "published" /\ resultId = "provisioned_vs_on_demand" /\ savings = 10
ReachedBilling == Scenario = "billing" /\ phase = "published" /\ resultId = "provisioned_vs_on_demand" /\ savings = 20
ReachedQuantityAdverse == Scenario = "mismatched-quantity" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedNegativeQuantityAdverse == Scenario = "negative-quantity" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedNegativePremiumProvisionedAdverse == Scenario = "negative-premium-provisioned" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedNegativePremiumOnDemandAdverse == Scenario = "negative-premium-on-demand" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedMissingIntervalAdverse == Scenario = "missing-interval" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedMissingScopeAdverse == Scenario = "missing-scope" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedActiveDemandAdverse == Scenario = "active-demand" /\ phase = "published" /\ savings = 0 /\ evidenceValid
NegativeBillingQuantityRejects == Scenario = "negative-quantity" => (phase = "published" => savings = 0 /\ ~evidenceValid)
NegativePremiumRequestsReject == Scenario \in {"negative-premium-provisioned", "negative-premium-on-demand"} => (phase = "published" => savings = 0 /\ ~evidenceValid)
NoPremiumWithoutRate == checkId = "autoscaling_minimum_premium" /\ ~rateKnown => savings = 0
NegativeBillingRateDeltaIsIneligible == Scenario = "negative-rate-delta" => (phase = "published" => savings = 0 /\ evidenceValid)
NotReachedQuantityAdverse == ~ReachedQuantityAdverse
NotReachedNegativeQuantityAdverse == ~ReachedNegativeQuantityAdverse
NotReachedNegativePremiumProvisionedAdverse == ~ReachedNegativePremiumProvisionedAdverse
NotReachedNegativePremiumOnDemandAdverse == ~ReachedNegativePremiumOnDemandAdverse
NotReachedMissingIntervalAdverse == ~ReachedMissingIntervalAdverse
NotReachedMissingScopeAdverse == ~ReachedMissingScopeAdverse
NotReachedActiveDemandAdverse == ~ReachedActiveDemandAdverse
NotReachedMissingRateAdverse == ~ReachedMissingRateAdverse
NotReachedNegativeRateDelta == ~ReachedNegativeRateDelta
NotReachedHappy == ~ReachedHappy
NotReachedBilling == ~ReachedBilling
NotReachedAdverse == ~ReachedAdverse
NotReachedBoundary == ~ReachedBoundary
====
