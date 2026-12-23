---- MODULE AssessmentWs307 ----
EXTENDS Integers, Sequences, FiniteSets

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

Inventory(complete, listing, objects, active, retention, lookback, subject) ==
    [check |-> EmptyInventory,
     complete |-> complete, listing |-> listing, objects |-> objects,
     active |-> active, retention |-> retention, lookback |-> lookback,
     subject |-> subject]
Exports(complete, logs, generated, reads, retention, lookback, subject) ==
    [check |-> UnconsumedExports,
     complete |-> complete, logs |-> logs, generated |-> generated,
     reads |-> reads, retention |-> retention, lookback |-> lookback,
     subject |-> subject]

InventoryPositive == Inventory(TRUE, TrueValue, 0, FalseValue, RetentionInactive, 90, "inventory-a")
InventoryActiveConfig == Inventory(TRUE, TrueValue, 0, TrueValue, RetentionInactive, 90, "inventory-b")
InventoryObjects == Inventory(TRUE, TrueValue, 1, FalseValue, RetentionInactive, 90, "inventory-c")
InventoryMissingListing == Inventory(TRUE, UnknownBool, 0, FalseValue, RetentionInactive, 90, "inventory-d")
InventoryMissingObjects == Inventory(TRUE, TrueValue, UnknownQuantity, FalseValue, RetentionInactive, 90, "inventory-e")
InventoryMissingConfig == Inventory(TRUE, TrueValue, 0, UnknownBool, RetentionInactive, 90, "inventory-f")
InventoryMissingRetention == Inventory(TRUE, TrueValue, 0, FalseValue, UnknownRetention, 90, "inventory-g")
InventoryWrongWindow == Inventory(TRUE, TrueValue, 0, FalseValue, RetentionInactive, 89, "inventory-h")
InventoryIncomplete == Inventory(FALSE, TrueValue, 0, FalseValue, RetentionInactive, 90, "inventory-i")
InventoryActiveRetention == Inventory(TRUE, TrueValue, 0, FalseValue, RetentionActive, 90, "inventory-j")
InventoryRecovery == Inventory(TRUE, TrueValue, 0, FalseValue, RetentionInactive, 90, "inventory-i")

ExportPositive == Exports(TRUE, TrueValue, 2, 0, RetentionInactive, 90, "export-a")
ExportConsumer == Exports(TRUE, TrueValue, 2, 1, RetentionInactive, 90, "export-b")
ExportNone == Exports(TRUE, TrueValue, 0, 0, RetentionInactive, 90, "export-c")
ExportMissingLogs == Exports(TRUE, UnknownBool, 2, 0, RetentionInactive, 90, "export-d")
ExportMissingGenerated == Exports(TRUE, TrueValue, UnknownQuantity, 0, RetentionInactive, 90, "export-e")
ExportMissingReads == Exports(TRUE, TrueValue, 2, UnknownQuantity, RetentionInactive, 90, "export-f")
ExportMissingRetention == Exports(TRUE, TrueValue, 2, 0, UnknownRetention, 90, "export-g")
ExportWrongWindow == Exports(TRUE, TrueValue, 2, 0, RetentionInactive, 89, "export-h")
ExportIncomplete == Exports(FALSE, TrueValue, 2, 0, RetentionInactive, 90, "export-i")
ExportActiveRetention == Exports(TRUE, TrueValue, 2, 0, RetentionActive, 90, "export-j")
ExportRecovery == Exports(TRUE, TrueValue, 2, 0, RetentionInactive, 90, "export-i")

Inputs == {InventoryPositive, InventoryActiveConfig, InventoryObjects,
           InventoryMissingListing, InventoryMissingObjects, InventoryMissingConfig,
           InventoryMissingRetention, InventoryWrongWindow, InventoryIncomplete,
           InventoryActiveRetention, InventoryRecovery, ExportPositive, ExportConsumer,
           ExportNone, ExportMissingLogs, ExportMissingGenerated, ExportMissingReads,
           ExportMissingRetention, ExportWrongWindow, ExportIncomplete,
           ExportActiveRetention, ExportRecovery}

Classify(input) ==
    IF input.check = EmptyInventory
        THEN IF ~input.complete \/ ~input.listing.present \/ input.lookback # 90 \/
                 input.objects = UnknownQuantity \/ ~input.active.present \/
                 ~input.retention.present
             THEN "not-assessed"
             ELSE IF input.active.value \/ input.objects # 0 \/
                      input.retention.value = "active"
                  THEN "no-finding"
                  ELSE "finding"
        ELSE IF ~input.complete \/ ~input.logs.present \/ input.lookback # 90 \/
                 input.generated = UnknownQuantity \/ input.reads = UnknownQuantity \/
                 ~input.retention.present
             THEN "not-assessed"
             ELSE IF input.reads # 0 \/ input.generated = 0 \/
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
    Cardinality({sequence[i] : i \in 1..Len(sequence)}) = Len(sequence)

Calls ==
    CASE Scenario = "happy" -> <<InventoryPositive, ExportPositive>>
      [] Scenario = "failure" -> <<InventoryMissingObjects, InventoryIncomplete, InventoryRecovery>>
      [] Scenario = "edge" -> <<ExportPositive, ExportConsumer, ExportMissingLogs>>
CallLimit == Len(Calls)

VARIABLES phase, call, public_result, consumer_result, history, findings
vars == <<phase, call, public_result, consumer_result, history, findings>>
NoResult == [check |-> "", subject |-> "", classification |-> "not-eligible",
             economic_effect |-> "no-verified-opportunity", amount |-> 0]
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
    /\ public_result \in ({NoResult} \cup {Result(i) : i \in Inputs})
    /\ consumer_result \in ({NoResult} \cup {Result(i) : i \in Inputs})
    /\ history \in Seq({Result(i) : i \in Inputs})
    /\ Len(history) <= CallLimit
    /\ findings \in Seq({[check |-> check, subject |-> subject] :
        check \in Checks, subject \in {"inventory-a", "inventory-b", "inventory-c",
        "inventory-d", "inventory-e", "inventory-f", "inventory-g", "inventory-h",
        "inventory-i", "inventory-j", "export-a", "export-b", "export-c",
        "export-d", "export-e", "export-f", "export-g", "export-h", "export-i",
        "export-j"}})
    /\ Len(findings) <= CallLimit
    /\ UniqueFindings(findings)

ContractPredicates ==
    /\ \A input \in Inputs : Classify(input) \in Classifications
    /\ Classify(InventoryPositive) = "finding"
    /\ Classify(InventoryActiveConfig) = "no-finding"
    /\ Classify(InventoryObjects) = "no-finding"
    /\ Classify(InventoryMissingListing) = "not-assessed"
    /\ Classify(InventoryMissingObjects) = "not-assessed"
    /\ Classify(InventoryMissingConfig) = "not-assessed"
    /\ Classify(InventoryMissingRetention) = "not-assessed"
    /\ Classify(InventoryWrongWindow) = "not-assessed"
    /\ Classify(InventoryIncomplete) = "not-assessed"
    /\ Classify(InventoryActiveRetention) = "no-finding"
    /\ Classify(ExportPositive) = "finding"
    /\ Classify(ExportConsumer) = "no-finding"
    /\ Classify(ExportNone) = "no-finding"
    /\ Classify(ExportMissingLogs) = "not-assessed"
    /\ Classify(ExportMissingGenerated) = "not-assessed"
    /\ Classify(ExportMissingReads) = "not-assessed"
    /\ Classify(ExportMissingRetention) = "not-assessed"
    /\ Classify(ExportWrongWindow) = "not-assessed"
    /\ Classify(ExportIncomplete) = "not-assessed"
    /\ Classify(ExportActiveRetention) = "no-finding"
    /\ \A input \in Inputs : Result(input).economic_effect # "priced"
    /\ \A input \in Inputs : Result(input).amount = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])
NoUnverifiedPublication ==
    /\ UniqueFindings(findings)
    /\ \A i \in 1..Len(findings) :
         \E j \in 1..Len(history) :
             findings[i] = FindingKey(history[j]) /\ history[j].classification = "finding"
    /\ Len(findings) <= Len(history)
    /\ \A i \in 1..Len(history) : history[i].economic_effect # "priced"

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
