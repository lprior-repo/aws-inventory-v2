---- MODULE Wdynamodb03 ----
EXTENDS Naturals, Integers, FiniteSets, Sequences
CONSTANT Scenario
Scenarios == {"billing", "missing-rate", "negative-rate-delta", "missing-interval", "missing-scope", "missing-demand", "active-demand", "active-mode", "threshold", "duplicate", "duplicate-billing", "duplicate-recovery", "duplicate-conflict", "scoped-same-name", "mismatched-quantity", "negative-quantity", "negative-premium-provisioned", "negative-premium-on-demand"}
MonthlyHours == 720
Ids == {"autoscaling_minimum_premium", "provisioned_vs_on_demand"}
VARIABLES phase, checkId, deployed, provisioned, intervalKnown, scopeKnown,
          demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
          intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
          resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity,
          provisionedRequests, onDemandRequests, conflictSeen, conflictOrderInvariant, conflictOutcome, inputOrder, resourceKeys, inputSubjects, resultSubjects
vars == <<phase, checkId, deployed, provisioned, intervalKnown, scopeKnown,
          demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
          intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
          resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity,
          provisionedRequests, onDemandRequests, conflictSeen, conflictOrderInvariant, conflictOutcome, inputOrder, resourceKeys, inputSubjects, resultSubjects>>
Init ==
  /\ phase = "ready"
  /\ checkId = IF Scenario \in {"billing", "duplicate-billing", "duplicate-recovery", "threshold", "mismatched-quantity", "negative-quantity", "negative-rate-delta"} THEN "provisioned_vs_on_demand" ELSE "autoscaling_minimum_premium"
  /\ deployed = TRUE
  /\ provisioned = TRUE
  /\ intervalKnown = Scenario # "missing-interval"
  /\ scopeKnown = Scenario # "missing-scope"
  /\ demandKnown = Scenario # "missing-demand"
  /\ costsKnown = Scenario \in {"billing", "duplicate-billing", "duplicate-recovery", "threshold", "mismatched-quantity", "negative-quantity", "negative-rate-delta"}
  /\ readMin = IF Scenario = "threshold" THEN 5 ELSE 3
  /\ writeMin = IF Scenario = "threshold" THEN 5 ELSE 3
  /\ readDemand = IF Scenario = "active-demand" THEN readMin ELSE IF Scenario = "threshold" THEN 0 ELSE 1
  /\ writeDemand = IF Scenario = "active-demand" THEN writeMin ELSE IF Scenario = "threshold" THEN 0 ELSE 1
  /\ intervalHours = IF Scenario \in {"billing", "duplicate-billing", "duplicate-recovery", "threshold", "negative-quantity"} THEN 720 ELSE 24
  /\ rateKnown = FALSE
  /\ quantityComparable = Scenario # "mismatched-quantity"
  /\ provisionedCost = IF Scenario = "threshold" THEN 20 ELSE IF Scenario = "negative-rate-delta" THEN 80 ELSE IF Scenario \in {"billing", "duplicate-billing", "duplicate-recovery", "mismatched-quantity", "negative-quantity"} THEN 100 ELSE 0
  /\ onDemandCost = IF Scenario = "threshold" THEN 10 ELSE IF Scenario = "negative-rate-delta" THEN 100 ELSE IF Scenario \in {"billing", "duplicate-billing", "duplicate-recovery", "mismatched-quantity", "negative-quantity"} THEN 80 ELSE 0
  /\ rateDelta = IF Scenario = "threshold" THEN 10 ELSE IF Scenario = "negative-rate-delta" THEN -20 ELSE IF Scenario \in {"billing", "duplicate-billing", "duplicate-recovery", "mismatched-quantity", "negative-quantity"} THEN 20 ELSE 0
  /\ billingQuantity = IF Scenario = "negative-quantity" THEN -1 ELSE IF Scenario \in {"billing", "duplicate-billing", "duplicate-recovery", "threshold", "mismatched-quantity", "negative-rate-delta"} THEN 1 ELSE 0
  /\ provisionedRequests = IF Scenario = "negative-premium-provisioned" THEN -1 ELSE 2
  /\ onDemandRequests = IF Scenario = "negative-premium-on-demand" THEN -1 ELSE 2
  /\ candidates = IF Scenario = "duplicate" THEN {"autoscaling_minimum_premium", "provisioned_vs_on_demand"} ELSE {checkId}
  /\ resultId = "none"
  /\ savings = 0
  /\ evidenceValid = FALSE
  /\ stale = FALSE
  /\ conflictSeen = FALSE
  /\ inputOrder \in {"valid-first", "adverse-first"}
  /\ conflictOrderInvariant = TRUE
  /\ conflictOutcome = -1
  /\ resourceKeys = IF Scenario = "scoped-same-name"
       THEN DistinctResourceScopes
       ELSE {<<"account-a", "table">>}
  /\ inputSubjects = IF Scenario \in {"duplicate-billing", "duplicate-recovery", "duplicate-conflict", "scoped-same-name"}
       THEN IF Scenario = "scoped-same-name"
            THEN <<<<"account-a", "table", checkId>>, <<"account-b", "table", checkId>>>>
            ELSE <<<<"account-a", "table", checkId>>, <<"account-a", "table", checkId>>>>
       ELSE IF Scenario = "duplicate"
            THEN <<<<"account-a", "table", "autoscaling_minimum_premium">>, <<"account-a", "table", "provisioned_vs_on_demand">>>
            ELSE <<<<"account-a", "table", checkId>>>>
  /\ resultSubjects = SubjectSet(inputSubjects)
  /\ duplicateCount = Cardinality(resultSubjects)
DuplicatePayloads == IF inputOrder = "valid-first" THEN <<"valid", "adverse">> ELSE <<"adverse", "valid">>
ConflictClass(payloads) == IF Head(payloads) # Head(Tail(payloads)) THEN "invalid-evidence" ELSE "priced"
ConflictEvidenceOutcome(payloads) == IF ConflictClass(payloads) = "invalid-evidence" THEN 0 ELSE 90
BothConflictOrders == <<ConflictEvidenceOutcome(<<"valid", "adverse">>), ConflictEvidenceOutcome(<<"adverse", "valid">>)>>
DistinctResourceScopes == {<<"account-a", "table">>, <<"account-b", "table">>}
SubjectSet(subjects) == {subjects[i] : i \in 1..Len(subjects)}
monthlyBillingDelta == rateDelta * billingQuantity * MonthlyHours \div intervalHours
EligibleBilling ==
  deployed /\ provisioned /\ intervalKnown /\ scopeKnown /\ costsKnown
  /\ quantityComparable /\ billingQuantity >= 0
  /\ rateDelta > 0 /\ billingQuantity > 0
  /\ intervalHours > 0 /\ monthlyBillingDelta >= 10
Evaluate ==
  /\ phase = "ready"
  /\ resultId' = checkId
  /\ evidenceValid' = Scenario # "duplicate-conflict" /\ intervalKnown /\ scopeKnown
     /\ (IF checkId = "autoscaling_minimum_premium" THEN demandKnown /\ provisionedRequests >= 0 /\ onDemandRequests >= 0 ELSE costsKnown /\ quantityComparable /\ billingQuantity >= 0)
  /\ savings' = IF Scenario = "duplicate-conflict" THEN 0
       ELSE IF checkId = "provisioned_vs_on_demand" /\ EligibleBilling
       THEN monthlyBillingDelta ELSE 0
  /\ stale' = FALSE
  /\ conflictSeen' = Scenario = "duplicate-conflict" /\ Head(DuplicatePayloads) # Head(Tail(DuplicatePayloads))
  /\ conflictOutcome' = IF Scenario = "duplicate-conflict" THEN ConflictEvidenceOutcome(DuplicatePayloads) ELSE -1
  /\ conflictOrderInvariant' = BothConflictOrders[1] = BothConflictOrders[2]
  /\ phase' = "evaluated"
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
       intervalHours, rateKnown, provisionedCost, onDemandCost, candidates, duplicateCount, quantityComparable, rateDelta, billingQuantity,
       provisionedRequests, onDemandRequests, inputOrder, resourceKeys, inputSubjects, resultSubjects>>
Publish ==
  /\ phase = "evaluated"
  /\ phase' = "published"
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
       intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
       resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity,
       provisionedRequests, onDemandRequests, conflictSeen, conflictOrderInvariant, conflictOutcome, inputOrder, resourceKeys, inputSubjects, resultSubjects>>
Next == Evaluate \/ Publish
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"ready", "evaluated", "published"}
  /\ checkId \in Ids /\ resultId \in Ids \/ {"none"}
  /\ candidates \subseteq Ids /\ duplicateCount \in 1..2
  /\ conflictSeen \in BOOLEAN /\ conflictOrderInvariant \in BOOLEAN
  /\ conflictOutcome \in {-1, 0, 90}
  /\ inputOrder \in {"valid-first", "adverse-first"}
  /\ resourceKeys \subseteq {<<"account-a", "table">>, <<"account-b", "table">>}
  /\ inputSubjects \in Seq({<<"account-a", "table", "autoscaling_minimum_premium">>, <<"account-a", "table", "provisioned_vs_on_demand">>, <<"account-b", "table", "autoscaling_minimum_premium">>, <<"account-b", "table", "provisioned_vs_on_demand">>})
  /\ resultSubjects \subseteq {<<"account-a", "table", "autoscaling_minimum_premium">>, <<"account-a", "table", "provisioned_vs_on_demand">>, <<"account-b", "table", "autoscaling_minimum_premium">>, <<"account-b", "table", "provisioned_vs_on_demand">>}
  /\ duplicateCount = Cardinality(resultSubjects)
  /\ savings \in Nat /\ deployed \in BOOLEAN /\ provisioned \in BOOLEAN
  /\ quantityComparable \in BOOLEAN /\ rateKnown \in BOOLEAN /\ rateDelta \in Int
  /\ billingQuantity \in Int /\ provisionedRequests \in Int /\ onDemandRequests \in Int
NoUnprovenSavings == savings > 0 => evidenceValid
NoWrongComponent == savings > 0 =>
  (checkId = "autoscaling_minimum_premium" => savings = 0)
  /\ (checkId = "provisioned_vs_on_demand" => savings = monthlyBillingDelta)
NoWrongIdOrStale == savings > 0 => resultId = checkId /\ ~stale /\ checkId \in candidates
DuplicateOnce == duplicateCount = 1 \/ (Scenario \in {"duplicate", "duplicate-billing", "duplicate-recovery", "duplicate-conflict", "scoped-same-name"} /\ resultId = checkId)
DuplicateConflictRejects == Scenario = "duplicate-conflict" => (phase = "published" => conflictSeen /\ savings = 0 /\ conflictOutcome = 0)
ConflictOrderIndependent == Scenario = "duplicate-conflict" => conflictOrderInvariant /\ BothConflictOrders = <<0, 0>> /\ conflictOutcome = 0
DuplicateConflictOutcomesInvariant == Scenario = "duplicate-conflict" => conflictOutcome = 0
DuplicateConflictSameSubject == Scenario = "duplicate-conflict" => Cardinality(resultSubjects) = 1 /\ Cardinality(inputSubjects) = 2
ReachedConflictOrderInvariant == Scenario = "duplicate-conflict" /\ phase = "published" /\ conflictSeen /\ conflictOrderInvariant /\ BothConflictOrders = <<0, 0>>
NotReachedConflictOrderInvariant == ~ReachedConflictOrderInvariant
ScopedSameNameSubjectsStaySeparate == Scenario = "scoped-same-name" => Cardinality(resourceKeys) = 2 /\ Cardinality(resultSubjects) = 2 /\ duplicateCount = Cardinality(resourceKeys)
SubjectDedupMatchesInput == duplicateCount = Cardinality(SubjectSet(inputSubjects)) /\ resultSubjects = SubjectSet(inputSubjects)
ResourceDedupKeyKeepsScope == Scenario = "scoped-same-name" => Cardinality(resultSubjects) = Cardinality(resourceKeys) /\ duplicateCount = Cardinality(resourceKeys)
NotReachedDuplicateConflict == ~(Scenario = "duplicate-conflict" /\ phase = "published" /\ conflictSeen)
ReachedScopedSameName == Scenario = "scoped-same-name" /\ phase = "published" /\ Cardinality(resultSubjects) = 2 /\ duplicateCount = 2
NotReachedScopedSameName == ~ReachedScopedSameName
ReachedHappy == Scenario = "billing" /\ phase = "published" /\ resultId = "provisioned_vs_on_demand" /\ intervalHours = 720 /\ savings = 20
ReachedAdverse == Scenario = "missing-demand" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedMissingRateAdverse == Scenario = "missing-rate" /\ phase = "published" /\ savings = 0 /\ evidenceValid /\ ~rateKnown
ReachedNegativeRateDelta == Scenario = "negative-rate-delta" /\ phase = "published" /\ savings = 0 /\ evidenceValid /\ rateDelta < 0
ReachedBoundary == Scenario = "threshold" /\ phase = "published" /\ resultId = "provisioned_vs_on_demand" /\ savings = 10
ReachedBilling == Scenario = "billing" /\ phase = "published" /\ resultId = "provisioned_vs_on_demand" /\ savings = 20
ReachedDuplicateBilling == Scenario = "duplicate-billing" /\ phase = "published" /\ checkId = "provisioned_vs_on_demand" /\ resultId = checkId /\ Len(inputSubjects) = 2 /\ Cardinality(resultSubjects) = 1 /\ duplicateCount = 1 /\ savings = 20 /\ evidenceValid /\ ~rateKnown
NotReachedDuplicateBilling == ~ReachedDuplicateBilling
ReachedDuplicateRecovery == Scenario = "duplicate-recovery" /\ phase = "published" /\ checkId = "provisioned_vs_on_demand" /\ resultId = checkId /\ Len(inputSubjects) = 2 /\ Cardinality(resultSubjects) = 1 /\ duplicateCount = 1 /\ savings = 20 /\ evidenceValid /\ ~rateKnown
NotReachedDuplicateRecovery == ~ReachedDuplicateRecovery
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
