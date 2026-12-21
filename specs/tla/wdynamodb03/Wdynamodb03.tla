---- MODULE Wdynamodb03 ----
EXTENDS Naturals, Integers, FiniteSets
CONSTANT Scenario
Scenarios == {"premium", "billing", "missing-interval", "missing-scope", "missing-demand", "active-demand", "active-mode", "threshold", "duplicate", "mismatched-quantity", "negative-quantity", "negative-premium-provisioned", "negative-premium-on-demand"}
MonthlyHours == 720
Ids == {"autoscaling_minimum_premium", "provisioned_vs_on_demand"}
VARIABLES phase, checkId, deployed, provisioned, intervalKnown, scopeKnown,
          demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
          intervalHours, unitRate, provisionedCost, onDemandCost, candidates,
          resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity,
          provisionedRequests, onDemandRequests
vars == <<phase, checkId, deployed, provisioned, intervalKnown, scopeKnown,
          demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
          intervalHours, unitRate, provisionedCost, onDemandCost, candidates,
          resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity, provisionedRequests, onDemandRequests>>
Init ==
  /\ phase = "ready"
  /\ checkId = IF Scenario \in {"billing", "mismatched-quantity", "negative-quantity"} THEN "provisioned_vs_on_demand" ELSE "autoscaling_minimum_premium"
  /\ deployed = TRUE
  /\ provisioned = TRUE
  /\ intervalKnown = Scenario # "missing-interval"
  /\ scopeKnown = Scenario # "missing-scope"
  /\ demandKnown = Scenario # "missing-demand"
  /\ costsKnown = Scenario \in {"billing", "mismatched-quantity", "negative-quantity"}
  /\ readMin = IF Scenario = "threshold" THEN 5 ELSE 3
  /\ writeMin = IF Scenario = "threshold" THEN 5 ELSE 3
  /\ readDemand = IF Scenario = "active-demand" THEN readMin ELSE IF Scenario = "threshold" THEN 0 ELSE 1
  /\ writeDemand = IF Scenario = "active-demand" THEN writeMin ELSE IF Scenario = "threshold" THEN 0 ELSE 1
  /\ intervalHours = IF Scenario \in {"billing", "negative-quantity"} THEN 720 ELSE 24
  /\ unitRate = 1
  /\ quantityComparable = Scenario # "mismatched-quantity"
  /\ provisionedCost = IF Scenario \in {"billing", "mismatched-quantity", "negative-quantity"} THEN 100 ELSE 0
  /\ onDemandCost = IF Scenario \in {"billing", "mismatched-quantity", "negative-quantity"} THEN 80 ELSE 0
  /\ rateDelta = IF Scenario \in {"billing", "mismatched-quantity", "negative-quantity"} THEN 20 ELSE 0
  /\ billingQuantity = IF Scenario = "negative-quantity" THEN -1 ELSE IF Scenario \in {"billing", "mismatched-quantity"} THEN 1 ELSE 0
  /\ provisionedRequests = IF Scenario = "negative-premium-provisioned" THEN -1 ELSE 2
  /\ onDemandRequests = IF Scenario = "negative-premium-on-demand" THEN -1 ELSE 2
  /\ candidates = IF Scenario = "duplicate" THEN {"autoscaling_minimum_premium", "provisioned_vs_on_demand"} ELSE {checkId}
  /\ resultId = "none"
  /\ savings = 0
  /\ evidenceValid = FALSE
  /\ stale = FALSE
  /\ duplicateCount = IF Scenario = "duplicate" THEN 2 ELSE 1
EligiblePremium ==
  deployed /\ provisioned /\ intervalKnown /\ scopeKnown /\ demandKnown
  /\ readMin >= readDemand /\ writeMin >= writeDemand
  /\ provisionedRequests >= 0 /\ onDemandRequests >= 0
  /\ (readMin - readDemand + writeMin - writeDemand) * MonthlyHours * unitRate >= 10
  /\ intervalHours > 0 /\ unitRate > 0
EligibleBilling ==
  deployed /\ provisioned /\ intervalKnown /\ scopeKnown /\ costsKnown
  /\ quantityComparable /\ billingQuantity >= 0
  /\ rateDelta > 0 /\ billingQuantity > 0
  /\ rateDelta * billingQuantity >= 10
Evaluate ==
  /\ phase = "ready"
  /\ resultId' = checkId
  /\ evidenceValid' = intervalKnown /\ scopeKnown
     /\ (IF checkId = "autoscaling_minimum_premium" THEN demandKnown /\ provisionedRequests >= 0 /\ onDemandRequests >= 0 ELSE costsKnown /\ quantityComparable /\ billingQuantity >= 0)
  /\ savings' = IF checkId = "autoscaling_minimum_premium" /\ EligiblePremium
       THEN (readMin - readDemand + writeMin - writeDemand) * MonthlyHours * unitRate
       ELSE IF checkId = "provisioned_vs_on_demand" /\ EligibleBilling
       THEN rateDelta * billingQuantity ELSE 0
  /\ stale' = FALSE
  /\ phase' = "evaluated"
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
       intervalHours, unitRate, provisionedCost, onDemandCost, candidates, duplicateCount, quantityComparable, rateDelta, billingQuantity, provisionedRequests, onDemandRequests>>
Publish ==
  /\ phase = "evaluated"
  /\ phase' = "published"
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
       intervalHours, unitRate, provisionedCost, onDemandCost, candidates,
       resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity, provisionedRequests, onDemandRequests>>
RejectThenRecover ==
  /\ Scenario = "missing-demand" /\ phase = "published" /\ savings = 0
  /\ phase' = "recovered" /\ demandKnown' = TRUE /\ stale' = FALSE
  /\ evidenceValid' = TRUE
  /\ savings' = (readMin - readDemand + writeMin - writeDemand) * MonthlyHours * unitRate
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       costsKnown, readMin, writeMin, readDemand, writeDemand, intervalHours,
       unitRate, provisionedCost, onDemandCost, candidates, resultId,
       duplicateCount, quantityComparable, rateDelta, billingQuantity, provisionedRequests, onDemandRequests>>
Next == Evaluate \/ Publish \/ RejectThenRecover
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"ready", "evaluated", "published", "recovered"}
  /\ checkId \in Ids /\ resultId \in Ids \/ {"none"}
  /\ candidates \subseteq Ids /\ duplicateCount \in 1..2
  /\ savings \in Nat /\ deployed \in BOOLEAN /\ provisioned \in BOOLEAN
  /\ quantityComparable \in BOOLEAN /\ rateDelta \in Nat
  /\ billingQuantity \in Int /\ provisionedRequests \in Int /\ onDemandRequests \in Int
NoUnprovenSavings == savings > 0 => evidenceValid
NoWrongComponent == savings > 0 =>
  (checkId = "autoscaling_minimum_premium" => savings = (readMin - readDemand + writeMin - writeDemand) * MonthlyHours * unitRate)
  /\ (checkId = "provisioned_vs_on_demand" => savings = provisionedCost - onDemandCost)
NoWrongIdOrStale == savings > 0 => resultId = checkId /\ ~stale /\ checkId \in candidates
DuplicateOnce == duplicateCount = 1 \/ (Scenario = "duplicate" /\ resultId = checkId)
ReachedHappy == Scenario = "premium" /\ phase = "published" /\ resultId = "autoscaling_minimum_premium" /\ intervalHours = 24 /\ savings = 2880
ReachedAdverse == Scenario = "missing-demand" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedBoundary == Scenario = "threshold" /\ phase = "published" /\ savings = 7200
ReachedBilling == Scenario = "billing" /\ phase = "published" /\ resultId = "provisioned_vs_on_demand" /\ savings = 20
ReachedQuantityAdverse == Scenario = "mismatched-quantity" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedNegativeQuantityAdverse == Scenario = "negative-quantity" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedNegativePremiumProvisionedAdverse == Scenario = "negative-premium-provisioned" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedNegativePremiumOnDemandAdverse == Scenario = "negative-premium-on-demand" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
NegativeBillingQuantityRejects == Scenario = "negative-quantity" => (phase = "published" => savings = 0 /\ ~evidenceValid)
NegativePremiumRequestsReject == Scenario \in {"negative-premium-provisioned", "negative-premium-on-demand"} => (phase = "published" => savings = 0 /\ ~evidenceValid)
NotReachedQuantityAdverse == ~ReachedQuantityAdverse
NotReachedNegativeQuantityAdverse == ~ReachedNegativeQuantityAdverse
NotReachedNegativePremiumProvisionedAdverse == ~ReachedNegativePremiumProvisionedAdverse
NotReachedNegativePremiumOnDemandAdverse == ~ReachedNegativePremiumOnDemandAdverse
NotReachedHappy == ~ReachedHappy
NotReachedBilling == ~ReachedBilling
NotReachedAdverse == ~ReachedAdverse
NotReachedBoundary == ~ReachedBoundary
====
