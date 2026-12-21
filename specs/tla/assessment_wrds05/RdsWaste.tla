---- MODULE RdsWaste ----
EXTENDS Naturals, FiniteSets

Ids == {"wrds05.excess_throughput", "wrds05.underused_storage"}
Inputs == {"throughput-valid", "storage-valid", "missing-observation", "short-lookback", "missing-scope", "active-counterexample", "threshold-below", "threshold-equal", "throughput-floor", "duplicate", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region", "recovery-throughput", "recovery-storage"}
VARIABLES phase, input, previousInput, finding, status, savings, count, priceAuthority
vars == <<phase, input, previousInput, finding, status, savings, count, priceAuthority>>

Init == /\ phase = "ready" /\ input = "none" /\ previousInput = "none" /\ finding = "none"
        /\ status = "unknown" /\ savings = 0 /\ count = 0 /\ priceAuthority = FALSE

Assess(i) == /\ phase = "ready" /\ i \in Inputs
            /\ (i = "recovery-throughput" => previousInput \in {"missing-observation", "short-lookback", "missing-scope", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"})
            /\ (i = "recovery-storage" => previousInput \in {"missing-observation", "short-lookback", "missing-scope", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"})
            /\ input' = i /\ previousInput' = previousInput /\ phase' = "assessed"
            /\ finding' = "none"
            /\ status' = IF i = "active-counterexample" \/ i = "throughput-floor" THEN "not-eligible" ELSE "unknown"
            /\ savings' = 0
            /\ count' = 0
            /\ priceAuthority' = FALSE

Reset == /\ phase = "assessed" /\ phase' = "ready" /\ previousInput' = input /\ input' = "none"
         /\ finding' = "none" /\ status' = "unknown" /\ savings' = 0 /\ count' = 0 /\ priceAuthority' = FALSE

Next == Assess("throughput-valid") \/ Assess("storage-valid")
      \/ Assess("missing-observation") \/ Assess("short-lookback")
      \/ Assess("missing-scope") \/ Assess("active-counterexample")
      \/ Assess("threshold-below") \/ Assess("threshold-equal")
      \/ Assess("throughput-floor") \/ Assess("duplicate")
      \/ Assess("missing-price") \/ Assess("unresolved-date") \/ Assess("future-price")
      \/ Assess("future-quote-date")
      \/ Assess("wrong-currency") \/ Assess("wrong-unit") \/ Assess("wrong-region") \/ Assess("wrong-sku")
      \/ Assess("foreign-finding-region")
      \/ Assess("recovery-throughput") \/ Assess("recovery-storage") \/ Reset
Spec == Init /\ [][Next]_vars

TypeOK == /\ phase \in {"ready", "assessed"}
          /\ input \in Inputs \cup {"none"}
          /\ previousInput \in Inputs \cup {"none"}
          /\ finding \in Ids \cup {"none"}
          /\ status \in {"unknown", "not-eligible"}
          /\ savings = 0 /\ count = 0 /\ priceAuthority = FALSE
NoSavingsWithoutSkuAuthority == status = "priced" => FALSE
MissingSkuAuthorityNoSavings == status \in {"unknown", "not-eligible"} /\ finding = "none" /\ savings = 0 /\ ~priceAuthority /\ count = 0
SinglePublicationRow == count = 0
ResetClearsResult == phase = "ready" => finding = "none" /\ savings = 0 /\ status = "unknown"

UnpricedThroughput == input = "throughput-valid" /\ status = "unknown" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
UnpricedStorage == input = "storage-valid" /\ status = "unknown" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
UnpricedAdverse == input \in {"missing-observation", "short-lookback", "missing-scope", "duplicate", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"} /\ status = "unknown" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
UnpricedActiveCounterexample == input = "active-counterexample" /\ status = "not-eligible" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
UnpricedThresholdEqual == input = "threshold-equal" /\ status = "unknown" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
UnpricedThresholdBelow == input = "threshold-below" /\ status = "unknown" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
UnpricedThroughputRecovery == input = "recovery-throughput" /\ previousInput \in {"missing-observation", "short-lookback", "missing-scope", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"} /\ status = "unknown" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
UnpricedStorageRecovery == input = "recovery-storage" /\ previousInput \in {"missing-observation", "short-lookback", "missing-scope", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"} /\ status = "unknown" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
NotReachedHappy == ~UnpricedThroughput
NotReachedStorage == ~UnpricedStorage
NotReachedAdverse == ~UnpricedAdverse
NotReachedActive == ~UnpricedActiveCounterexample
NotReachedEdge == ~UnpricedThresholdEqual
NotReachedEdgeBelow == ~UnpricedThresholdBelow
NotReachedRecoveryThroughput == ~UnpricedThroughputRecovery
NotReachedRecoveryStorage == ~UnpricedStorageRecovery
====
