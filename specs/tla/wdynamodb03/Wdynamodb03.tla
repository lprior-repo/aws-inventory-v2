---- MODULE Wdynamodb03 ----
EXTENDS Naturals, Integers, FiniteSets, Sequences
CONSTANT Scenario
Scenarios == {"billing", "premium-priced", "short-premium-observation", "missing-rate", "negative-rate-delta", "missing-interval", "missing-scope", "missing-demand", "active-demand", "active-mode", "threshold", "duplicate", "duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay", "valid-adverse-recovery", "scoped-same-name", "mismatched-quantity", "negative-quantity", "negative-premium-provisioned", "negative-premium-on-demand", "stale-replay"}
ASSUME Scenario \in Scenarios
MonthlyHours == 720
Ids == {"autoscaling_minimum_premium", "provisioned_vs_on_demand"}
ResourceA == <<"scope-a", "region-a", "AWS::DynamoDB::Table", "table">>
ResourceB == <<"scope-b", "region-b", "AWS::DynamoDB::Table", "table">>
DistinctResourceScopes == {ResourceA, ResourceB}
SubjectKey(resource, check) == <<resource[1], resource[2], resource[3], resource[4], "DescribeTable+CloudWatch+validated AWS Price List", "stable-table-id", check>>
SubjectSet(subjects) == {subjects[i] : i \in 1..Len(subjects)}
ResultSubjects(subjects, count) == {subjects[i] : i \in 1..count}
VARIABLES phase, checkId, deployed, provisioned, intervalKnown, scopeKnown,
          demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
          intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
          resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity,
          provisionedRequests, onDemandRequests, conflictOrderInvariant, conflictOutcome, inputOrder, resourceKeys, inputSubjects, resultSubjects,
          consumedInputs, storedPayload, batchNumber, orderPass, firstConflictOutcome
vars == <<phase, checkId, deployed, provisioned, intervalKnown, scopeKnown,
          demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
          intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
          resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity,
          provisionedRequests, onDemandRequests, conflictOrderInvariant, conflictOutcome, inputOrder, resourceKeys, inputSubjects, resultSubjects,
          consumedInputs, storedPayload, batchNumber, orderPass, firstConflictOutcome>>
BillingNumerator == rateDelta * billingQuantity * MonthlyHours
monthlyBillingDelta == IF intervalHours > 0 THEN BillingNumerator \div intervalHours ELSE 0
EligibleBilling ==
  deployed /\ provisioned /\ intervalKnown /\ scopeKnown /\ costsKnown
  /\ quantityComparable /\ billingQuantity >= 0
  /\ rateDelta > 0 /\ billingQuantity > 0
  /\ intervalHours > 0 /\ monthlyBillingDelta >= 10
PremiumExcess == (IF readMin > readDemand THEN readMin - readDemand ELSE 0)
  + (IF writeMin > writeDemand THEN writeMin - writeDemand ELSE 0)
monthlyPremium == PremiumExcess * MonthlyHours
EligiblePremium == deployed /\ provisioned /\ intervalKnown /\ scopeKnown
  /\ demandKnown /\ rateKnown /\ intervalHours >= MonthlyHours
  /\ provisionedRequests >= 0 /\ onDemandRequests >= 0
  /\ PremiumExcess > 0 /\ monthlyPremium >= 10
InputCount == IF Scenario \in {"duplicate", "duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay", "scoped-same-name"} THEN 2 ELSE 1
ConflictPair == {"duplicate-conflict", "duplicate-conflict-adverse-first"}
Init ==
  /\ phase = IF Scenario = "stale-replay" THEN "ready" ELSE "consuming"
  /\ checkId = IF Scenario \in {"billing", "threshold", "mismatched-quantity", "negative-quantity", "negative-rate-delta", "duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay", "valid-adverse-recovery", "stale-replay"} THEN "provisioned_vs_on_demand" ELSE "autoscaling_minimum_premium"
  /\ deployed = TRUE
  /\ provisioned = TRUE
  /\ intervalKnown = (Scenario # "missing-interval")
  /\ scopeKnown = (Scenario # "missing-scope")
  /\ demandKnown = (Scenario # "missing-demand")
  /\ costsKnown = (Scenario \in {"billing", "threshold", "mismatched-quantity", "negative-quantity", "negative-rate-delta", "duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay", "valid-adverse-recovery", "stale-replay"})
  /\ readMin = IF Scenario \in {"threshold", "premium-priced"} THEN 5 ELSE 3
  /\ writeMin = IF Scenario \in {"threshold", "premium-priced"} THEN 5 ELSE 3
  /\ readDemand = IF Scenario = "active-demand" THEN readMin ELSE IF Scenario \in {"threshold", "premium-priced"} THEN 0 ELSE 1
  /\ writeDemand = IF Scenario = "active-demand" THEN writeMin ELSE IF Scenario \in {"threshold", "premium-priced"} THEN 0 ELSE 1
  /\ intervalHours = IF Scenario \in {"billing", "threshold", "negative-quantity", "duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay", "valid-adverse-recovery", "missing-rate", "premium-priced", "stale-replay"} THEN 720 ELSE 24
  /\ rateKnown = (Scenario \in {"premium-priced", "short-premium-observation"})
  /\ quantityComparable = (Scenario # "mismatched-quantity")
  /\ provisionedCost = IF Scenario = "threshold" THEN 20 ELSE IF Scenario = "negative-rate-delta" THEN 80 ELSE IF Scenario \in {"billing", "mismatched-quantity", "negative-quantity", "duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay", "valid-adverse-recovery", "stale-replay"} THEN 100 ELSE 0
  /\ onDemandCost = IF Scenario = "threshold" THEN 10 ELSE IF Scenario = "negative-rate-delta" THEN 100 ELSE IF Scenario \in {"billing", "mismatched-quantity", "negative-quantity", "duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay", "valid-adverse-recovery", "stale-replay"} THEN 80 ELSE 0
  /\ rateDelta = IF Scenario = "threshold" THEN 10 ELSE IF Scenario = "negative-rate-delta" THEN -20 ELSE IF Scenario \in {"billing", "mismatched-quantity", "negative-quantity", "duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay", "valid-adverse-recovery", "stale-replay"} THEN 20 ELSE IF Scenario = "premium-priced" THEN 1 ELSE 0
  /\ billingQuantity = IF Scenario = "negative-quantity" THEN -1 ELSE IF Scenario \in {"billing", "threshold", "mismatched-quantity", "negative-rate-delta", "duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay", "valid-adverse-recovery", "stale-replay"} THEN 1 ELSE 0
  /\ provisionedRequests = IF Scenario = "negative-premium-provisioned" THEN -1 ELSE 2
  /\ onDemandRequests = IF Scenario = "negative-premium-on-demand" THEN -1 ELSE 2
  /\ candidates = IF Scenario = "duplicate" THEN {"autoscaling_minimum_premium", "provisioned_vs_on_demand"} ELSE {checkId}
  /\ resultId = "none"
  /\ savings = 0
  /\ stale = FALSE
  /\ evidenceValid = FALSE
  /\ conflictOrderInvariant = FALSE
  /\ inputOrder = IF Scenario = "duplicate-conflict-adverse-first" THEN "adverse-first" ELSE "valid-first"
  /\ conflictOutcome = -1
  /\ consumedInputs = 0
  /\ storedPayload = "none"
  /\ orderPass = 1
  /\ batchNumber = 1
  /\ firstConflictOutcome = -1
  /\ resourceKeys = IF Scenario = "scoped-same-name" THEN DistinctResourceScopes ELSE {ResourceA}
  /\ inputSubjects = IF Scenario = "scoped-same-name"
       THEN <<SubjectKey(ResourceA, checkId), SubjectKey(ResourceB, checkId)>>
       ELSE IF Scenario = "duplicate"
            THEN <<SubjectKey(ResourceA, "autoscaling_minimum_premium"), SubjectKey(ResourceA, "provisioned_vs_on_demand")>>
            ELSE IF Scenario \in {"duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay"}
                 THEN <<SubjectKey(ResourceA, checkId), SubjectKey(ResourceA, checkId)>>
                 ELSE <<SubjectKey(ResourceA, checkId)>>
  /\ resultSubjects = {}
  /\ duplicateCount = 0
InputPayload(index) ==
  IF Scenario \in {"duplicate-replay", "duplicate", "scoped-same-name"} THEN "valid"
    ELSE IF Scenario = "valid-adverse-recovery" THEN IF batchNumber = 2 THEN "adverse" ELSE "valid"
  ELSE IF (inputOrder = "valid-first") = (index = 1) THEN "valid" ELSE "adverse"
PayloadEvidenceValid(payload) == payload = "valid"
PayloadSavings(payload) ==
  IF ~PayloadEvidenceValid(payload) THEN 0
  ELSE IF checkId = "provisioned_vs_on_demand" /\ EligibleBilling THEN monthlyBillingDelta
  ELSE IF checkId = "autoscaling_minimum_premium" /\ EligiblePremium THEN monthlyPremium
  ELSE 0
ConsumeInput ==
  /\ Scenario # "stale-replay"
  /\ phase = "consuming"
  /\ consumedInputs < InputCount
  /\ LET position == consumedInputs + 1
         payload == InputPayload(position)
         identity == inputSubjects[position]
         existing == storedPayload
         conflict == consumedInputs > 0 /\ identity = inputSubjects[1] /\ payload # existing
    IN   /\ consumedInputs' = position
         /\ stale' = FALSE
         /\ storedPayload' = IF consumedInputs = 0 THEN payload ELSE existing
         /\ conflictOutcome' = IF conflict \/ conflictOutcome = 0 THEN 0 ELSE IF position = InputCount THEN PayloadSavings(payload) ELSE conflictOutcome
         /\ conflictOrderInvariant' = IF conflict /\ orderPass = 2
             THEN firstConflictOutcome = conflictOutcome'
             ELSE conflictOrderInvariant
         /\ firstConflictOutcome' = IF conflict /\ orderPass = 1
             THEN 0
             ELSE firstConflictOutcome
         /\ resultSubjects' = {inputSubjects[i] : i \in 1..position}
         /\ duplicateCount' = Cardinality(resultSubjects')
         /\ resultId' = checkId
         /\ evidenceValid' = IF conflict \/ conflictOutcome = 0 \/ (Scenario = "stale-replay") THEN FALSE ELSE IF position = InputCount THEN PayloadEvidenceValid(payload) /\ intervalKnown /\ scopeKnown /\ (IF checkId = "autoscaling_minimum_premium" THEN demandKnown /\ rateKnown /\ intervalHours >= MonthlyHours ELSE costsKnown /\ quantityComparable /\ billingQuantity >= 0) ELSE evidenceValid
         /\ savings' = IF conflict \/ conflictOutcome = 0 \/ (Scenario = "stale-replay") THEN 0 ELSE IF position = InputCount THEN PayloadSavings(payload) ELSE savings
         /\ phase' = IF position = InputCount THEN "evaluated" ELSE "consuming"
         /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
             demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
             intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
             quantityComparable, rateDelta, billingQuantity,
             provisionedRequests, onDemandRequests, inputOrder, resourceKeys, inputSubjects,
             batchNumber, orderPass>>
LoadHistorical ==
  /\ Scenario = "stale-replay"
  /\ phase = "ready"
  /\ phase' = "evaluated"
  /\ resultId' = checkId
  /\ savings' = 20
  /\ evidenceValid' = TRUE
  /\ stale' = TRUE
  /\ resultSubjects' = {inputSubjects[1]}
  /\ duplicateCount' = 1
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
       intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
       quantityComparable, rateDelta, billingQuantity, provisionedRequests,
       onDemandRequests, conflictOrderInvariant, conflictOutcome,
       inputOrder, resourceKeys, inputSubjects, consumedInputs, storedPayload,
       batchNumber, orderPass, firstConflictOutcome>>
Evaluate ==
  /\ phase = "ready"
  /\ Scenario \notin {"valid-adverse-recovery", "duplicate", "duplicate-conflict", "duplicate-conflict-adverse-first", "duplicate-replay", "scoped-same-name"}
  /\ resultId' = checkId
  /\ evidenceValid' = intervalKnown /\ scopeKnown
     /\ (IF checkId = "autoscaling_minimum_premium" THEN intervalHours >= MonthlyHours /\ demandKnown /\ rateKnown /\ provisionedRequests >= 0 /\ onDemandRequests >= 0 ELSE costsKnown /\ quantityComparable /\ billingQuantity >= 0)
  /\ resultSubjects' = {inputSubjects[1]}
  /\ duplicateCount' = 1
  /\ savings' = IF checkId = "autoscaling_minimum_premium" /\ EligiblePremium THEN monthlyPremium ELSE IF checkId = "provisioned_vs_on_demand" /\ EligibleBilling THEN monthlyBillingDelta ELSE 0
  /\ stale' = FALSE
  /\ conflictOutcome' = -1
  /\ consumedInputs' = 0
  /\ storedPayload' = "none"
  /\ phase' = "evaluated"
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
       intervalHours, rateKnown, provisionedCost, onDemandCost, candidates, quantityComparable, rateDelta, billingQuantity,
       provisionedRequests, onDemandRequests, inputOrder, resourceKeys, inputSubjects,
       batchNumber, orderPass, firstConflictOutcome, conflictOrderInvariant>>
Recover ==
  /\ Scenario = "valid-adverse-recovery"
  /\ phase = "published"
  /\ batchNumber < 3
  /\ (batchNumber = 1 => savings = 20)
  /\ (batchNumber = 2 => savings = 0)
  /\ batchNumber' = batchNumber + 1
  /\ phase' = "consuming"
  /\ consumedInputs' = 0
  /\ storedPayload' = "none"
  /\ savings' = 0
  /\ evidenceValid' = FALSE
  /\ conflictOutcome' = -1
  /\ resultSubjects' = {}
  /\ duplicateCount' = 0
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
       intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
       resultId, stale, quantityComparable, rateDelta, billingQuantity,
       provisionedRequests, onDemandRequests, inputOrder, resourceKeys, inputSubjects,
       orderPass, firstConflictOutcome, conflictOrderInvariant>>
RejectStale ==
  /\ Scenario = "stale-replay"
  /\ phase = "evaluated"
  /\ stale
  /\ phase' = "rejected"
  /\ savings' = 0
  /\ evidenceValid' = FALSE
  /\ resultId' = "none"
  /\ resultSubjects' = {}
  /\ duplicateCount' = 0
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown, demandKnown,
       costsKnown, readMin, writeMin, readDemand, writeDemand, intervalHours, rateKnown,
        provisionedCost, onDemandCost, candidates, stale, quantityComparable,
        rateDelta, billingQuantity, provisionedRequests, onDemandRequests,
        conflictOrderInvariant, conflictOutcome, inputOrder, resourceKeys, inputSubjects,
       consumedInputs, storedPayload, batchNumber,
       orderPass, firstConflictOutcome>>
Publish ==
  /\ phase = "evaluated"
  /\ ~stale
  /\ phase' = "published"
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown,
       demandKnown, costsKnown, readMin, writeMin, readDemand, writeDemand,
       intervalHours, rateKnown, provisionedCost, onDemandCost, candidates,
       resultId, savings, evidenceValid, stale, duplicateCount, quantityComparable, rateDelta, billingQuantity,
          provisionedRequests, onDemandRequests, conflictOrderInvariant, conflictOutcome, inputOrder, resourceKeys, inputSubjects, resultSubjects,
       consumedInputs, storedPayload, batchNumber, orderPass, firstConflictOutcome>>
ConflictOrderValidFirst == InputPayload(1) = "valid"
CompareConflictOrdersReady ==
  /\ Scenario \in {"duplicate-conflict", "duplicate-conflict-adverse-first"}
  /\ phase = "published"
  /\ orderPass = 1
  /\ conflictOutcome = 0
  /\ firstConflictOutcome' = conflictOutcome
         /\ orderPass' = 2
  /\ conflictOrderInvariant' = FALSE
  /\ inputOrder' = IF inputOrder = "valid-first" THEN "adverse-first" ELSE "valid-first"
  /\ phase' = "consuming"
  /\ consumedInputs' = 0
  /\ storedPayload' = "none"
  /\ conflictOutcome' = -1
  /\ savings' = 0
  /\ evidenceValid' = FALSE
  /\ resultId' = "none"
  /\ resultSubjects' = {}
  /\ duplicateCount' = 0
  /\ UNCHANGED <<checkId, deployed, provisioned, intervalKnown, scopeKnown, demandKnown,
       costsKnown, readMin, writeMin, readDemand, writeDemand, intervalHours, rateKnown,
       provisionedCost, onDemandCost, candidates, stale, quantityComparable, rateDelta,
       billingQuantity, provisionedRequests, onDemandRequests, batchNumber,
       resourceKeys, inputSubjects>>
Terminal == phase \in {"published", "rejected"} /\ UNCHANGED vars
Next == ConsumeInput \/ LoadHistorical \/ Evaluate \/ Publish \/ RejectStale \/ Recover \/ CompareConflictOrdersReady \/ Terminal
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"ready", "consuming", "evaluated", "published", "rejected"}
  /\ checkId \in Ids /\ resultId \in (Ids \cup {"none"})
  /\ candidates \subseteq Ids   /\ duplicateCount \in 0..2
  /\ conflictOrderInvariant \in BOOLEAN
  /\ conflictOutcome \in {-1, 0, 20}
  /\ inputOrder \in {"valid-first", "adverse-first"}
  /\ consumedInputs \in 0..2
  /\ storedPayload \in {"none", "valid", "adverse"}
  /\ batchNumber \in 1..3
  /\ orderPass \in {1, 2}
  /\ firstConflictOutcome \in {-1, 0, 20}
  /\ resourceKeys \subseteq {ResourceA, ResourceB}
  /\ inputSubjects \in Seq({SubjectKey(ResourceA, "autoscaling_minimum_premium"), SubjectKey(ResourceA, "provisioned_vs_on_demand"), SubjectKey(ResourceB, "autoscaling_minimum_premium"), SubjectKey(ResourceB, "provisioned_vs_on_demand")})
  /\ resultSubjects \subseteq {SubjectKey(ResourceA, "autoscaling_minimum_premium"), SubjectKey(ResourceA, "provisioned_vs_on_demand"), SubjectKey(ResourceB, "autoscaling_minimum_premium"), SubjectKey(ResourceB, "provisioned_vs_on_demand")}
  /\ duplicateCount = Cardinality(resultSubjects)
  /\ savings \in Nat /\ deployed \in BOOLEAN /\ provisioned \in BOOLEAN
  /\ quantityComparable \in BOOLEAN /\ rateKnown \in BOOLEAN /\ rateDelta \in Int
  /\ billingQuantity \in Int /\ provisionedRequests \in Int /\ onDemandRequests \in Int
NoUnprovenSavings == savings > 0 => evidenceValid
NoWrongComponent == savings > 0 =>
  IF checkId = "provisioned_vs_on_demand"
  THEN savings = monthlyBillingDelta
  ELSE checkId = "autoscaling_minimum_premium" /\ savings = monthlyPremium
NoWrongIdOrStale == phase = "published" /\ savings > 0 => resultId = checkId /\ ~stale /\ checkId \in candidates
StaleCannotPublish == Scenario = "stale-replay" /\ stale => phase # "published"
DuplicateOnce == duplicateCount <= Cardinality(SubjectSet(inputSubjects))
DuplicateConflictRejects == Scenario \in {"duplicate-conflict", "duplicate-conflict-adverse-first"} => (phase = "published" => (conflictOutcome = 0 => savings = 0))
ConflictOrderIndependent == Scenario \in {"duplicate-conflict", "duplicate-conflict-adverse-first"} => (phase = "published" /\ orderPass = 2 => conflictOrderInvariant /\ firstConflictOutcome = 0 /\ conflictOutcome = 0 /\ savings = 0)
DuplicateConflictOutcomesInvariant == Scenario \in {"duplicate-conflict", "duplicate-conflict-adverse-first"} => (phase = "published" => conflictOutcome = 0)
DuplicateConflictSameSubject == Scenario \in {"duplicate-conflict", "duplicate-conflict-adverse-first"} => (phase = "published" => Cardinality(resultSubjects) = 1 /\ Len(inputSubjects) = 2)
ReplaySameSubject == Scenario = "duplicate-replay" => (phase = "published" => Cardinality(resultSubjects) = 1 /\ Len(inputSubjects) = 2)
ReachedConflictOrderInvariant == Scenario = "duplicate-conflict" /\ phase = "published" /\ orderPass = 2 /\ conflictOrderInvariant /\ firstConflictOutcome = 0 /\ conflictOutcome = 0 /\ savings = 0
NotReachedConflictOrderInvariant == ~ReachedConflictOrderInvariant
ScopedSameNameSubjectsStaySeparate == Scenario = "scoped-same-name" /\ phase \in {"evaluated", "published"} => Cardinality(resourceKeys) = 2 /\ Cardinality(resultSubjects) = 2 /\ duplicateCount = Cardinality(resourceKeys)
SubjectDedupMatchesInput == phase \in {"evaluated", "published"} => duplicateCount = Cardinality(SubjectSet(inputSubjects)) /\ resultSubjects = SubjectSet(inputSubjects)
ResourceDedupKeyKeepsScope == Scenario = "scoped-same-name" /\ phase \in {"evaluated", "published"} => Cardinality(resultSubjects) = Cardinality(resourceKeys) /\ duplicateCount = Cardinality(resourceKeys)
ReachedValidAdverseRecovery == Scenario = "valid-adverse-recovery" /\ phase = "published" /\ batchNumber = 3 /\ resultId = checkId /\ evidenceValid /\ savings = 20 /\ ~stale
StaleHistoricalRejected == Scenario = "stale-replay" /\ phase = "rejected" /\ stale /\ savings = 0 /\ ~evidenceValid /\ resultId = "none"
NotReachedStaleHistoricalRejected == ~StaleHistoricalRejected
NotReachedValidAdverseRecovery == ~ReachedValidAdverseRecovery
ReachedDuplicateReplay == Scenario = "duplicate-replay" /\ phase = "published" /\ orderPass = 1 /\ resultId = checkId /\ savings = 20 /\ evidenceValid /\ conflictOutcome = 20 /\ duplicateCount = 1
NotReachedDuplicateReplay == ~ReachedDuplicateReplay
ReachedScopedSameName == Scenario = "scoped-same-name" /\ phase = "published" /\ Cardinality(resultSubjects) = 2 /\ duplicateCount = 2
NotReachedScopedSameName == ~ReachedScopedSameName
ReachedHappy == Scenario = "billing" /\ phase = "published" /\ resultId = "provisioned_vs_on_demand" /\ intervalHours = 720 /\ savings = 20 /\ evidenceValid
ReachedAdverse == Scenario = "missing-demand" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid
ReachedMissingRateAdverse == Scenario = "missing-rate" /\ checkId = "autoscaling_minimum_premium" /\ phase = "published" /\ savings = 0 /\ ~evidenceValid /\ ~rateKnown
NotReachedMissingRateAdverse == ~ReachedMissingRateAdverse
ReachedNegativeRateDelta == Scenario = "negative-rate-delta" /\ phase = "published" /\ savings = 0 /\ evidenceValid /\ rateDelta < 0
ReachedBoundary == Scenario = "threshold" /\ phase = "published" /\ resultId = "provisioned_vs_on_demand" /\ savings = 10
ReachedBilling == Scenario = "billing" /\ phase = "published" /\ resultId = "provisioned_vs_on_demand" /\ savings = 20 /\ evidenceValid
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
ReachedShortPremiumObservationUnpriced == Scenario = "short-premium-observation" /\ phase = "published" /\ savings = 0 /\ intervalHours = 24 /\ rateKnown /\ ~evidenceValid
NotReachedShortPremiumObservationUnpriced == ~ReachedShortPremiumObservationUnpriced
NegativeBillingRateDeltaIsIneligible == Scenario = "negative-rate-delta" => (phase = "published" => savings = 0 /\ evidenceValid)
NotReachedQuantityAdverse == ~ReachedQuantityAdverse
NotReachedNegativeQuantityAdverse == ~ReachedNegativeQuantityAdverse
NotReachedNegativePremiumProvisionedAdverse == ~ReachedNegativePremiumProvisionedAdverse
NotReachedNegativePremiumOnDemandAdverse == ~ReachedNegativePremiumOnDemandAdverse
NotReachedMissingIntervalAdverse == ~ReachedMissingIntervalAdverse
NotReachedMissingScopeAdverse == ~ReachedMissingScopeAdverse
NotReachedActiveDemandAdverse == ~ReachedActiveDemandAdverse
NotReachedNegativeRateDelta == ~ReachedNegativeRateDelta
NotReachedHappy == ~ReachedHappy
NotReachedBilling == ~ReachedBilling
NotReachedAdverse == ~ReachedAdverse
NotReachedBoundary == ~ReachedBoundary
====
