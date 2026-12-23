---- MODULE AssessmentWs306 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiws306"
Checks == {"s3.duplicate_replica_tier_premium", "s3.temporary_export_expiry"}
Classifications == {"finding", "no-finding", "not-assessed", "not-eligible"}
UnknownBool == [present |-> FALSE, value |-> FALSE]
TrueValue == [present |-> TRUE, value |-> TRUE]
FalseValue == [present |-> TRUE, value |-> FALSE]
UnknownText == [present |-> FALSE, value |-> ""]
NoConsumers == [present |-> TRUE, value |-> "none"]
ConsumersPresent == [present |-> TRUE, value |-> "present"]
RetentionInactive == [present |-> TRUE, value |-> "inactive"]
RetentionActive == [present |-> TRUE, value |-> "active"]
UnknownQuantity == -1
UnknownAge == -1

Replica(complete, identity, domain, owner, requiredDR, quantity, subject) ==
    [check |-> "s3.duplicate_replica_tier_premium",
     complete |-> complete, identity |-> identity, domain |-> domain,
     owner |-> owner, requiredDR |-> requiredDR, quantity |-> quantity,
     subject |-> subject]
Export(complete, prefix, owner, age, consumers, retention, subject) ==
    [check |-> "s3.temporary_export_expiry",
     complete |-> complete, prefix |-> prefix, owner |-> owner, age |-> age,
     consumers |-> consumers, retention |-> retention, subject |-> subject]

ReplicaPositive == Replica(TRUE, TrueValue, TrueValue, TrueValue, FalseValue, 1, "replica-a")
ReplicaNearMiss == Replica(TRUE, TrueValue, FalseValue, TrueValue, FalseValue, 1, "replica-b")
ReplicaRequiredDR == Replica(TRUE, TrueValue, TrueValue, TrueValue, TrueValue, 1, "replica-c")
ReplicaZeroQuantity == Replica(TRUE, TrueValue, TrueValue, TrueValue, FalseValue, 0, "replica-d")
ReplicaMissingIdentity == Replica(TRUE, UnknownBool, TrueValue, TrueValue, FalseValue, 1, "replica-e")
ReplicaMissingOwner == Replica(TRUE, TrueValue, TrueValue, UnknownBool, FalseValue, 1, "replica-f")
ReplicaOwnerRejected == Replica(TRUE, TrueValue, TrueValue, FalseValue, FalseValue, 1, "replica-h")
ReplicaMissingDomain == Replica(TRUE, TrueValue, UnknownBool, TrueValue, FalseValue, 1, "replica-i")
ReplicaMissingQuantity == Replica(TRUE, TrueValue, TrueValue, TrueValue, FalseValue, UnknownQuantity, "replica-j")
ReplicaIncomplete == Replica(FALSE, TrueValue, TrueValue, TrueValue, FalseValue, 1, "replica-g")
ReplicaRecovery == Replica(TRUE, TrueValue, TrueValue, TrueValue, FalseValue, 1, "replica-g")
ExportExpired == Export(TRUE, TrueValue, TrueValue, 31, NoConsumers, RetentionInactive, "export-a")
ExportFuture == Export(TRUE, TrueValue, TrueValue, 0, NoConsumers, RetentionInactive, "export-b")
ExportOwnerRejected == Export(TRUE, TrueValue, FalseValue, 31, NoConsumers, RetentionInactive, "export-i")
ExportMissingExpiry == Export(TRUE, TrueValue, TrueValue, UnknownAge, NoConsumers, RetentionInactive, "export-j")
ExportConsumer == Export(TRUE, TrueValue, TrueValue, 31, ConsumersPresent, RetentionInactive, "export-c")
ExportIncompleteClosure == Export(TRUE, TrueValue, TrueValue, 31, UnknownText, RetentionInactive, "export-d")
ExportActiveRetention == Export(TRUE, TrueValue, TrueValue, 31, NoConsumers, RetentionActive, "export-e")
ExportMissingOwner == Export(TRUE, TrueValue, UnknownBool, 31, NoConsumers, RetentionInactive, "export-f")
ExportIncomplete == Export(FALSE, TrueValue, TrueValue, 31, NoConsumers, RetentionInactive, "export-g")
ExportMissingPrefix == Export(TRUE, UnknownBool, TrueValue, 31, NoConsumers, RetentionInactive, "export-h")

Inputs == {ReplicaPositive, ReplicaNearMiss, ReplicaRequiredDR, ReplicaZeroQuantity,
           ReplicaMissingIdentity, ReplicaMissingOwner, ReplicaOwnerRejected, ReplicaMissingDomain,
           ReplicaMissingQuantity, ReplicaIncomplete, ReplicaRecovery, ExportExpired, ExportFuture,
           ExportOwnerRejected, ExportMissingExpiry, ExportConsumer, ExportIncompleteClosure,
           ExportActiveRetention, ExportMissingOwner, ExportIncomplete, ExportMissingPrefix}

Classify(input) ==
    IF input.check = "s3.duplicate_replica_tier_premium"
        THEN IF ~input.complete \/ ~input.identity.present \/ ~input.domain.present \/
            ~input.owner.present \/ ~input.requiredDR.present \/ input.quantity = UnknownQuantity
         THEN "not-assessed"
         ELSE IF ~input.owner.value \/ ~input.identity.value \/ ~input.domain.value \/
                 input.requiredDR.value \/ input.quantity = 0
              THEN "no-finding"
              ELSE "finding"
    ELSE IF ~input.complete \/ ~input.prefix.present \/ ~input.owner.present \/
            input.age = UnknownAge \/ ~input.consumers.present \/ ~input.retention.present
         THEN "not-assessed"
         ELSE IF ~input.owner.value \/ ~input.prefix.value \/ input.consumers.value = "present" \/
                 input.retention.value = "active" \/ input.age < 31
              THEN "no-finding"
              ELSE "finding"

Rule(input) == input.check
Amount(input) == 0

Calls ==
    CASE Scenario = "happy" -> <<ReplicaPositive, ExportExpired>>
      [] Scenario = "failure" -> <<ReplicaMissingIdentity, ReplicaIncomplete, ReplicaRecovery>>
      [] Scenario = "edge" -> <<ExportExpired, ExportFuture, ExportIncompleteClosure>>
CallLimit == Len(Calls)
Result(input) == [check |-> Rule(input), subject |-> input.subject,
                  classification |-> Classify(input), amount |-> Amount(input)]
FindingKey(result) == [check |-> result.check, subject |-> result.subject]
UniqueFindings(sequence) ==
    Cardinality({sequence[i] : i \in 1..Len(sequence)}) = Len(sequence)

VARIABLES phase, call, public_result, consumer_result, history, findings
vars == <<phase, call, public_result, consumer_result, history, findings>>
NoResult == [check |-> "", classification |-> "not-eligible", amount |-> 0]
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
        check \in Checks, subject \in {"replica-a", "replica-b", "replica-c", "replica-d",
        "replica-e", "replica-f", "replica-g", "replica-h", "replica-i", "replica-j",
        "export-a", "export-b", "export-c", "export-d", "export-e", "export-f",
        "export-g", "export-h", "export-i", "export-j"}})
    /\ Len(findings) <= CallLimit
    /\ UniqueFindings(findings)

ContractPredicates ==
    /\ \A input \in Inputs : Classify(input) \in Classifications
    /\ Classify(ReplicaPositive) = "finding"
    /\ Classify(ReplicaNearMiss) = "no-finding"
    /\ Classify(ReplicaRequiredDR) = "no-finding"
    /\ Classify(ReplicaZeroQuantity) = "no-finding"
    /\ Classify(ReplicaMissingIdentity) = "not-assessed"
    /\ Classify(ReplicaMissingOwner) = "not-assessed"
    /\ Classify(ReplicaOwnerRejected) = "no-finding"
    /\ Classify(ReplicaMissingDomain) = "not-assessed"
    /\ Classify(ReplicaMissingQuantity) = "not-assessed"
    /\ Classify(ReplicaIncomplete) = "not-assessed"
    /\ Classify(ExportExpired) = "finding"
    /\ Classify(ExportFuture) = "no-finding"
    /\ Classify(ExportOwnerRejected) = "no-finding"
    /\ Classify(ExportMissingExpiry) = "not-assessed"
    /\ Classify(ExportConsumer) = "no-finding"
    /\ Classify(ExportIncompleteClosure) = "not-assessed"
    /\ Classify(ExportActiveRetention) = "no-finding"
    /\ Classify(ExportMissingOwner) = "not-assessed"
    /\ Classify(ExportIncomplete) = "not-assessed"
    /\ Classify(ExportMissingPrefix) = "not-assessed"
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

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2 /\ history[1] = Result(ReplicaPositive)
    /\ history[2] = Result(ExportExpired)
    /\ history[1].classification = "finding" /\ history[1].amount = 0
    /\ history[2].classification = "finding" /\ history[2].amount = 0
    /\ history[1].check # history[2].check
    /\ Len(findings) = 2 /\ public_result = history[2]
    /\ findings[1] = FindingKey(history[1])
    /\ findings[2] = FindingKey(history[2])
    /\ consumer_result = public_result
FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 3 /\ history[1].classification = "not-assessed"
    /\ history[2].classification = "not-assessed"
    /\ history[3] = Result(ReplicaRecovery)
    /\ history[3].classification = "finding" /\ history[3].amount = 0
    /\ Len(findings) = 1 /\ public_result = history[3]
    /\ consumer_result = public_result
EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 3 /\ history[1].classification = "finding"
    /\ history[1].check = "s3.temporary_export_expiry"
    /\ history[2].classification = "no-finding"
    /\ history[3].classification = "not-assessed"
    /\ Len(findings) = 1 /\ public_result = history[3]
    /\ consumer_result = public_result

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
