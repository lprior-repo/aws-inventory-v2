---- MODULE AssessmentWs307 ----
EXTENDS Integers, Sequences, FiniteSets
\* This bounded model checks policy outcomes for explicitly supplied evidence values only.
\* It does not model AWS evidence collection, Rust consumer execution, FindingLog recording,
\* or production reachability; production behavior is covered separately by consumer tests.

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
\* Scenario is selected by TLC through the cfg files; no unconstrained assumption is needed.

AssessmentID == "aws-inventory-v2-aiws307"
EmptyInventory == "s3.empty_inventory_destination"
UnconsumedExports == "s3.unconsumed_analytics_exports"
Checks == {EmptyInventory, UnconsumedExports}
Classifications == {"finding", "no-finding", "not-assessed", "not-eligible"}
UnknownBool == [present |-> FALSE, value |-> FALSE]
TrueValue == [present |-> TRUE, value |-> TRUE]
FalseValue == [present |-> TRUE, value |-> FALSE]
RetentionInactive == [present |-> TRUE, value |-> "inactive"]
RetentionActive == [present |-> TRUE, value |-> "active"]
UnknownRetention == [present |-> FALSE, value |-> "unknown"]
UnknownQuantity == -1

Inventory(complete, listing, objects, historyCoverageDays, history, active, reportDestination, retention, lookback, subject) ==
    [check |-> EmptyInventory,
     complete |-> complete, listing |-> listing, objects |-> objects,
     historyCoverageDays |-> historyCoverageDays, history |-> history,
     active |-> active, reportDestination |-> reportDestination,
     retention |-> retention, lookback |-> lookback, subject |-> subject]
Exports(complete, logs, consumerScopeDays, consumersComplete, consumers, generated, reads, retention, lookback, subject) ==
    [check |-> UnconsumedExports,
     complete |-> complete, logs |-> logs, consumerScopeDays |-> consumerScopeDays,
     consumersComplete |-> consumersComplete, consumers |-> consumers,
     generated |-> generated, reads |-> reads,
     retention |-> retention, lookback |-> lookback, subject |-> subject]

InventoryPositive == Inventory(TRUE, TrueValue, 0, 90, TRUE, FalseValue, FalseValue, RetentionInactive, 90, "inventory-a")
InventoryActiveConfig == Inventory(TRUE, TrueValue, 0, 90, TRUE, TrueValue, FalseValue, RetentionInactive, 90, "inventory-b")
InventoryActiveReport == Inventory(TRUE, TrueValue, 0, 90, TRUE, FalseValue, TrueValue, RetentionInactive, 90, "inventory-c")
InventoryObjects == Inventory(TRUE, TrueValue, 1, 90, TRUE, FalseValue, FalseValue, RetentionInactive, 90, "inventory-d")
InventoryMissingListing == Inventory(TRUE, UnknownBool, 0, 90, TRUE, FalseValue, FalseValue, RetentionInactive, 90, "inventory-e")
InventoryMissingObjects == Inventory(TRUE, TrueValue, UnknownQuantity, 90, TRUE, FalseValue, FalseValue, RetentionInactive, 90, "inventory-f")
InventoryMissingHistory == Inventory(TRUE, TrueValue, 0, 90, FALSE, FalseValue, FalseValue, RetentionInactive, 90, "inventory-g")
InventoryMissingConfig == Inventory(TRUE, TrueValue, 0, 90, TRUE, UnknownBool, FalseValue, RetentionInactive, 90, "inventory-h")
InventoryMissingReportStatus == Inventory(TRUE, TrueValue, 0, 90, TRUE, FalseValue, UnknownBool, RetentionInactive, 90, "inventory-i")
InventoryMissingRetention == Inventory(TRUE, TrueValue, 0, 90, TRUE, FalseValue, FalseValue, UnknownRetention, 90, "inventory-j")
InventoryHistoryBeforeBoundary == Inventory(TRUE, TrueValue, 0, 89, TRUE, FalseValue, FalseValue, RetentionInactive, 90, "inventory-k")
InventoryIncomplete == Inventory(FALSE, TrueValue, 0, 90, TRUE, FalseValue, FalseValue, RetentionInactive, 90, "inventory-l")
InventoryHistoryAtBoundary == Inventory(TRUE, TrueValue, 0, 90, TRUE, FalseValue, FalseValue, RetentionInactive, 90, "inventory-n")
InventoryHistoryAfterBoundary == Inventory(TRUE, TrueValue, 0, 91, TRUE, FalseValue, FalseValue, RetentionInactive, 90, "inventory-o")
InventoryActiveRetention == Inventory(TRUE, TrueValue, 0, 90, TRUE, FalseValue, FalseValue, RetentionActive, 90, "inventory-m")
InventoryRecovery == Inventory(TRUE, TrueValue, 0, 90, TRUE, FalseValue, FalseValue, RetentionInactive, 90, "inventory-l")

ExportPositive == Exports(TRUE, TrueValue, 90, TRUE, 0, 2, 0, RetentionInactive, 90, "export-a")
ExportConsumerRead == Exports(TRUE, TrueValue, 90, TRUE, 0, 2, 1, RetentionInactive, 90, "export-b")
ExportRegisteredConsumer == Exports(TRUE, TrueValue, 90, TRUE, 1, 2, 0, RetentionInactive, 90, "export-c")
ExportNoConsumers == Exports(TRUE, TrueValue, 90, TRUE, 0, 0, 0, RetentionInactive, 90, "export-d")
ExportMissingConsumerScope == Exports(TRUE, TrueValue, 90, FALSE, 0, 2, 0, RetentionInactive, 90, "export-e")
ExportMissingConsumerCount == Exports(TRUE, TrueValue, 90, TRUE, UnknownQuantity, 2, 0, RetentionInactive, 90, "export-f")
ExportMissingLogs == Exports(TRUE, UnknownBool, 90, TRUE, 0, 2, 0, RetentionInactive, 90, "export-g")
ExportMissingGenerated == Exports(TRUE, TrueValue, 90, TRUE, 0, UnknownQuantity, 0, RetentionInactive, 90, "export-h")
ExportMissingReads == Exports(TRUE, TrueValue, 90, TRUE, 0, 2, UnknownQuantity, RetentionInactive, 90, "export-i")
ExportMissingRetention == Exports(TRUE, TrueValue, 90, TRUE, 0, 2, 0, UnknownRetention, 90, "export-j")
ExportHistoryBeforeBoundary == Exports(TRUE, TrueValue, 89, TRUE, 0, 2, 0, RetentionInactive, 90, "export-k")
ExportIncomplete == Exports(FALSE, TrueValue, 90, TRUE, 0, 2, 0, RetentionInactive, 90, "export-l")
ExportHistoryAtBoundary == Exports(TRUE, TrueValue, 90, TRUE, 0, 2, 0, RetentionInactive, 90, "export-n")
ExportHistoryAfterBoundary == Exports(TRUE, TrueValue, 91, TRUE, 0, 2, 0, RetentionInactive, 90, "export-o")
ExportActiveRetention == Exports(TRUE, TrueValue, 90, TRUE, 0, 2, 0, RetentionActive, 90, "export-m")
ExportRecovery == Exports(TRUE, TrueValue, 90, TRUE, 0, 2, 0, RetentionInactive, 90, "export-l")

InputSeq == <<InventoryPositive, InventoryActiveConfig, InventoryActiveReport, InventoryObjects,
              InventoryMissingListing, InventoryMissingObjects, InventoryMissingHistory,
              InventoryMissingConfig, InventoryMissingReportStatus, InventoryMissingRetention,
              InventoryHistoryBeforeBoundary, InventoryHistoryAtBoundary, InventoryHistoryAfterBoundary,
              InventoryIncomplete, InventoryActiveRetention,
              InventoryRecovery, ExportPositive, ExportConsumerRead, ExportRegisteredConsumer,
              ExportNoConsumers, ExportMissingConsumerScope, ExportMissingConsumerCount,
              ExportMissingLogs, ExportMissingGenerated, ExportMissingReads,
              ExportMissingRetention, ExportHistoryBeforeBoundary, ExportHistoryAtBoundary,
              ExportHistoryAfterBoundary, ExportIncomplete, ExportActiveRetention, ExportRecovery>>
InputCount == Len(InputSeq)

Classify(input) ==
    IF input.check = EmptyInventory
        THEN IF ~input.complete \/ ~input.listing.present \/ input.lookback # 90 \/
                 input.objects = UnknownQuantity \/ ~input.retention.present
             THEN "not-assessed"
             ELSE IF input.history = FALSE \/ input.historyCoverageDays # 90 \/
                       ~input.active.present \/ ~input.reportDestination.present \/ ~input.retention.present
                   THEN "not-assessed"
                  ELSE IF input.active.value \/ input.reportDestination.value \/
                           input.objects # 0 \/ input.retention.value = "active"
                       THEN "no-finding"
                       ELSE "finding"
        ELSE IF ~input.complete \/ ~input.logs.present \/ ~input.consumersComplete \/
                 input.consumerScopeDays # 90 \/ input.lookback # 90 \/ input.generated = UnknownQuantity \/
                 input.reads = UnknownQuantity \/ input.consumers = UnknownQuantity \/
                 ~input.retention.present
             THEN "not-assessed"
             ELSE IF input.reads # 0 \/ input.generated = 0 \/ input.consumers # 0 \/
                      input.retention.value = "active"
                  THEN "no-finding"
                  ELSE "finding"

Result(input) ==
    [check |-> input.check, subject |-> input.subject,
     classification |-> Classify(input),
     economic_effect |-> IF Classify(input) = "finding" THEN "hygiene-only"
                         ELSE "no-verified-opportunity",
     amount |-> 0]
FindingKey(result) == [check |-> result.check, subject |-> result.subject]
UniqueFindings(sequence) ==
    \A i, j \in 1..Len(sequence) : i # j => sequence[i] # sequence[j]

Calls ==
    CASE Scenario = "happy" -> <<InventoryPositive, ExportPositive>>
      [] Scenario = "failure" -> <<InventoryMissingObjects, InventoryIncomplete, InventoryRecovery>>
       [] Scenario = "edge" -> <<ExportPositive, ExportConsumerRead, ExportMissingLogs>>
CallLimit == Len(Calls)

VARIABLES phase, call, public_result, consumer_result, history, findings
vars == <<phase, call, public_result, consumer_result, history, findings>>
NoResult == [check |-> "", subject |-> "", classification |-> "not-eligible",
             economic_effect |-> "no-verified-opportunity", amount |-> 0]
FindingRecords == {[check |-> EmptyInventory, subject |-> InventoryPositive.subject], [check |-> EmptyInventory, subject |-> InventoryRecovery.subject], [check |-> UnconsumedExports, subject |-> ExportPositive.subject], [check |-> UnconsumedExports, subject |-> ExportRecovery.subject]}
RECURSIVE BoundedSeq(_, _)
BoundedSeq(S, n) == IF n = 0 THEN {<<>>}
    ELSE BoundedSeq(S, n - 1) \cup {Append(s, x) : s \in BoundedSeq(S, n - 1), x \in S}
Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ findings = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ findings' = IF result.classification = "finding"
                            /\ FindingKey(result) \notin {findings[i] : i \in 1..Len(findings)}
                         THEN Append(findings, FindingKey(result))
                         ELSE findings
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ public_result \in {NoResult, Result(InventoryPositive), Result(InventoryRecovery), Result(InventoryMissingObjects), Result(InventoryIncomplete), Result(InventoryActiveConfig), Result(InventoryActiveReport), Result(InventoryObjects), Result(InventoryMissingListing), Result(InventoryMissingHistory), Result(InventoryMissingConfig), Result(InventoryMissingReportStatus), Result(InventoryMissingRetention), Result(InventoryHistoryBeforeBoundary), Result(InventoryHistoryAtBoundary), Result(InventoryHistoryAfterBoundary), Result(InventoryActiveRetention), Result(ExportPositive), Result(ExportRecovery), Result(ExportConsumerRead), Result(ExportRegisteredConsumer), Result(ExportNoConsumers), Result(ExportMissingConsumerScope), Result(ExportMissingConsumerCount), Result(ExportMissingLogs), Result(ExportMissingGenerated), Result(ExportMissingReads), Result(ExportMissingRetention), Result(ExportHistoryBeforeBoundary), Result(ExportHistoryAtBoundary), Result(ExportHistoryAfterBoundary), Result(ExportIncomplete), Result(ExportActiveRetention)}
    /\ consumer_result \in {NoResult, Result(InventoryPositive), Result(InventoryRecovery), Result(InventoryMissingObjects), Result(InventoryIncomplete), Result(InventoryActiveConfig), Result(InventoryActiveReport), Result(InventoryObjects), Result(InventoryMissingListing), Result(InventoryMissingHistory), Result(InventoryMissingConfig), Result(InventoryMissingReportStatus), Result(InventoryMissingRetention), Result(InventoryHistoryBeforeBoundary), Result(InventoryHistoryAtBoundary), Result(InventoryHistoryAfterBoundary), Result(InventoryActiveRetention), Result(ExportPositive), Result(ExportRecovery), Result(ExportConsumerRead), Result(ExportRegisteredConsumer), Result(ExportNoConsumers), Result(ExportMissingConsumerScope), Result(ExportMissingConsumerCount), Result(ExportMissingLogs), Result(ExportMissingGenerated), Result(ExportMissingReads), Result(ExportMissingRetention), Result(ExportHistoryBeforeBoundary), Result(ExportHistoryAtBoundary), Result(ExportHistoryAfterBoundary), Result(ExportIncomplete), Result(ExportActiveRetention)}
    /\ history \in BoundedSeq({Result(InventoryPositive), Result(InventoryRecovery), Result(InventoryActiveConfig), Result(InventoryActiveReport), Result(InventoryObjects), Result(InventoryMissingListing), Result(InventoryMissingObjects), Result(InventoryMissingHistory), Result(InventoryMissingConfig), Result(InventoryMissingReportStatus), Result(InventoryMissingRetention), Result(InventoryHistoryBeforeBoundary), Result(InventoryHistoryAtBoundary), Result(InventoryHistoryAfterBoundary), Result(InventoryIncomplete), Result(InventoryActiveRetention), Result(ExportPositive), Result(ExportConsumerRead), Result(ExportRegisteredConsumer), Result(ExportNoConsumers), Result(ExportMissingConsumerScope), Result(ExportMissingConsumerCount), Result(ExportMissingLogs), Result(ExportMissingGenerated), Result(ExportMissingReads), Result(ExportMissingRetention), Result(ExportHistoryBeforeBoundary), Result(ExportHistoryAtBoundary), Result(ExportHistoryAfterBoundary), Result(ExportIncomplete), Result(ExportActiveRetention), Result(ExportRecovery)}, CallLimit)
    /\ findings \in BoundedSeq(FindingRecords, CallLimit)
    /\ UniqueFindings(findings)

ContractPredicates ==
    /\ Classify(InventoryPositive) \in Classifications
    /\ Classify(InventoryRecovery) \in Classifications
    /\ Classify(InventoryActiveConfig) \in Classifications
    /\ Classify(InventoryActiveReport) \in Classifications
    /\ Classify(InventoryObjects) \in Classifications
    /\ Classify(InventoryMissingListing) \in Classifications
    /\ Classify(InventoryMissingObjects) \in Classifications
    /\ Classify(InventoryMissingHistory) \in Classifications
    /\ Classify(InventoryMissingConfig) \in Classifications
    /\ Classify(InventoryMissingReportStatus) \in Classifications
    /\ Classify(InventoryMissingRetention) \in Classifications
    /\ Classify(InventoryHistoryBeforeBoundary) \in Classifications
    /\ Classify(InventoryHistoryAtBoundary) \in Classifications
    /\ Classify(InventoryHistoryAfterBoundary) \in Classifications
    /\ Classify(InventoryIncomplete) \in Classifications
    /\ Classify(InventoryActiveRetention) \in Classifications
    /\ Classify(ExportPositive) \in Classifications
    /\ Classify(ExportConsumerRead) \in Classifications
    /\ Classify(ExportRegisteredConsumer) \in Classifications
    /\ Classify(ExportNoConsumers) \in Classifications
    /\ Classify(ExportMissingConsumerScope) \in Classifications
    /\ Classify(ExportMissingConsumerCount) \in Classifications
    /\ Classify(ExportMissingLogs) \in Classifications
    /\ Classify(ExportMissingGenerated) \in Classifications
    /\ Classify(ExportMissingReads) \in Classifications
    /\ Classify(ExportMissingRetention) \in Classifications
    /\ Classify(ExportHistoryBeforeBoundary) \in Classifications
    /\ Classify(ExportHistoryAtBoundary) \in Classifications
    /\ Classify(ExportHistoryAfterBoundary) \in Classifications
    /\ Classify(ExportIncomplete) \in Classifications
    /\ Classify(ExportActiveRetention) \in Classifications
    /\ Classify(InventoryPositive) = "finding"
    /\ Classify(InventoryActiveConfig) = "no-finding"
    /\ Classify(InventoryActiveReport) = "no-finding"
    /\ Classify(InventoryObjects) = "no-finding"
    /\ Classify(InventoryMissingListing) = "not-assessed"
    /\ Classify(InventoryMissingObjects) = "not-assessed"
    /\ Classify(InventoryMissingHistory) = "not-assessed"
    /\ Classify(InventoryMissingConfig) = "not-assessed"
    /\ Classify(InventoryMissingReportStatus) = "not-assessed"
    /\ Classify(InventoryMissingRetention) = "not-assessed"
    /\ Classify(InventoryHistoryBeforeBoundary) = "not-assessed"
    /\ Classify(InventoryHistoryAtBoundary) = "finding"
    /\ Classify(InventoryHistoryAfterBoundary) = "not-assessed"
    /\ Classify(InventoryIncomplete) = "not-assessed"
    /\ Classify(InventoryActiveRetention) = "no-finding"
    /\ Classify(ExportPositive) = "finding"
    /\ Classify(ExportConsumerRead) = "no-finding"
    /\ Classify(ExportRegisteredConsumer) = "no-finding"
    /\ Classify(ExportNoConsumers) = "no-finding"
    /\ Classify(ExportMissingConsumerScope) = "not-assessed"
    /\ Classify(ExportMissingConsumerCount) = "not-assessed"
    /\ Classify(ExportHistoryBeforeBoundary) = "not-assessed"
    /\ Classify(ExportHistoryAtBoundary) = "finding"
    /\ Classify(ExportHistoryAfterBoundary) = "not-assessed"
    /\ Classify(ExportMissingLogs) = "not-assessed"
    /\ Classify(ExportMissingGenerated) = "not-assessed"
    /\ Classify(ExportMissingReads) = "not-assessed"
    /\ Classify(ExportMissingRetention) = "not-assessed"
    /\ Classify(ExportIncomplete) = "not-assessed"
    /\ Classify(ExportActiveRetention) = "no-finding"
    /\ Result(InventoryRecovery).economic_effect # "priced"
    /\ Result(ExportRecovery).economic_effect # "priced"
    /\ Result(InventoryPositive).economic_effect # "priced"
    /\ Result(InventoryActiveConfig).economic_effect # "priced"
    /\ Result(InventoryActiveReport).economic_effect # "priced"
    /\ Result(InventoryObjects).economic_effect # "priced"
    /\ Result(InventoryMissingListing).economic_effect # "priced"
    /\ Result(InventoryMissingObjects).economic_effect # "priced"
    /\ Result(InventoryMissingHistory).economic_effect # "priced"
    /\ Result(InventoryMissingConfig).economic_effect # "priced"
    /\ Result(InventoryMissingReportStatus).economic_effect # "priced"
    /\ Result(InventoryMissingRetention).economic_effect # "priced"
    /\ Result(InventoryHistoryBeforeBoundary).economic_effect # "priced"
    /\ Result(InventoryHistoryAtBoundary).economic_effect # "priced"
    /\ Result(InventoryHistoryAfterBoundary).economic_effect # "priced"
    /\ Result(InventoryIncomplete).economic_effect # "priced"
    /\ Result(InventoryActiveRetention).economic_effect # "priced"
    /\ Result(ExportPositive).economic_effect # "priced"
    /\ Result(ExportConsumerRead).economic_effect # "priced"
    /\ Result(ExportRegisteredConsumer).economic_effect # "priced"
    /\ Result(ExportNoConsumers).economic_effect # "priced"
    /\ Result(ExportMissingConsumerScope).economic_effect # "priced"
    /\ Result(ExportMissingConsumerCount).economic_effect # "priced"
    /\ Result(ExportMissingLogs).economic_effect # "priced"
    /\ Result(ExportMissingGenerated).economic_effect # "priced"
    /\ Result(ExportMissingReads).economic_effect # "priced"
    /\ Result(ExportMissingRetention).economic_effect # "priced"
    /\ Result(ExportHistoryBeforeBoundary).economic_effect # "priced"
    /\ Result(ExportHistoryAtBoundary).economic_effect # "priced"
    /\ Result(ExportHistoryAfterBoundary).economic_effect # "priced"
    /\ Result(ExportIncomplete).economic_effect # "priced"
    /\ Result(ExportActiveRetention).economic_effect # "priced"
    /\ Result(InventoryRecovery).amount = 0
    /\ Result(ExportRecovery).amount = 0
    /\ Result(InventoryPositive).amount = 0
    /\ Result(InventoryActiveConfig).amount = 0
    /\ Result(InventoryActiveReport).amount = 0
    /\ Result(InventoryObjects).amount = 0
    /\ Result(InventoryMissingListing).amount = 0
    /\ Result(InventoryMissingObjects).amount = 0
    /\ Result(InventoryMissingHistory).amount = 0
    /\ Result(InventoryMissingConfig).amount = 0
    /\ Result(InventoryMissingReportStatus).amount = 0
    /\ Result(InventoryMissingRetention).amount = 0
    /\ Result(InventoryHistoryBeforeBoundary).amount = 0
    /\ Result(InventoryHistoryAtBoundary).amount = 0
    /\ Result(InventoryHistoryAfterBoundary).amount = 0
    /\ Result(InventoryIncomplete).amount = 0
    /\ Result(InventoryActiveRetention).amount = 0
    /\ Result(ExportPositive).amount = 0
    /\ Result(ExportConsumerRead).amount = 0
    /\ Result(ExportRegisteredConsumer).amount = 0
    /\ Result(ExportNoConsumers).amount = 0
    /\ Result(ExportMissingConsumerScope).amount = 0
    /\ Result(ExportMissingConsumerCount).amount = 0
    /\ Result(ExportMissingLogs).amount = 0
    /\ Result(ExportMissingGenerated).amount = 0
    /\ Result(ExportMissingReads).amount = 0
    /\ Result(ExportMissingRetention).amount = 0
    /\ Result(ExportHistoryBeforeBoundary).amount = 0
    /\ Result(ExportHistoryAtBoundary).amount = 0
    /\ Result(ExportHistoryAfterBoundary).amount = 0
    /\ Result(ExportIncomplete).amount = 0
    /\ Result(ExportActiveRetention).amount = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
TraceResultIdentity ==
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 =>
         consumer_result.check = history[Len(history)].check /\
         consumer_result.subject = history[Len(history)].subject /\
         consumer_result.classification = history[Len(history)].classification)
NoUnverifiedPublication ==
    /\ UniqueFindings(findings)
    /\ \A i \in 1..Len(findings) :
         \E j \in 1..Len(history) :
             findings[i] = FindingKey(history[j]) /\ history[j].classification = "finding"
    /\ Len(findings) <= Len(history)
    /\ \A i \in 1..Len(history) : history[i].economic_effect # "priced"
    /\ (Len(history) > 0 =>
         (consumer_result.classification = "finding" =>
             history[Len(history)].classification = "finding"))

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2 /\ history[1] = Result(InventoryPositive)
    /\ history[2] = Result(ExportPositive)
    /\ history[1].classification = "finding"
    /\ history[2].classification = "finding"
    /\ history[1].economic_effect = "hygiene-only"
    /\ history[2].economic_effect = "hygiene-only"
    /\ history[1].check # history[2].check
    /\ Len(findings) = 2 /\ public_result = history[2]
    /\ findings[1] = FindingKey(history[1])
    /\ findings[2] = FindingKey(history[2])
    /\ consumer_result = public_result
FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 3 /\ history[1].classification = "not-assessed"
    /\ history[2].classification = "not-assessed"
    /\ history[3] = Result(InventoryRecovery)
    /\ history[3].classification = "finding"
    /\ history[3].economic_effect = "hygiene-only"
    /\ Len(findings) = 1 /\ public_result = history[3]
    /\ consumer_result = public_result
EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 3 /\ history[1].classification = "finding"
    /\ history[1].check = UnconsumedExports
    /\ history[2].classification = "no-finding"
    /\ history[3].classification = "not-assessed"
    /\ Len(findings) = 1 /\ public_result = history[3]
    /\ consumer_result = public_result

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
