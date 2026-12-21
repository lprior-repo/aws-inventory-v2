---- MODULE RdsWaste ----
EXTENDS Naturals, FiniteSets

Ids == {"wrds05.excess_throughput", "wrds05.underused_storage"}
Inputs == {"throughput-valid", "storage-valid", "missing-observation", "short-lookback", "missing-scope", "active-counterexample", "threshold-below", "threshold-equal", "throughput-floor", "duplicate", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region", "recovery-throughput", "recovery-storage"}
ThroughputInputs == {"throughput-valid", "threshold-equal", "recovery-throughput"}
StorageInputs == {"storage-valid", "recovery-storage"}
PricedInputs == ThroughputInputs \cup StorageInputs
NotEligibleInputs == {"active-counterexample", "threshold-below", "throughput-floor"}
AdverseInputs == Inputs \ (PricedInputs \cup NotEligibleInputs)
RecoveryPreviousInputs == {"missing-observation", "short-lookback", "missing-scope", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region"}
VARIABLES phase, input, previousInput, finding, status, savings, count, priceAuthority
vars == <<phase, input, previousInput, finding, status, savings, count, priceAuthority>>

PricedFinding(i) ==
    IF i \in ThroughputInputs THEN "wrds05.excess_throughput"
    ELSE IF i \in StorageInputs THEN "wrds05.underused_storage"
    ELSE "none"

PricedSavings(i) ==
    IF i \in StorageInputs THEN 2
    ELSE IF i \in ThroughputInputs THEN 1
    ELSE 0

Init == /\ phase = "ready" /\ input = "none" /\ previousInput = "none" /\ finding = "none"
        /\ status = "unknown" /\ savings = 0 /\ count = 0 /\ priceAuthority = FALSE

Assess(i) == /\ phase = "ready" /\ i \in Inputs
            /\ (i = "recovery-throughput" => previousInput \in RecoveryPreviousInputs)
            /\ (i = "recovery-storage" => previousInput \in RecoveryPreviousInputs)
            /\ input' = i /\ previousInput' = previousInput /\ phase' = "assessed"
            /\ finding' = IF i \in PricedInputs THEN PricedFinding(i) ELSE "none"
            /\ status' = IF i \in PricedInputs THEN "priced"
                         ELSE (IF i \in NotEligibleInputs THEN "not-eligible" ELSE "unknown")
            /\ savings' = IF i \in PricedInputs THEN PricedSavings(i) ELSE 0
            /\ count' = IF i \in PricedInputs THEN 1 ELSE 0
            /\ priceAuthority' = (i \in PricedInputs)

Reset == /\ phase = "assessed" /\ phase' = "ready" /\ previousInput' = input /\ input' = "none"
         /\ finding' = "none" /\ status' = "unknown" /\ savings' = 0 /\ count' = 0 /\ priceAuthority' = FALSE

Next == Assess("throughput-valid") \/ Assess("storage-valid")
      \/ Assess("missing-observation") \/ Assess("short-lookback")
      \/ Assess("missing-scope") \/ Assess("active-counterexample")
      \/ Assess("threshold-below") \/ Assess("threshold-equal") \/ Assess("throughput-floor") \/ Assess("duplicate")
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
          /\ status \in {"unknown", "not-eligible", "priced"}
          /\ savings \in 0..2 /\ count \in {0,1} /\ priceAuthority \in BOOLEAN
NoSavingsWithoutSkuAuthority ==
    (status = "priced" \/ savings > 0 \/ finding \in Ids) => priceAuthority
MissingSkuAuthorityNoSavings ==
    ~priceAuthority => (status \in {"unknown", "not-eligible"} /\ finding = "none" /\ savings = 0 /\ count = 0)
SinglePublicationRow ==
    (status = "priced" => (finding \in Ids /\ savings > 0 /\ count = 1))
    /\ (status # "priced" => (finding = "none" /\ savings = 0 /\ count = 0))
ResetClearsResult ==
    phase = "ready" => (finding = "none" /\ status = "unknown" /\ savings = 0 /\ count = 0 /\ ~priceAuthority)

PricedThroughput == input = "throughput-valid" /\ status = "priced" /\ finding = "wrds05.excess_throughput" /\ savings > 0 /\ count = 1 /\ priceAuthority
PricedStorage == input = "storage-valid" /\ status = "priced" /\ finding = "wrds05.underused_storage" /\ savings > 0 /\ count = 1 /\ priceAuthority
UnpricedAdverse == input \in AdverseInputs /\ status = "unknown" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
UnpricedActiveCounterexample == input = "active-counterexample" /\ status = "not-eligible" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
AdverseAfterPriced == input \in AdverseInputs /\ previousInput \in {"throughput-valid", "storage-valid"} /\ status = "unknown" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
PricedThresholdEqual == input = "threshold-equal" /\ status = "priced" /\ finding = "wrds05.excess_throughput" /\ savings > 0 /\ count = 1 /\ priceAuthority
UnpricedThresholdBelow == input = "threshold-below" /\ status = "not-eligible" /\ finding = "none" /\ savings = 0 /\ count = 0 /\ ~priceAuthority
PricedThroughputRecovery == input = "recovery-throughput" /\ previousInput \in RecoveryPreviousInputs /\ status = "priced" /\ finding = "wrds05.excess_throughput" /\ savings > 0 /\ count = 1 /\ priceAuthority
PricedStorageRecovery == input = "recovery-storage" /\ previousInput \in RecoveryPreviousInputs /\ status = "priced" /\ finding = "wrds05.underused_storage" /\ savings > 0 /\ count = 1 /\ priceAuthority
NotReachedHappy == ~PricedThroughput
NotReachedStorage == ~PricedStorage
NotReachedAdverse == ~UnpricedAdverse
NotReachedAdverseAfterPriced == ~AdverseAfterPriced
NotReachedActive == ~UnpricedActiveCounterexample
NotReachedEdge == ~PricedThresholdEqual
NotReachedEdgeBelow == ~UnpricedThresholdBelow
NotReachedRecoveryThroughput == ~PricedThroughputRecovery
NotReachedRecoveryStorage == ~PricedStorageRecovery
====