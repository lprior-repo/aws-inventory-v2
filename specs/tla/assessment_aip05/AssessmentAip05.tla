---------------- MODULE AssessmentAip05 ----------------
EXTENDS Integers, FiniteSets

CONSTANTS Scenario, CapacityRate, IopsRate, ThroughputRate
Scenarios == {"happy", "failure", "recovery", "edge", "region-failure", "region-recovery",
              "sku-failure", "sku-recovery", "inclusions-failure", "inclusions-recovery"}
ASSUME Scenario \in Scenarios
ASSUME CapacityRate \in {1, 2}
ASSUME IopsRate \in {1, 2}
ASSUME ThroughputRate \in {1, 2}

VARIABLES phase, source, selected, capacityPresent, inclusionPresent, capacity, includedIops, includedThroughput,
          provisionedIops, provisionedThroughput, excessIops, excessThroughput, chargedCapacity,
          chargedIops, chargedThroughput, status, lastFailure, failureSeen
vars == <<phase, source, selected, capacityPresent, inclusionPresent, capacity, includedIops, includedThroughput,
         provisionedIops, provisionedThroughput, excessIops, excessThroughput, chargedCapacity,
         chargedIops, chargedThroughput, status, lastFailure, failureSeen>>

NoSource == "none"
NoSku == "none"
Statuses == {"unknown", "priced", "unpriced"}
Phases == {"previous", "input", "resolved", "calculated", "complete", "failed", "recovered"}
FailureReasons == {"MissingCapacity", "MissingInclusions", "MissingRate", "RegionMismatch",
                   "UnitMismatch", "Overflow"}
Quantities == 0..6
SourceIdentity == {"aws/us-east-1/source-v1", "aws/eu-west-1/source-v1"}
PriceSourceValid == source \in SourceIdentity
MatchingRegion == source = "aws/us-east-1/source-v1"
Published == phase \in {"previous", "complete", "recovered"}

Init ==
    /\ phase = "previous"
    /\ source = "aws/us-east-1/source-v1"
    /\ selected = "sku-gp3"
    /\ capacityPresent = TRUE
    /\ inclusionPresent = TRUE
    /\ capacity = 2
    /\ includedIops = 2
    /\ includedThroughput = 2
    /\ provisionedIops = 4
    /\ provisionedThroughput = 4
    /\ excessIops = provisionedIops - includedIops
    /\ excessThroughput = provisionedThroughput - includedThroughput
    /\ chargedCapacity = capacity * CapacityRate
    /\ chargedIops = excessIops * IopsRate
    /\ chargedThroughput = excessThroughput * ThroughputRate
    /\ status = "priced"
    /\ lastFailure = "none"
    /\ failureSeen = FALSE

BeginRequest ==
    /\ phase = "previous"
    /\ phase' = "input"
    /\ capacityPresent' = ~(Scenario = "failure" \/ Scenario = "recovery")
    /\ inclusionPresent' = ~(Scenario = "inclusions-failure" \/ Scenario = "inclusions-recovery")
    /\ source' = IF Scenario \in {"region-failure", "region-recovery"}
                 THEN "aws/eu-west-1/source-v1" ELSE source
    /\ selected' = IF Scenario \in {"sku-failure", "sku-recovery"} THEN NoSku ELSE selected
    /\ provisionedIops' = IF Scenario = "edge" THEN 2 ELSE 4
    /\ provisionedThroughput' = IF Scenario = "edge" THEN 3 ELSE 4
    /\ excessIops' = 0
    /\ excessThroughput' = 0
    /\ chargedCapacity' = 0
    /\ chargedIops' = 0
    /\ chargedThroughput' = 0
    /\ status' = "unknown"
    /\ lastFailure' = "none"
    /\ failureSeen' = FALSE
    /\ UNCHANGED <<capacity, includedIops, includedThroughput>>

ResolveLocal ==
    /\ phase = "input"
    /\ MatchingRegion
    /\ selected = "sku-gp3"
    /\ phase' = "resolved"
    /\ UNCHANGED <<source, selected, capacityPresent, inclusionPresent, capacity, includedIops,
                   includedThroughput, provisionedIops, provisionedThroughput,
                   excessIops, excessThroughput, chargedCapacity, chargedIops,
                   chargedThroughput, status, lastFailure, failureSeen>>

RejectRegion ==
    /\ phase = "input"
    /\ ~MatchingRegion
    /\ phase' = "failed"
    /\ status' = "unpriced"
    /\ lastFailure' = "RegionMismatch"
    /\ failureSeen' = TRUE
    /\ UNCHANGED <<source, selected, capacityPresent, inclusionPresent, capacity, includedIops,
                   includedThroughput, provisionedIops, provisionedThroughput,
                   excessIops, excessThroughput, chargedCapacity, chargedIops,
                   chargedThroughput>>

RejectMissingSku ==
    /\ phase = "input"
    /\ MatchingRegion
    /\ selected = NoSku
    /\ phase' = "failed"
    /\ status' = "unpriced"
    /\ lastFailure' = "MissingRate"
    /\ failureSeen' = TRUE
    /\ UNCHANGED <<source, selected, capacityPresent, inclusionPresent, capacity, includedIops,
                   includedThroughput, provisionedIops, provisionedThroughput,
                   excessIops, excessThroughput, chargedCapacity, chargedIops,
                   chargedThroughput>>

RejectMissingCapacity ==
    /\ phase = "resolved"
    /\ ~capacityPresent
    /\ phase' = "failed"
    /\ status' = "unknown"
    /\ lastFailure' = "MissingCapacity"
    /\ failureSeen' = TRUE
    /\ UNCHANGED <<source, selected, capacityPresent, inclusionPresent, capacity, includedIops,
                   includedThroughput, provisionedIops, provisionedThroughput,
                   excessIops, excessThroughput, chargedCapacity, chargedIops,
                   chargedThroughput>>

RejectMissingInclusions ==
    /\ phase = "resolved"
    /\ capacityPresent
    /\ ~inclusionPresent
    /\ phase' = "failed"
    /\ status' = "unknown"
    /\ lastFailure' = "MissingInclusions"
    /\ failureSeen' = TRUE
    /\ UNCHANGED <<source, selected, capacityPresent, inclusionPresent, capacity, includedIops,
                   includedThroughput, provisionedIops, provisionedThroughput,
                   excessIops, excessThroughput, chargedCapacity, chargedIops,
                   chargedThroughput>>

ComputeExcess ==
    /\ phase = "resolved"
    /\ capacityPresent
    /\ inclusionPresent
    /\ excessIops' = IF provisionedIops > includedIops THEN provisionedIops - includedIops ELSE 0
    /\ excessThroughput' = IF provisionedThroughput > includedThroughput
                           THEN provisionedThroughput - includedThroughput ELSE 0
    /\ phase' = "calculated"
    /\ UNCHANGED <<source, selected, capacityPresent, inclusionPresent, capacity, includedIops,
                   includedThroughput, provisionedIops, provisionedThroughput,
                   chargedCapacity, chargedIops, chargedThroughput, status,
                   lastFailure, failureSeen>>

PublishComponents ==
    /\ phase = "calculated"
    /\ inclusionPresent
    /\ PriceSourceValid
    /\ selected = "sku-gp3"
    /\ chargedCapacity' = capacity * CapacityRate
    /\ chargedIops' = excessIops * IopsRate
    /\ chargedThroughput' = excessThroughput * ThroughputRate
    /\ status' = "priced"
    /\ phase' = IF failureSeen THEN "recovered" ELSE "complete"
    /\ lastFailure' = IF failureSeen THEN lastFailure ELSE "none"
    /\ UNCHANGED <<source, selected, capacityPresent, inclusionPresent, capacity, includedIops,
                   includedThroughput, provisionedIops, provisionedThroughput,
                   excessIops, excessThroughput, failureSeen>>

RetryValid ==
    /\ Scenario \in {"recovery", "region-recovery", "sku-recovery", "inclusions-recovery"}
    /\ phase = "failed"
    /\ lastFailure \in {"MissingCapacity", "MissingInclusions", "MissingRate", "RegionMismatch"}
    /\ status' = "unknown"
    /\ phase' = "resolved"
    /\ source' = "aws/us-east-1/source-v1"
    /\ selected' = "sku-gp3"
    /\ capacityPresent' = TRUE
    /\ inclusionPresent' = TRUE
    /\ UNCHANGED <<capacity, includedIops, includedThroughput,
                   provisionedIops, provisionedThroughput, excessIops, excessThroughput,
                   chargedCapacity, chargedIops, chargedThroughput, lastFailure, failureSeen>>

Terminal == phase \in {"complete", "failed", "recovered"} /\ UNCHANGED vars
Next == BeginRequest \/ ResolveLocal \/ RejectRegion \/ RejectMissingSku \/ RejectMissingCapacity \/
        RejectMissingInclusions \/ ComputeExcess \/ PublishComponents \/ RetryValid \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ source \in SourceIdentity
    /\ selected \in {NoSku, "sku-gp3"}
    /\ capacityPresent \in {TRUE, FALSE}
    /\ inclusionPresent \in {TRUE, FALSE}
    /\ capacity \in Quantities
    /\ includedIops \in Quantities
    /\ includedThroughput \in Quantities
    /\ provisionedIops \in Quantities
    /\ provisionedThroughput \in Quantities
    /\ excessIops \in Quantities
    /\ excessThroughput \in Quantities
    /\ chargedCapacity \in 0..12
    /\ chargedIops \in 0..12
    /\ chargedThroughput \in 0..12
    /\ status \in Statuses
    /\ lastFailure \in (FailureReasons \cup {"none"})
    /\ failureSeen \in BOOLEAN

SeparateComponents ==
    /\ Published => status = "priced"
    /\ Published => selected = "sku-gp3"
    /\ Published => excessIops = IF provisionedIops > includedIops
                                      THEN provisionedIops - includedIops ELSE 0
    /\ Published => excessThroughput = IF provisionedThroughput > includedThroughput
                                           THEN provisionedThroughput - includedThroughput ELSE 0
    /\ Published => chargedCapacity = capacity * CapacityRate
    /\ Published => chargedIops = excessIops * IopsRate
    /\ Published => chargedThroughput = excessThroughput * ThroughputRate

NoCrossRegionFallback == Published => MatchingRegion
MissingCapacityUnknown == phase = "failed" /\ lastFailure = "MissingCapacity" => status = "unknown"
NoFreeUnknown == status = "unknown" => chargedCapacity = 0 /\ chargedIops = 0 /\ chargedThroughput = 0
NoPartialPublication == phase \in {"previous", "complete", "recovered"} \/ status # "priced"
NoStaleQuoteAfterAdverse == phase = "failed" =>
    chargedCapacity = 0 /\ chargedIops = 0 /\ chargedThroughput = 0
FailureStopsAfterAdverseCase == Scenario = "failure" => phase # "recovered"
FailureHasNoPublishedQuote ==
    Scenario = "failure" /\ phase = "failed" => status = "unknown" /\ chargedCapacity = 0
RecoveryPreservesEvidence ==
    phase = "recovered" => failureSeen /\ selected = "sku-gp3" /\ MatchingRegion /\ inclusionPresent
Safety == TypeOK /\ SeparateComponents /\ NoCrossRegionFallback /\ MissingCapacityUnknown /\
          NoFreeUnknown /\ NoPartialPublication /\ RecoveryPreservesEvidence /\ NoStaleQuoteAfterAdverse /\
          FailureStopsAfterAdverseCase /\ FailureHasNoPublishedQuote

ReachedHappy == phase = "complete" /\ chargedCapacity > 0 /\ chargedIops > 0 /\ chargedThroughput > 0
ReachedFailure == phase = "failed" /\ status = "unknown" /\ lastFailure = "MissingCapacity"
ReachedRecovery == phase = "recovered" /\ failureSeen /\ chargedCapacity > 0
ReachedEdge == phase = "complete" /\ excessIops = 0 /\ excessThroughput > 0 /\ chargedCapacity > 0
ReachedRegionFailure == phase = "failed" /\ lastFailure = "RegionMismatch" /\ status = "unpriced"
ReachedSkuFailure == phase = "failed" /\ lastFailure = "MissingRate" /\ status = "unpriced"
ReachedInclusionsFailure == phase = "failed" /\ lastFailure = "MissingInclusions" /\ status = "unknown"
ReachedRegionRecovery == phase = "recovered" /\ lastFailure = "RegionMismatch" /\ failureSeen
ReachedSkuRecovery == phase = "recovered" /\ lastFailure = "MissingRate" /\ failureSeen
ReachedInclusionsRecovery == phase = "recovered" /\ lastFailure = "MissingInclusions" /\ failureSeen
NotReachedHappy == Scenario # "happy" \/ ~ReachedHappy
NotReachedFailure == Scenario # "failure" \/ ~ReachedFailure
NotReachedRecovery == Scenario # "recovery" \/ ~ReachedRecovery
NotReachedEdge == Scenario # "edge" \/ ~ReachedEdge
NotReachedRegionFailure == Scenario # "region-failure" \/ ~ReachedRegionFailure
NotReachedRegionRecovery == Scenario # "region-recovery" \/ ~ReachedRegionRecovery
NotReachedSkuFailure == Scenario # "sku-failure" \/ ~ReachedSkuFailure
NotReachedSkuRecovery == Scenario # "sku-recovery" \/ ~ReachedSkuRecovery
NotReachedInclusionsFailure == Scenario # "inclusions-failure" \/ ~ReachedInclusionsFailure
NotReachedInclusionsRecovery == Scenario # "inclusions-recovery" \/ ~ReachedInclusionsRecovery

THEOREM TypeOKIsSafety == Spec => []TypeOK
THEOREM StorageSafety == Spec => []Safety

====
