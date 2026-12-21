---- MODULE RdsWaste ----
EXTENDS Naturals, FiniteSets

Ids == {"wrds05.excess_throughput", "wrds05.underused_storage"}
Inputs == {"throughput-valid", "storage-valid", "missing-observation", "short-lookback", "missing-scope", "active-counterexample", "threshold-below", "threshold-equal", "throughput-floor", "duplicate", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region", "recovery-throughput", "recovery-storage"}
CONSTANTS SavingsThreshold, ThroughputSavings, StorageSavings
ASSUME SavingsThreshold = 100 /\ ThroughputSavings = 984 /\ StorageSavings = 300
VARIABLES phase, input, previousInput, finding, status, savings, count, priceAuthority
vars == <<phase, input, previousInput, finding, status, savings, count, priceAuthority>>

Init == /\ phase = "ready" /\ input = "none" /\ previousInput = "none" /\ finding = "none"
        /\ status = "unknown" /\ savings = 0 /\ count = 0 /\ priceAuthority = FALSE

Assess(i) == /\ phase = "ready" /\ i \in Inputs
            /\ (i = "recovery-throughput" => previousInput \in {"missing-observation", "short-lookback", "missing-scope", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"})
            /\ (i = "recovery-storage" => previousInput \in {"missing-observation", "short-lookback", "missing-scope", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"})
            /\ input' = i /\ previousInput' = previousInput /\ phase' = "assessed"
            /\ finding' = IF i \in {"throughput-valid", "recovery-throughput", "threshold-equal"} THEN "wrds05.excess_throughput"
                ELSE IF i \in {"storage-valid", "recovery-storage"} THEN "wrds05.underused_storage" ELSE "none"
            /\ status' = IF i \in {"throughput-valid", "storage-valid", "threshold-equal", "recovery-throughput", "recovery-storage"} THEN "priced"
                ELSE IF i = "threshold-below" THEN "below-threshold"
                ELSE IF i = "active-counterexample" \/ i = "throughput-floor" THEN "not-eligible"
                ELSE "unknown"
            /\ savings' = IF i \in {"throughput-valid", "recovery-throughput"} THEN ThroughputSavings
                ELSE IF i \in {"storage-valid", "recovery-storage"} THEN StorageSavings
                ELSE IF i = "threshold-equal" THEN SavingsThreshold ELSE 0
            /\ count' = 1
            /\ priceAuthority' = i \in {"throughput-valid", "storage-valid", "threshold-equal", "recovery-throughput", "recovery-storage"}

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
          /\ status \in {"unknown", "priced", "below-threshold", "not-eligible"}
          /\ savings \in 0..ThroughputSavings /\ count \in 0..1 /\ priceAuthority \in BOOLEAN
NoUnknownSavings == status = "priced" => savings > 0 /\ finding \in Ids /\ priceAuthority
MissingPriceUnknown == input \in {"missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"} => status = "unknown" /\ finding = "none" /\ savings = 0 /\ ~priceAuthority
PriceAuthorityForSavings == status = "priced" => priceAuthority
AuthorityIdentityPresent == priceAuthority => input \in {"throughput-valid", "storage-valid", "threshold-equal", "recovery-throughput", "recovery-storage"}
SinglePublicationRow == count <= 1
ResetClearsResult == phase = "ready" => finding = "none" /\ savings = 0 /\ status = "unknown"

HappyThroughput == input \in {"throughput-valid", "recovery-throughput"} /\ finding = "wrds05.excess_throughput" /\ status = "priced" /\ savings = ThroughputSavings
HappyStorage == input \in {"storage-valid", "recovery-storage"} /\ finding = "wrds05.underused_storage" /\ status = "priced" /\ savings = StorageSavings
AdverseUnknown == input \in {"missing-observation", "short-lookback", "missing-scope", "duplicate"} /\ status = "unknown" /\ finding = "none" /\ savings = 0
AdverseNoPrice == input \in {"missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"} /\ status = "unknown" /\ finding = "none" /\ savings = 0 /\ ~priceAuthority
RecoveryAdverseInputs == {"missing-observation", "short-lookback", "missing-scope", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"}
RecoveryThroughput == input = "recovery-throughput" /\ previousInput \in RecoveryAdverseInputs /\ finding = "wrds05.excess_throughput" /\ status = "priced" /\ savings = ThroughputSavings /\ priceAuthority
RecoveryStorage == input = "recovery-storage" /\ previousInput \in RecoveryAdverseInputs /\ finding = "wrds05.underused_storage" /\ status = "priced" /\ savings = StorageSavings /\ priceAuthority
AdverseNotEligible == input \in {"active-counterexample", "throughput-floor"} /\ status = "not-eligible" /\ finding = "none" /\ savings = 0
EdgeEqual == input = "threshold-equal" /\ status = "priced" /\ savings = SavingsThreshold
EdgeBelow == input = "threshold-below" /\ status = "below-threshold" /\ savings = 0

NotReachedHappy == ~HappyThroughput
NotReachedAdverse == ~(AdverseUnknown \/ AdverseNotEligible \/ AdverseNoPrice)
NotReachedEdge == ~EdgeEqual
NotReachedEdgeBelow == ~EdgeBelow
NotReachedRecoveryThroughput == ~RecoveryThroughput
NotReachedRecoveryStorage == ~RecoveryStorage
====
