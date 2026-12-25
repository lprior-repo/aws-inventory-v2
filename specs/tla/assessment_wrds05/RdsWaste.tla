---- MODULE RdsWaste ----
EXTENDS Integers, FiniteSets

Max2(a, b) == IF a >= b THEN a ELSE b

ThroughputId == "wrds05.excess_throughput"
StorageId == "wrds05.underused_storage"
Ids == {ThroughputId, StorageId}
Inputs == {"throughput-valid", "storage-valid", "missing-observation", "short-lookback", "missing-scope", "active-counterexample", "threshold-below", "threshold-equal", "throughput-floor", "duplicate", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region", "recovery-throughput", "recovery-storage", "missing-price-after-valid", "short-lookback-after-valid", "missing-scope-after-valid", "duplicate-after-valid", "active-after-valid"}
PositiveInputs == {"throughput-valid", "storage-valid", "threshold-equal", "recovery-throughput", "recovery-storage"}
UnknownInputs == {"missing-observation", "short-lookback", "missing-scope", "duplicate", "missing-price", "unresolved-date", "future-price", "future-quote-date", "wrong-currency", "wrong-unit", "wrong-region", "wrong-sku", "foreign-finding-region", "missing-price-after-valid", "short-lookback-after-valid", "missing-scope-after-valid", "duplicate-after-valid"}
RecoveryPreviousInputs == PositiveInputs
ContractProvisioned == 1000
MaxP95 == 250
ContractAllocated == 1000
MaxUsed == 200
ThroughputRate == 2000000
StorageRate == 1000000

EvidenceRecord(kind, provisioned, p95, allocated, maxUsed, scope, lookback, priceOk, integrity, threshold) ==
    [kind |-> kind, provisioned |-> provisioned, p95 |-> p95, allocated |-> allocated,
     maxUsed |-> maxUsed, scope |-> scope, lookback |-> lookback, priceOk |-> priceOk,
     integrity |-> integrity, threshold |-> threshold]

ThroughputEvidence(p95) == EvidenceRecord("throughput", ContractProvisioned, p95, 0, 0, TRUE, 720, TRUE, "ok", 0)
StorageEvidence(maxUsed) == EvidenceRecord("storage", 0, 0, ContractAllocated, maxUsed, TRUE, 720, TRUE, "ok", 0)

Evidence(i) ==
    CASE i = "throughput-valid" -> ThroughputEvidence(250)
         [] i = "recovery-throughput" -> ThroughputEvidence(250)
         [] i = "storage-valid" -> StorageEvidence(200)
         [] i = "recovery-storage" -> StorageEvidence(200)
         [] i = "threshold-equal" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "ok", 1500000000)
         [] i = "threshold-below" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "ok", 1500000001)
         [] i = "active-counterexample" \/ i = "active-after-valid" -> ThroughputEvidence(251)
         [] i = "throughput-floor" -> EvidenceRecord("throughput", 999, 0, 0, 0, TRUE, 720, TRUE, "ok", 0)
         [] i = "missing-observation" -> EvidenceRecord("throughput", ContractProvisioned, -1, 0, 0, TRUE, 720, TRUE, "ok", 0)
         [] i = "short-lookback" \/ i = "short-lookback-after-valid" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 719, TRUE, "ok", 0)
         [] i = "missing-scope" \/ i = "missing-scope-after-valid" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, FALSE, 720, TRUE, "ok", 0)
         [] i = "missing-price" \/ i = "missing-price-after-valid" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, FALSE, "ok", 0)
         [] i = "duplicate" \/ i = "duplicate-after-valid" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "duplicate", 0)
         [] i = "unresolved-date" \/ i = "future-price" \/ i = "future-quote-date" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "invalid-date", 0)
         [] i = "wrong-currency" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "wrong-currency", 0)
         [] i = "wrong-unit" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "wrong-unit", 0)
         [] i = "wrong-region" \/ i = "foreign-finding-region" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "wrong-region", 0)
         [] i = "wrong-sku" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "wrong-sku", 0)
         [] OTHER -> EvidenceRecord("throughput", ContractProvisioned, -1, 0, 0, TRUE, 720, TRUE, "ok", 0)

IntegrityReason(ev) ==
    CASE ev.integrity = "duplicate" -> "duplicate-evidence"
         [] ev.integrity = "invalid-date" -> "invalid-price-date"
         [] ev.integrity = "wrong-currency" -> "wrong-currency"
         [] ev.integrity = "wrong-unit" -> "wrong-unit"
         [] ev.integrity = "wrong-region" -> "wrong-region"
         [] ev.integrity = "wrong-sku" -> "wrong-sku"
         [] OTHER -> "none"

UnknownResult(reason) == [status |-> "unknown", finding |-> "none", component |-> 0, reason |-> reason]
NotEligibleResult == [status |-> "not-eligible", finding |-> "none", component |-> 0, reason |-> "active-use-or-no-excess"]
BelowThresholdResult == [status |-> "below-threshold", finding |-> "none", component |-> 0, reason |-> "below-threshold"]
PricedResult(id, delta) == [status |-> "priced", finding |-> id, component |-> delta, reason |-> "none"]

ThroughputDelta(ev) == (ContractProvisioned - ev.p95) * ThroughputRate
StorageDelta(ev) == (ContractAllocated - Max2(ev.maxUsed + 20, 100)) * StorageRate

OutcomeFrom(ev) ==
    IF ev.integrity # "ok" THEN UnknownResult(IntegrityReason(ev))
    ELSE IF ev.kind = "throughput" THEN
        IF ev.p95 = -1 THEN UnknownResult("missing-observation")
        ELSE IF ev.lookback < 720 THEN UnknownResult("insufficient-lookback")
        ELSE IF ~ev.scope THEN UnknownResult("missing-dependency-scope")
        ELSE IF ev.provisioned # ContractProvisioned \/ ev.p95 > MaxP95 THEN NotEligibleResult
        ELSE IF ~ev.priceOk THEN UnknownResult("missing-price-authority")
        ELSE IF ThroughputDelta(ev) < ev.threshold THEN BelowThresholdResult
        ELSE PricedResult(ThroughputId, ThroughputDelta(ev))
    ELSE IF ev.maxUsed = -1 THEN UnknownResult("missing-observation")
    ELSE IF ev.lookback < 720 THEN UnknownResult("insufficient-lookback")
    ELSE IF ~ev.scope THEN UnknownResult("missing-dependency-scope")
    ELSE IF ev.allocated # ContractAllocated \/ ev.maxUsed > MaxUsed THEN NotEligibleResult
    ELSE IF ~ev.priceOk THEN UnknownResult("missing-price-authority")
    ELSE IF StorageDelta(ev) < ev.threshold THEN BelowThresholdResult
    ELSE PricedResult(StorageId, StorageDelta(ev))

VARIABLES phase, input, previousInput, finding, status, count, priceAuthority, coreStatus, coreFinding, component, reason, evidence
vars == <<phase, input, previousInput, finding, status, count, priceAuthority, coreStatus, coreFinding, component, reason, evidence>>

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
        /\ evidence = EvidenceRecord("throughput", 0, -1, 0, -1, FALSE, 0, FALSE, "ok", 0)

Assess(i) ==
    /\ phase = "ready"
    /\ i \in Inputs
    /\ (i = "recovery-throughput" => previousInput \in RecoveryPreviousInputs)
    /\ (i = "recovery-storage" => previousInput \in RecoveryPreviousInputs)
    /\ input' = i
    /\ evidence' = Evidence(i)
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
    /\ LET result == OutcomeFrom(evidence)
       IN /\ coreStatus' = result.status
          /\ coreFinding' = result.finding
          /\ component' = result.component
          /\ reason' = result.reason
          /\ status' = IF result.status = "priced" THEN "priced" ELSE "unknown"
          /\ finding' = IF result.status = "priced" THEN result.finding ELSE "none"
          /\ count' = IF result.status = "priced" THEN 1 ELSE 0
          /\ priceAuthority' = (result.status = "priced")
    /\ phase' = phase
    /\ input' = input
    /\ previousInput' = previousInput
    /\ evidence' = evidence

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
    /\ evidence' = EvidenceRecord("throughput", 0, -1, 0, -1, FALSE, 0, FALSE, "ok", 0)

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
    /\ component \in {0, 780000000, 1500000000}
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
CoreIdMatchesEvidence ==
    (evidence.kind = "throughput" /\ coreFinding = ThroughputId)
    \/ (evidence.kind = "storage" /\ coreFinding = StorageId)
    \/ coreFinding = "none"
PublishedThroughput ==
    phase = "assessed" /\ input = "throughput-valid" /\ coreStatus = "priced"
    /\ coreFinding = ThroughputId /\ component = 1500000000
    /\ priceAuthority /\ status = "priced" /\ finding = ThroughputId /\ count = 1
PublishedStorage ==
    phase = "assessed" /\ input = "storage-valid" /\ coreStatus = "priced"
    /\ coreFinding = StorageId /\ component = 780000000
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
    /\ previousInput \in PositiveInputs /\ coreStatus = "unknown"
    /\ coreFinding = "none" /\ component = 0 /\ reason # "none"
    /\ status = "unknown" /\ finding = "none" /\ count = 0 /\ ~priceAuthority
ThresholdEqualPublished ==
    phase = "assessed" /\ input = "threshold-equal" /\ coreStatus = "priced"
    /\ coreFinding = ThroughputId /\ component = 1500000000 /\ status = "priced"
    /\ finding = ThroughputId /\ count = 1 /\ priceAuthority
UnpricedThresholdBelow ==
    phase = "assessed" /\ input = "threshold-below" /\ coreStatus = "below-threshold"
    /\ coreFinding = "none" /\ component = 0 /\ reason = "below-threshold"
    /\ status = "unknown" /\ finding = "none" /\ count = 0
PublishedThroughputRecovery ==
    phase = "assessed" /\ input = "recovery-throughput"
    /\ previousInput \in RecoveryPreviousInputs /\ coreStatus = "priced"
    /\ coreFinding = ThroughputId /\ component = 1500000000
    /\ priceAuthority /\ status = "priced" /\ finding = ThroughputId /\ count = 1
PublishedStorageRecovery ==
    phase = "assessed" /\ input = "recovery-storage"
    /\ previousInput \in RecoveryPreviousInputs /\ coreStatus = "priced"
    /\ coreFinding = StorageId /\ component = 780000000
    /\ priceAuthority /\ status = "priced" /\ finding = StorageId /\ count = 1
NotReachedHappy == ~PublishedThroughput
NotReachedStorage == ~PublishedStorage
NotReachedAdverse == ~UnpricedAdverse
NotReachedAdverseAfterValidInput == ~UnpricedAdverseAfterValidInput
UnpricedActiveAfterValidInput ==
    phase = "assessed" /\ input = "active-after-valid"
    /\ previousInput \in PositiveInputs /\ coreStatus = "not-eligible"
    /\ component = 0 /\ ~priceAuthority /\ status = "unknown"
    /\ finding = "none" /\ count = 0
NotReachedActiveAfterValidInput == ~UnpricedActiveAfterValidInput
NotReachedActive == ~UnpricedActiveCounterexample
NotReachedEdge == ~ThresholdEqualPublished
NotReachedEdgeBelow == ~UnpricedThresholdBelow
NotReachedRecoveryThroughput == ~PublishedThroughputRecovery
NotReachedRecoveryStorage == ~PublishedStorageRecovery
====
