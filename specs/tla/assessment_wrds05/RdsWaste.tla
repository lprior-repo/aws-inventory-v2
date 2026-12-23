---- MODULE RdsWaste ----
EXTENDS Naturals, FiniteSets

ThroughputId == "wrds05.excess_throughput"
StorageId == "wrds05.underused_storage"
Ids == {ThroughputId, StorageId}
Inputs == {"throughput-valid", "storage-valid", "throughput-near-miss", "throughput-incomplete", "storage-near-miss", "storage-incomplete", "missing-observation", "short-lookback", "missing-scope", "storage-constraints-unclear", "active-counterexample", "threshold-below", "threshold-equal", "throughput-floor", "duplicate", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region", "recovery-throughput", "recovery-storage", "missing-price-after-valid", "short-lookback-after-valid", "missing-scope-after-valid", "duplicate-after-valid", "active-after-valid"}
ThroughputInputs == {"throughput-valid", "threshold-equal", "recovery-throughput"}
StorageInputs == {"storage-valid", "recovery-storage"}
PricedInputs == ThroughputInputs \cup StorageInputs
ThroughputProvisioned(i) == IF i \in (ThroughputInputs \cup {"throughput-near-miss", "throughput-incomplete", "active-counterexample", "active-after-valid"}) THEN 1000 ELSE 0
ThroughputP95(i) == IF i \in {"throughput-near-miss", "active-counterexample", "active-after-valid"} THEN 251 ELSE IF i \in ThroughputInputs THEN 250 ELSE 0
ThroughputObservationPresent(i) == i \notin {"missing-observation"}
ThroughputHours(i) == IF i = "throughput-incomplete" THEN 719 ELSE 720
StorageAllocated(i) == IF i \in {"storage-valid", "storage-near-miss", "storage-incomplete", "recovery-storage", "active-counterexample", "active-after-valid"} THEN 1000 ELSE 0
StorageMaximumUsed(i) == IF i = "storage-near-miss" THEN 201 ELSE IF i \in (StorageInputs \cup {"active-counterexample", "active-after-valid"}) THEN 200 ELSE 0
StorageObservationPresent(i) == i \notin {"missing-observation"}
StorageConstraintsClear(i) == i \notin {"storage-constraints-unclear"}
StorageHours(i) == IF i = "storage-incomplete" THEN 719 ELSE 720
ThroughputPredicate(i) == ThroughputProvisioned(i) = 1000 /\ ThroughputObservationPresent(i) /\ ThroughputP95(i) <= 250 /\ ThroughputHours(i) >= 720
StoragePredicate(i) == StorageAllocated(i) = 1000 /\ StorageObservationPresent(i) /\ StorageMaximumUsed(i) <= 200 /\ StorageConstraintsClear(i) /\ StorageHours(i) >= 720
ThroughputSavings(i) == (ThroughputProvisioned(i) - ThroughputP95(i)) * 2000000
StorageTarget(i) == MAX({100, StorageMaximumUsed(i) + 20})
StorageSavings(i) == (StorageAllocated(i) - StorageTarget(i)) * 1000000
SavingsThreshold(i) == IF i = "threshold-equal" THEN ThroughputSavings(i) ELSE 100
UnknownInputs == {"missing-observation", "short-lookback", "missing-scope", "duplicate", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region", "missing-price-after-valid", "short-lookback-after-valid", "missing-scope-after-valid", "duplicate-after-valid"}
RecoveryPreviousInputs == PricedInputs
VARIABLES phase, input, previousInput, finding, status, count, priceAuthority, coreStatus, coreFinding, component, reason
vars == <<phase, input, previousInput, finding, status, count, priceAuthority, coreStatus, coreFinding, component, reason>>

Init == /\ phase = "ready"
        /\ input = "none"
        /\ previousInput = "none"
        /\ finding = "none"
        /\ status = "unknown"
        /\ count = 0
        /\ priceAuthority = FALSE
        /\ coreStatus = "unknown"
        /\ coreFinding = "none"
        /\ component = 0
        /\ reason = "none"

Outcome(i) ==
    IF i \in UnknownInputs \/ i = "storage-constraints-unclear" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "missing-evidence"]
    ELSE IF i \in ThroughputInputs \/ i = "throughput-near-miss" \/ i = "throughput-incomplete" THEN
        IF ~ThroughputObservationPresent(i) \/ ThroughputHours(i) < 720 THEN
            [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "missing-evidence"]
        ELSE IF ThroughputPredicate(i) /\ ThroughputSavings(i) >= SavingsThreshold(i) THEN
            [status |-> "priced", finding |-> ThroughputId, component |-> ThroughputSavings(i), reason |-> "none"]
        ELSE IF ThroughputPredicate(i) THEN
            [status |-> "below-threshold", finding |-> "none", component |-> 0, reason |-> "below-threshold"]
        ELSE [status |-> "not-eligible", finding |-> "none", component |-> 0, reason |-> "active-use-or-no-excess"]
    ELSE IF i \in StorageInputs \/ i = "storage-near-miss" \/ i = "storage-incomplete" THEN
        IF ~StorageObservationPresent(i) \/ StorageHours(i) < 720 THEN
            [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "missing-evidence"]
        ELSE IF StoragePredicate(i) /\ StorageSavings(i) >= SavingsThreshold(i) THEN
            [status |-> "priced", finding |-> StorageId, component |-> StorageSavings(i), reason |-> "none"]
        ELSE IF StoragePredicate(i) THEN
            [status |-> "below-threshold", finding |-> "none", component |-> 0, reason |-> "below-threshold"]
        ELSE [status |-> "not-eligible", finding |-> "none", component |-> 0, reason |-> "active-use-or-no-excess"]
    ELSE IF i = "throughput-floor" /\ ThroughputPredicate(i) THEN
        [status |-> "priced", finding |-> ThroughputId, component |-> ThroughputSavings(i), reason |-> "none"]
    ELSE IF i = "threshold-below" THEN
        [status |-> "below-threshold", finding |-> "none", component |-> 0, reason |-> "below-threshold"]
    ELSE IF i = "active-counterexample" \/ i = "throughput-floor" THEN
        [status |-> "not-eligible", finding |-> "none", component |-> 0, reason |-> "active-use-or-no-excess"]
    ELSE IF i = "missing-observation" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "missing-observation"]
    ELSE IF i = "short-lookback" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "insufficient-lookback"]
    ELSE IF i = "missing-scope" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "missing-dependency-scope"]
    ELSE IF i = "duplicate" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "duplicate-evidence"]
    ELSE IF i = "missing-price" \/ i = "missing-price-after-valid" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "missing-price-authority"]
    ELSE IF i = "short-lookback-after-valid" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "insufficient-lookback"]
    ELSE IF i = "missing-scope-after-valid" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "missing-dependency-scope"]
    ELSE IF i = "duplicate-after-valid" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "duplicate-evidence"]
    ELSE IF i = "active-after-valid" THEN
        [status |-> "not-eligible", finding |-> "none", component |-> 0, reason |-> "active-use-or-no-excess"]
    ELSE IF i = "unresolved-date" \/ i = "future-price" \/ i = "future-quote-date" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "invalid-price-date"]
    ELSE IF i = "wrong-currency" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "wrong-currency"]
    ELSE IF i = "wrong-unit" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "wrong-unit"]
    ELSE IF i = "wrong-region" \/ i = "foreign-finding-region" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "wrong-region"]
    ELSE IF i = "wrong-sku" THEN
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "wrong-sku"]
    ELSE
        [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> "unknown-input"]

Assess(i) ==
    /\ phase = "ready"
    /\ i \in Inputs
    /\ (i = "recovery-throughput" => previousInput \in RecoveryPreviousInputs)
    /\ (i = "recovery-storage" => previousInput \in RecoveryPreviousInputs)
    /\ input' = i
    /\ phase' = "assessed"
    /\ finding' = "none"
    /\ status' = "unknown"
    /\ count' = 0
    /\ priceAuthority' = FALSE
    /\ coreStatus' = "unknown"
    /\ coreFinding' = "none"
    /\ component' = 0
    /\ reason' = "none"
    /\ UNCHANGED previousInput

Classify ==
    /\ phase = "assessed"
    /\ LET result == Outcome(input)
       IN /\ coreStatus' = result.status
          /\ coreFinding' = result.finding
          /\ component' = result.component
          /\ reason' = result.reason
          /\ status' = IF result.status = "priced" /\ input \in PricedInputs THEN "priced" ELSE "unknown"
          /\ finding' = IF result.status = "priced" /\ input \in PricedInputs THEN result.finding ELSE "none"
          /\ count' = IF result.status = "priced" /\ input \in PricedInputs THEN 1 ELSE 0
    /\ phase' = phase
    /\ input' = input
    /\ previousInput' = previousInput
    /\ priceAuthority' = (input \in PricedInputs)

Reset ==
    /\ phase = "assessed"
    /\ phase' = "ready"
    /\ previousInput' = input
    /\ input' = "none"
    /\ finding' = "none"
    /\ status' = "unknown"
    /\ count' = 0
    /\ priceAuthority' = FALSE
    /\ coreStatus' = "unknown"
    /\ coreFinding' = "none"
    /\ component' = 0
    /\ reason' = "none"

Next == (\E i \in Inputs : Assess(i)) \/ Classify \/ Reset
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "assessed"}
    /\ input \in Inputs \cup {"none"}
    /\ previousInput \in Inputs \cup {"none"}
    /\ finding \in Ids \cup {"none"}
    /\ status \in {"unknown", "not-eligible", "priced"}
    /\ count \in {0, 1}
    /\ priceAuthority \in BOOLEAN
    /\ coreStatus \in {"unknown", "not-eligible", "priced", "below-threshold"}
    /\ coreFinding \in Ids \cup {"none"}
    /\ component \in {0, 100, 300000000, 984000000}
    /\ reason \in {"none", "below-threshold", "active-use-or-no-excess", "missing-observation", "insufficient-lookback", "missing-dependency-scope", "duplicate-evidence", "missing-price-authority", "invalid-price-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "unknown-input"}
NoOutputWithoutSkuAuthority ==
    (status = "priced" \/ finding \in Ids \/ count = 1) => priceAuthority
MissingSkuAuthorityHasNoOutput ==
    ~priceAuthority => (status = "unknown" /\ finding = "none" /\ count = 0)
SinglePublicationRow ==
    (status = "priced" => (finding \in Ids /\ count = 1))
    /\ (status # "priced" => (finding = "none" /\ count = 0))
ResetClearsResult ==
    phase = "ready" => (finding = "none" /\ status = "unknown" /\ count = 0 /\ ~priceAuthority
        /\ coreStatus = "unknown" /\ coreFinding = "none" /\ component = 0 /\ reason = "none")
CoreResultShape ==
    (coreStatus = "priced" => (coreFinding \in Ids /\ component > 0 /\ reason = "none"))
    /\ (coreStatus # "priced" => (coreFinding = "none" /\ component = 0))
CoreIdMatchesInput ==
    (input \in ThroughputInputs /\ coreFinding = ThroughputId)
    \/ (input \in StorageInputs /\ coreFinding = StorageId)
    \/ coreFinding = "none"
PublishedThroughput ==
    phase = "assessed" /\ input = "throughput-valid" /\ coreStatus = "priced"
    /\ coreFinding = ThroughputId /\ component = 984000000
    /\ priceAuthority /\ status = "priced" /\ finding = ThroughputId /\ count = 1
PublishedStorage ==
    phase = "assessed" /\ input = "storage-valid" /\ coreStatus = "priced"
    /\ coreFinding = StorageId /\ component = 300000000
    /\ priceAuthority /\ status = "priced" /\ finding = StorageId /\ count = 1
UnpricedAdverse ==
    phase = "assessed" /\ input \in UnknownInputs /\ coreStatus = "unknown"
    /\ coreFinding = "none" /\ component = 0 /\ reason # "none"
    /\ status = "unknown" /\ finding = "none" /\ count = 0 /\ ~priceAuthority
UnpricedActiveCounterexample ==
    phase = "assessed" /\ input = "active-counterexample" /\ coreStatus = "not-eligible"
    /\ coreFinding = "none" /\ component = 0 /\ status = "unknown"
    /\ finding = "none" /\ count = 0 /\ ~priceAuthority
UnpricedAdverseAfterValidInput ==
    phase = "assessed" /\ input \in UnknownInputs
    /\ previousInput \in PricedInputs /\ coreStatus = "unknown"
    /\ coreFinding = "none" /\ component = 0 /\ reason # "none"
    /\ status = "unknown" /\ finding = "none" /\ count = 0 /\ ~priceAuthority
ThresholdEqualPublished ==
    phase = "assessed" /\ input = "threshold-equal" /\ coreStatus = "priced"
    /\ coreFinding = ThroughputId /\ component = 984000000 /\ status = "priced"
    /\ finding = ThroughputId /\ count = 1 /\ priceAuthority
UnpricedThresholdBelow ==
    phase = "assessed" /\ input = "threshold-below" /\ coreStatus = "below-threshold"
    /\ coreFinding = "none" /\ component = 0 /\ reason = "below-threshold"
    /\ status = "unknown" /\ finding = "none" /\ count = 0
PublishedThroughputRecovery ==
    phase = "assessed" /\ input = "recovery-throughput"
    /\ previousInput \in RecoveryPreviousInputs /\ coreStatus = "priced"
    /\ coreFinding = ThroughputId /\ component = 984000000
    /\ priceAuthority /\ status = "priced" /\ finding = ThroughputId /\ count = 1
PublishedStorageRecovery ==
    phase = "assessed" /\ input = "recovery-storage"
    /\ previousInput \in RecoveryPreviousInputs /\ coreStatus = "priced"
    /\ coreFinding = StorageId /\ component = 300000000
    /\ priceAuthority /\ status = "priced" /\ finding = StorageId /\ count = 1
NotReachedHappy == ~PublishedThroughput
NotReachedStorage == ~PublishedStorage
NotReachedAdverse == ~UnpricedAdverse
NotReachedAdverseAfterValidInput == ~UnpricedAdverseAfterValidInput
UnpricedActiveAfterValidInput ==
    phase = "assessed" /\ input = "active-after-valid"
    /\ previousInput \in PricedInputs /\ coreStatus = "not-eligible"
    /\ component = 0 /\ ~priceAuthority /\ status = "unknown"
    /\ finding = "none" /\ count = 0
NotReachedActiveAfterValidInput == ~UnpricedActiveAfterValidInput
NotReachedActive == ~UnpricedActiveCounterexample
NotReachedEdge == ~ThresholdEqualPublished
NotReachedEdgeBelow == ~UnpricedThresholdBelow
NotReachedRecoveryThroughput == ~PublishedThroughputRecovery
NotReachedRecoveryStorage == ~PublishedStorageRecovery
====
