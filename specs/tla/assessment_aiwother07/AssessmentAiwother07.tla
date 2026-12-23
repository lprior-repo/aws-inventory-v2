---- MODULE AssessmentAiwother07 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwother07"
CurInputID == "aws-inventory-v2-aiwother06"
ConsumerID == "aws-inventory-v2-aitcsvsavings"

Checks == {"wother07.idle_memorydb_cluster", "wother07.unused_route53_health_check"}

MissingSignal == -999
SignalDomain == {-2, -1, 0, 1, 3}

MissingDays == -999
DaysDomain == {-3, -2, 0, 6, 7, 13, 14}

MissingCost == 9999
CostDomain == {MissingCost, -2, 0, 49, 50, 99, 100, 4000}

Scopes == {"none", "partial", "complete"}
Exclusions == {"none", "protection", "retention"}
Kinds == {"memorydb-cluster", "route53-health-check"}

MemoryDbGate == 14
Route53Gate == 7
MemoryDbThreshold == 100
Route53Threshold == 50

CheckKind(check) ==
    IF check = "wother07.idle_memorydb_cluster"
    THEN "memorydb-cluster"
    ELSE "route53-health-check"

CheckDays(check) ==
    IF check = "wother07.idle_memorydb_cluster" THEN MemoryDbGate ELSE Route53Gate

CheckThreshold(check) ==
    IF check = "wother07.idle_memorydb_cluster" THEN MemoryDbThreshold ELSE Route53Threshold

Evidence(check, subject, kind, signal, days, scope, cost, exclusion) ==
    [check |-> check, subject |-> subject, kind |-> kind,
     source |-> IF check = "wother07.idle_memorydb_cluster"
               THEN "memorydb://DescribeClusters"
               ELSE "route53://ListHealthChecks",
     signal |-> signal, days |-> days, scope |-> scope,
     cost |-> cost, exclusion |-> exclusion,
     resource_key |-> [kind |-> kind, subject |-> subject],
     inventory_key |-> [kind |-> kind, subject |-> subject],
     provenance_reference |-> "ref-default"]

IdleMemoryDb ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "complete", 4000, "none")
ShortLookback ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 13, "complete", 4000, "none")
NoScope ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "none", 4000, "none")
PartialScope ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "partial", 4000, "none")
MissingCostEv ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "complete", MissingCost, "none")
MissingSignalEv ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             MissingSignal, 14, "complete", 4000, "none")
InvalidDaysEv ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, -2, "complete", 4000, "none")
MissingDaysEv ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, MissingDays, "complete", 4000, "none")
InvalidDaysEvExtreme ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, -3, "complete", 4000, "none")
InvalidSignalEv ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             -1, 14, "complete", 4000, "none")
InvalidSignalEvExtreme ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             -2, 14, "complete", 4000, "none")
BelowThresholdCost ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "complete", 99, "none")
NegativeCostEv ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "complete", -2, "none")
ProtectedMemoryDb ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "complete", 4000, "protection")
ActiveMemoryDb ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             3, 14, "complete", 4000, "none")
UnusedHealthCheck ==
    Evidence("wother07.unused_route53_health_check", 9002, "route53-health-check",
             0, 7, "complete", 50, "none")

BelowGateHealthCheck ==
    Evidence("wother07.unused_route53_health_check", 9002, "route53-health-check",
             0, 7, "complete", 49, "none")
AdverseScope ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "none", 4000, "none")
WrongKind ==
    Evidence("wother07.unused_route53_health_check", 7001, "memorydb-cluster",
             0, 7, "complete", 50, "none")
UnboundMemoryDb == [IdleMemoryDb EXCEPT !.inventory_key = [kind |-> "unbound", subject |-> 0]]
MismatchedMemoryDb ==
    [IdleMemoryDb EXCEPT !.inventory_key = [kind |-> "memorydb-cluster",
                                             subject |-> 7002]]
MismatchedKindMemoryDb ==
    [IdleMemoryDb EXCEPT !.inventory_key = [kind |-> "route53-health-check", subject |-> 7001]]

VARIABLES phase, call, public_result, consumer_result, history, publication,
          batch_case, batch_phase, batch_input, batch_result, batch_rejected_input,
          batch_rejected_result, batch_output_count, batch_retry_attempts,
          batch_retry_pending, batch_valid_retry_supplied, batch_valid_retry_accepted,
          batch_recovery_count, batch_completed
vars == <<phase, call, public_result, consumer_result, history, publication>>
BatchVars == <<batch_case, batch_phase, batch_input, batch_result,
               batch_rejected_input, batch_rejected_result, batch_output_count,
               batch_retry_attempts, batch_retry_pending,
               batch_valid_retry_supplied, batch_valid_retry_accepted,
               batch_recovery_count, batch_completed>>

BatchEntry(subject, region, keySubject, keyRegion, signal, reference) ==
    [subject |-> subject, region |-> region,
     key_subject |-> keySubject, key_region |-> keyRegion,
     signal |-> signal, source |-> "memorydb://DescribeClusters",
     provenance_reference |-> reference]

BatchBase == BatchEntry(7001, 1, 7001, 1, 0, "ref-default")
BatchSameKeyDuplicate == <<BatchBase, BatchBase>>
BatchSameKeyEvidenceConflict ==
    <<BatchBase, BatchEntry(7001, 1, 7001, 1, 1, "ref-default")>>
BatchSameKeyProvenanceConflict ==
    <<BatchBase, BatchEntry(7001, 1, 7001, 1, 0, "ref-other")>>
BatchCrossKeyIdentityReuse ==
    <<BatchBase, BatchEntry(7001, 1, 7002, 1, 0, "ref-other")>>
BatchCrossKeyProvenanceReuse ==
    <<BatchBase, BatchEntry(7002, 1, 7002, 1, 0, "ref-default")>>
BatchDistinctRegions ==
    <<BatchBase, BatchEntry(7001, 2, 7001, 2, 0, "ref-region-2")>>

BatchCases == <<BatchSameKeyDuplicate,
                BatchSameKeyEvidenceConflict,
                BatchSameKeyProvenanceConflict,
                BatchCrossKeyIdentityReuse,
                BatchCrossKeyProvenanceReuse,
                BatchDistinctRegions>>
BatchCaseLimit == Len(BatchCases)
BatchCaseSet == {BatchCases[index] : index \in 1..BatchCaseLimit}

BatchEntryConflict(left, right) ==
    LET sameKey == left.key_subject = right.key_subject
                   /\ left.key_region = right.key_region
        sameEvidenceIdentity == left.subject = right.subject
                               /\ left.region = right.region
        sameProvenanceIdentity == left.source = right.source
                                  /\ left.provenance_reference = right.provenance_reference
    IN (sameKey /\ left # right)
       \/ (sameEvidenceIdentity /\ ~sameKey)
       \/ (sameProvenanceIdentity /\ ~sameKey)

BatchIsAmbiguous(batch) ==
    \E leftIndex, rightIndex \in 1..Len(batch) :
        leftIndex < rightIndex
        /\ BatchEntryConflict(batch[leftIndex], batch[rightIndex])

BatchOutputCount(batch) ==
    IF Len(batch) = 1 THEN 1
    ELSE IF batch[1].key_subject = batch[2].key_subject
            /\ batch[1].key_region = batch[2].key_region
         THEN 1 ELSE Len(batch)

BatchCallerValidRetryA == <<BatchEntry(7999, 7, 7999, 7, 0, "caller-valid-a")>>
BatchCallerValidRetryB == <<BatchEntry(8999, 9, 8999, 9, 0, "caller-valid-b")>>
BatchUnpreparableRetry == <<BatchEntry(7998, 7, 7999, 7, 0, "caller-mismatched-key")>>
BatchValidRetryInputs == {BatchCallerValidRetryA, BatchCallerValidRetryB}
BatchRetryInputs(rejectedBatch) == {rejectedBatch} \cup BatchValidRetryInputs
                                      \cup {BatchUnpreparableRetry}
BatchIsPreparable(batch) ==
    \A entryIndex \in 1..Len(batch) :
        batch[entryIndex].subject = batch[entryIndex].key_subject
        /\ batch[entryIndex].region = batch[entryIndex].key_region

RetryResult(batch) ==
    IF BatchIsAmbiguous(batch) THEN "rejected"
    ELSE IF ~BatchIsPreparable(batch) THEN "prep_error"
    ELSE "accepted"

BatchVariables == <<batch_case, batch_phase, batch_input, batch_result,
                    batch_rejected_input, batch_rejected_result, batch_output_count,
                    batch_retry_attempts, batch_retry_pending,
                    batch_valid_retry_supplied, batch_valid_retry_accepted,
                    batch_recovery_count, batch_completed>>

BatchInit ==
    /\ batch_case = 1
    /\ batch_phase = "submit"
    /\ batch_input = <<>>
    /\ batch_result = "none"
    /\ batch_rejected_input = <<>>
    /\ batch_rejected_result = "none"
    /\ batch_output_count = 0
    /\ batch_retry_attempts = 0
    /\ batch_retry_pending = FALSE
    /\ batch_valid_retry_supplied = FALSE
    /\ batch_valid_retry_accepted = FALSE
    /\ batch_recovery_count = 0
    /\ batch_completed = 0

SubmitBatch ==
    /\ batch_phase = "submit"
    /\ batch_case \in 1..BatchCaseLimit
    /\ batch_input = <<>>
    /\ batch_result = "none"
    /\ LET batch == BatchCases[batch_case]
       IN /\ batch_input' = batch
          /\ batch_result' = RetryResult(batch)
          /\ batch_rejected_input' = IF BatchIsAmbiguous(batch)
                                        THEN batch ELSE batch_rejected_input
          /\ batch_rejected_result' = IF BatchIsAmbiguous(batch)
                                        THEN "rejected" ELSE batch_rejected_result
          /\ batch_valid_retry_supplied' = FALSE
          /\ batch_valid_retry_accepted' = FALSE
          /\ batch_retry_attempts' = 0
          /\ batch_output_count' = 0
          /\ batch_phase' = IF RetryResult(batch) = "accepted" THEN "verify" ELSE "retry_wait"
    /\ UNCHANGED <<batch_case, batch_retry_pending,
                   batch_recovery_count, batch_completed>>

CallerRetry(retryBatch) ==
    /\ batch_phase = "retry_wait"
    /\ batch_result \in {"rejected", "prep_error"}
    /\ batch_rejected_result = "rejected"
    /\ BatchIsAmbiguous(batch_rejected_input)
    /\ retryBatch \in BatchRetryInputs(batch_rejected_input)
    /\ (batch_result = "rejected" /\ batch_case = 2
        => retryBatch = BatchUnpreparableRetry)
    /\ (batch_result = "prep_error" => retryBatch \in BatchValidRetryInputs)
    /\ (retryBatch = batch_rejected_input => batch_retry_attempts < 2)
    /\ batch_input' = retryBatch
    /\ batch_result' = "none"
    /\ batch_output_count' = 0
    /\ batch_retry_attempts' = batch_retry_attempts
                                      + IF retryBatch = batch_rejected_input THEN 1 ELSE 0
    /\ batch_retry_pending' = (retryBatch \in BatchValidRetryInputs)
    /\ batch_valid_retry_supplied' = (batch_valid_retry_supplied
                                      \/ (retryBatch \in BatchValidRetryInputs))
    /\ batch_phase' = "retry_process"
    /\ UNCHANGED <<batch_case, batch_rejected_input, batch_rejected_result,
                   batch_valid_retry_accepted, batch_recovery_count, batch_completed>>

ProcessRetry ==
    /\ batch_phase = "retry_process"
    /\ batch_result = "none"
    /\ batch_output_count = 0
    /\ batch_result' = RetryResult(batch_input)
    /\ batch_output_count' = 0
    /\ batch_phase' = IF RetryResult(batch_input) = "accepted" THEN "verify" ELSE "retry_wait"
    /\ UNCHANGED <<batch_case, batch_input, batch_rejected_input, batch_rejected_result,
                   batch_retry_attempts, batch_retry_pending,
                   batch_valid_retry_supplied, batch_valid_retry_accepted,
                   batch_recovery_count, batch_completed>>

VerifyBatch ==
    /\ batch_phase = "verify"
    /\ batch_result = "accepted"
    /\ ~BatchIsAmbiguous(batch_input)
    /\ batch_output_count = 0
    /\ batch_output_count' = BatchOutputCount(batch_input)
    /\ batch_completed' = batch_completed + 1
    /\ batch_valid_retry_accepted' = (batch_valid_retry_accepted \/ batch_retry_pending)
    /\ batch_recovery_count' = batch_recovery_count + IF batch_retry_pending THEN 1 ELSE 0
    /\ batch_retry_pending' = FALSE
    /\ batch_phase' = "advance"
    /\ UNCHANGED <<batch_case, batch_input, batch_result,
                   batch_rejected_input, batch_rejected_result,
                   batch_retry_attempts, batch_valid_retry_supplied>>

AdvanceBatch ==
    /\ batch_phase = "advance"
    /\ batch_result = "accepted"
    /\ ~BatchIsAmbiguous(batch_input)
    /\ batch_output_count = BatchOutputCount(batch_input)
    /\ IF batch_case = BatchCaseLimit
       THEN /\ batch_phase' = "done"
            /\ batch_case' = batch_case
       ELSE /\ batch_phase' = "submit"
            /\ batch_case' = batch_case + 1
    /\ batch_input' = <<>>
    /\ batch_result' = "none"
    /\ batch_output_count' = 0
    /\ batch_valid_retry_accepted' = FALSE
    /\ UNCHANGED <<batch_rejected_input, batch_rejected_result,
                   batch_retry_attempts, batch_retry_pending,
                   batch_valid_retry_supplied, batch_recovery_count, batch_completed>>

BatchTerminal ==
    /\ batch_phase = "done"
    /\ UNCHANGED BatchVariables

CallerRetries ==
    \E retryBatch \in BatchRetryInputs(batch_rejected_input) : CallerRetry(retryBatch)

BatchStep == SubmitBatch \/ CallerRetries
             \/ ProcessRetry \/ VerifyBatch \/ AdvanceBatch \/ BatchTerminal
BatchRecoveryCompletes ==
    ( [] (batch_phase = "retry_wait"
          => <> (batch_phase = "retry_process" /\ batch_retry_pending)) )
    => <> (batch_phase = "done" /\ batch_recovery_count = 4
           /\ batch_completed = BatchCaseLimit)
UnpreparableRetryRecovers ==
    ( [] (batch_phase = "retry_wait" /\ batch_result = "prep_error"
          => <> (batch_retry_pending /\ batch_input \in BatchValidRetryInputs)) )
    => [] (batch_phase = "retry_wait" /\ batch_result = "prep_error"
           => <> batch_valid_retry_accepted)
ValidCallerRetryEventuallyAccepted ==
    [] (batch_retry_pending => <> batch_valid_retry_accepted)
BatchInvalidRetriesRemainRejected ==
    [] (batch_phase = "retry_wait" /\ batch_input = batch_rejected_input
        => batch_result = "rejected" /\ batch_output_count = 0)
BatchUnpreparableRetryFailsClosed ==
    [] (batch_phase = "retry_wait" /\ batch_input = BatchUnpreparableRetry
        => batch_result = "prep_error" /\ batch_output_count = 0)

AllEvidence == {IdleMemoryDb, ShortLookback, NoScope, PartialScope, MissingCostEv,
                BelowThresholdCost, ProtectedMemoryDb, ActiveMemoryDb, UnusedHealthCheck,
                BelowGateHealthCheck, AdverseScope, MissingSignalEv, InvalidDaysEv, MissingDaysEv,
                InvalidSignalEv, NegativeCostEv, WrongKind, UnboundMemoryDb,
                MismatchedMemoryDb, MismatchedKindMemoryDb}

EdgeEvidence == {InvalidDaysEvExtreme, InvalidSignalEvExtreme}

Eligible(ev) == ev.kind = CheckKind(ev.check)
Excluded(ev) == ev.exclusion # "none"
SignalProven(ev) == (ev.signal = -2) \/ (ev.signal = -1) \/ (ev.signal = 0) \/ (ev.signal = 1) \/ (ev.signal = 3)
SignalAboveIdle(ev) ==
    IF SignalProven(ev) THEN ev.signal > 0 ELSE FALSE
DaysProven(ev) == (ev.days = -3) \/ (ev.days = -2) \/ (ev.days = 0) \/ (ev.days = 6) \/ (ev.days = 7) \/ (ev.days = 13) \/ (ev.days = 14)
ScopeComplete(ev) == ev.scope = "complete"
InventoryBound(ev) == ev.inventory_key = ev.resource_key

Classify(ev) ==
    IF ~Eligible(ev) THEN "not-eligible"
    ELSE IF Excluded(ev) THEN "excluded"
    ELSE IF ev.days = MissingDays THEN "not-assessed"
    ELSE IF ~DaysProven(ev) THEN "not-assessed"
    ELSE IF ev.days < 0 THEN "not-assessed"
    ELSE IF ev.days < CheckDays(ev.check) THEN "not-assessed"
    ELSE IF ~ScopeComplete(ev) THEN "not-assessed"
    ELSE IF ~SignalProven(ev) THEN "not-assessed"
    ELSE IF ev.signal = MissingSignal THEN "not-assessed"
    ELSE IF ev.signal < 0 THEN "not-assessed"
    ELSE IF ev.signal > 0 THEN "not-idle"
    ELSE "not-assessed"

PricedSavings(ev) == 0

RequestedCurrencyAt(index) ==
    IF Scenario = "edge" /\ index = 2 THEN "EUR" ELSE "USD"

RecommendationAllowed(classification, currency) == FALSE

PublicResult(ev) ==
    [classification |-> Classify(ev),
     savings |-> 0,
     evidence |-> ev,
     source |-> ev.source,
     signal |-> ev.signal]

NotAssessedReason(ev) ==
    IF ev.days = MissingDays THEN "MissingObservation"
    ELSE IF ~DaysProven(ev) THEN "MissingObservation"
    ELSE IF ev.days < 0 THEN "InvalidQuantity"
    ELSE IF ev.days < CheckDays(ev.check) THEN "ShortObservationWindow"
    ELSE IF ev.scope = "none" THEN "MissingDependencyScope"
    ELSE IF ev.scope = "partial" THEN "PartialDependencyScope"
    ELSE IF ~SignalProven(ev) THEN "MissingSignal"
    ELSE IF ev.signal = MissingSignal THEN "MissingSignal"
    ELSE IF ev.signal < 0 THEN "InvalidQuantity"
    ELSE "MissingPriceEvidence"

CanPrepare(ev) ==
    ev.inventory_key = ev.resource_key
    /\ Classify(ev) = "not-assessed"
    /\ NotAssessedReason(ev) = "MissingPriceEvidence"

NoError == [kind |-> "none", reason |-> "none"]

PrepareError(ev) ==
    [kind |-> IF ev.inventory_key # ev.resource_key THEN "InventoryBindingMismatch"
              ELSE IF Classify(ev) = "not-assessed" THEN "Unpriced"
              ELSE IF Classify(ev) = "not-eligible" THEN "NotEligible"
              ELSE IF Classify(ev) = "excluded" THEN "Excluded"
              ELSE "NotIdle",
     reason |-> IF ev.inventory_key # ev.resource_key THEN "InventoryBindingMismatch"
                ELSE IF Classify(ev) = "not-assessed"
                     THEN NotAssessedReason(ev) ELSE "none"]

ResultFor(ev, currency) ==
    IF CanPrepare(ev)
    THEN [status |-> "prepared",
          classification |-> Classify(ev), savings |-> 0,
          currency |-> currency, recommendation |-> "not-priced",
          evidence |-> ev, source |-> ev.source, signal |-> ev.signal,
          error |-> NoError]
    ELSE [status |-> "error",
          classification |-> "none", savings |-> 0,
          currency |-> currency, recommendation |-> "none",
          evidence |-> ev, source |-> ev.source, signal |-> ev.signal,
          error |-> PrepareError(ev)]

Result(ev) == ResultFor(ev, "USD")

RecommendationStatus(ev, currency) ==
    IF ResultFor(ev, currency).status = "prepared" THEN "not-priced" ELSE "error"

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     evidence |-> [Evidence("wother07.idle_memorydb_cluster", 0, "memorydb-cluster", MissingSignal,
                            MissingDays, "none", MissingCost, "none")
                  EXCEPT !.resource_key = [kind |-> "unbound", subject |-> 0],
                          !.inventory_key = [kind |-> "unbound", subject |-> 0]],
     source |-> "memorydb://DescribeClusters",
     signal |-> MissingSignal]

NoConsumerResult ==
    [status |-> "initial",
     classification |-> "not-eligible", savings |-> 0,
     currency |-> "USD", recommendation |-> "none",
     evidence |-> NoResult.evidence,
     source |-> NoResult.evidence.source,
     signal |-> NoResult.evidence.signal,
     error |-> NoError]

Calls ==
    CASE Scenario = "happy" -> <<IdleMemoryDb, UnusedHealthCheck>>
      [] Scenario = "failure" -> <<IdleMemoryDb, NoScope>>
      [] Scenario = "edge" -> <<IdleMemoryDb, UnboundMemoryDb, IdleMemoryDb>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {PublicResult(ev) : ev \in AllEvidence}
ConsumerResultDomain == {NoConsumerResult}
    \cup {ResultFor(ev, "USD") : ev \in AllEvidence}
    \cup {ResultFor(ev, "EUR") : ev \in AllEvidence}


Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoConsumerResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ BatchInit

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == ResultFor(Calls[call], RequestedCurrencyAt(call))
       IN /\ public_result' = PublicResult(Calls[call])
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.recommendation = "accepted"
                                THEN <<result.savings>>
                                ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
BatchNext == BatchStep
CombinedNext == (Next /\ UNCHANGED BatchVars) \/ (BatchNext /\ UNCHANGED vars)
BatchSafetySpec == Init /\ [][BatchNext /\ UNCHANGED vars]_<<vars, BatchVars>>
SafetySpec == Init /\ [][CombinedNext]_<<vars, BatchVars>>
Spec == SafetySpec /\ WF_vars(Evaluate)
        /\ WF_<<batch_phase, batch_case, batch_input, batch_result,
                batch_rejected_input, batch_rejected_result,
                batch_output_count>>(SubmitBatch)
        /\ WF_<<batch_phase, batch_input, batch_result, batch_output_count,
                batch_rejected_input, batch_rejected_result,
                batch_valid_retry_accepted, batch_retry_pending,
                batch_recovery_count>>(ProcessRetry)
        /\ WF_<<batch_phase, batch_input, batch_result, batch_output_count,
                batch_retry_attempts, batch_retry_pending,
                batch_valid_retry_supplied>>(CallerRetries)
        /\ WF_<<batch_phase, batch_input, batch_result, batch_output_count,
                batch_completed, batch_valid_retry_accepted,
                batch_retry_pending, batch_recovery_count>>(VerifyBatch)
        /\ WF_<<batch_phase, batch_case, batch_input, batch_result,
                batch_output_count, batch_completed>>(AdvanceBatch)

BatchConflictSafety ==
    /\ batch_case \in 1..BatchCaseLimit
    /\ batch_phase \in {"submit", "retry_wait", "retry_process", "verify", "advance", "done"}
    /\ batch_result \in {"none", "accepted", "rejected", "prep_error"}
    /\ batch_rejected_result \in {"none", "rejected"}
    /\ batch_input \in ({<<>>} \cup BatchCaseSet \cup BatchValidRetryInputs
                         \cup {BatchUnpreparableRetry})
    /\ batch_rejected_input \in ({<<>>} \cup BatchCaseSet)
    /\ batch_output_count \in {0, 1, 2}
    /\ batch_retry_attempts \in 0..(2 * BatchCaseLimit)
    /\ batch_retry_pending \in BOOLEAN
    /\ batch_valid_retry_supplied \in BOOLEAN
    /\ batch_valid_retry_accepted \in BOOLEAN
    /\ (batch_retry_pending => batch_input \in BatchValidRetryInputs
        /\ batch_phase \in {"retry_process", "verify"})
    /\ batch_recovery_count \in 0..BatchCaseLimit
    /\ batch_completed \in 0..BatchCaseLimit
    /\ (batch_phase = "submit" => batch_input = <<>> /\ batch_result = "none")
    /\ (batch_phase = "retry_wait" /\ batch_input = BatchUnpreparableRetry
        => batch_result = "prep_error" /\ batch_output_count = 0)
    /\ (batch_phase = "retry_wait" /\ batch_result = "rejected"
        /\ batch_case = 2
        => batch_rejected_result = "rejected"
           /\ BatchIsAmbiguous(batch_rejected_input))
    /\ (batch_phase = "retry_wait" /\ batch_result = "rejected"
        /\ batch_case # 2
        => batch_rejected_result = "rejected"
           /\ BatchIsAmbiguous(batch_input)
           /\ batch_input = batch_rejected_input
           /\ BatchIsAmbiguous(batch_rejected_input))
    /\ (batch_phase = "retry_wait" /\ batch_result = "prep_error"
        => batch_rejected_result = "rejected"
           /\ ~BatchIsAmbiguous(batch_input)
           /\ ~BatchIsPreparable(batch_input)
           /\ batch_output_count = 0)
    /\ (batch_phase = "retry_process" => batch_result = "none"
        /\ batch_rejected_result = "rejected" /\ batch_output_count = 0)
    /\ (batch_phase = "retry_process" /\ ~batch_retry_pending
        => batch_input = BatchUnpreparableRetry
           \/ batch_input = batch_rejected_input)
    /\ (batch_phase = "retry_process" /\ batch_retry_pending
        => batch_input \in BatchValidRetryInputs
           /\ RetryResult(batch_input) = "accepted")
    /\ (batch_phase = "verify" => batch_result = "accepted"
        /\ ~BatchIsAmbiguous(batch_input) /\ BatchIsPreparable(batch_input)
        /\ batch_output_count = 0)
    /\ (batch_valid_retry_accepted
        => batch_input \in BatchValidRetryInputs
           /\ batch_output_count = 1
           /\ batch_rejected_result = "rejected")
    /\ (batch_phase = "advance" => batch_result = "accepted"
        /\ ~BatchIsAmbiguous(batch_input)
        /\ batch_output_count = BatchOutputCount(batch_input)
        /\ batch_completed > 0)
    /\ (batch_phase = "done" => batch_recovery_count = 4
        /\ batch_completed = BatchCaseLimit)
    /\ (batch_phase = "advance" => batch_output_count \in {1, 2})
    /\ (batch_retry_pending => batch_valid_retry_supplied
        /\ batch_phase \in {"retry_process", "verify"})
    /\ (batch_valid_retry_accepted => batch_valid_retry_supplied
        /\ batch_rejected_result = "rejected")
    /\ (batch_valid_retry_accepted => batch_recovery_count > 0)
    /\ (batch_phase = "advance" /\ batch_valid_retry_accepted
        => batch_input \in BatchValidRetryInputs
           /\ batch_output_count = 1)
    /\ (batch_recovery_count <= batch_completed)
    /\ (batch_case = BatchCaseLimit /\ batch_phase = "advance"
        => batch_input = BatchDistinctRegions /\ batch_output_count = 2)

InventoryBindingRequired ==
    /\ IdleMemoryDb.inventory_key = IdleMemoryDb.resource_key
    /\ ResultFor(IdleMemoryDb, "USD").status = "prepared"
    /\ ResultFor(IdleMemoryDb, "USD").evidence = IdleMemoryDb
    /\ UnboundMemoryDb.inventory_key = [kind |-> "unbound", subject |-> 0]
    /\ ResultFor(UnboundMemoryDb, "USD").status = "error"
    /\ ResultFor(UnboundMemoryDb, "USD").classification = "none"
    /\ ResultFor(UnboundMemoryDb, "USD").error =
         [kind |-> "InventoryBindingMismatch", reason |-> "InventoryBindingMismatch"]
    /\ MismatchedMemoryDb.inventory_key # MismatchedMemoryDb.resource_key
    /\ ResultFor(MismatchedMemoryDb, "USD").status = "error"
    /\ ResultFor(MismatchedMemoryDb, "USD").classification = "none"
    /\ ResultFor(MismatchedMemoryDb, "USD").error =
         [kind |-> "InventoryBindingMismatch", reason |-> "InventoryBindingMismatch"]
    /\ MismatchedKindMemoryDb.inventory_key # MismatchedKindMemoryDb.resource_key
    /\ ResultFor(MismatchedKindMemoryDb, "USD").status = "error"
    /\ ResultFor(MismatchedKindMemoryDb, "USD").classification = "none"
    /\ ResultFor(MismatchedKindMemoryDb, "USD").error =
         [kind |-> "InventoryBindingMismatch", reason |-> "InventoryBindingMismatch"]

NoPriceEvidenceHasNoSavings ==
    /\ \A ev \in AllEvidence :
         (Classify(ev) = "not-assessed" => PricedSavings(ev) = 0)
    /\ \A ev \in AllEvidence :
         (~InventoryBound(ev) => ResultFor(ev, "USD").status = "error")
    /\ Classify(IdleMemoryDb) = "not-assessed"
    /\ PricedSavings(IdleMemoryDb) = 0
    /\ RecommendationStatus(IdleMemoryDb, "USD") = "not-priced"
    /\ Classify(UnusedHealthCheck) = "not-assessed"
    /\ PricedSavings(UnusedHealthCheck) = 0
    /\ RecommendationStatus(UnusedHealthCheck, "USD") = "not-priced"
    /\ RecommendationStatus(NoScope, "USD") = "error"
    /\ ResultFor(NoScope, "USD").error =
         [kind |-> "Unpriced", reason |-> "MissingDependencyScope"]

SignedQuantitiesStayInvalid ==
    /\ InvalidDaysEv.days < 0
    /\ InvalidSignalEv.signal < 0
    /\ InvalidDaysEv.days \in DaysDomain
    /\ InvalidSignalEv.signal \in SignalDomain
    /\ InvalidDaysEvExtreme.days \in DaysDomain
    /\ InvalidSignalEvExtreme.signal \in SignalDomain
    /\ InvalidDaysEvExtreme.days < 0
    /\ InvalidSignalEvExtreme.signal < 0
    /\ Classify(InvalidDaysEvExtreme) = "not-assessed"
    /\ NotAssessedReason(InvalidDaysEvExtreme) = "InvalidQuantity"
    /\ Classify(InvalidSignalEvExtreme) = "not-assessed"
    /\ NotAssessedReason(InvalidSignalEvExtreme) = "InvalidQuantity"
    /\ Classify(InvalidDaysEv) = "not-assessed"
    /\ NotAssessedReason(InvalidDaysEv) = "InvalidQuantity"
    /\ Classify(InvalidSignalEv) = "not-assessed"
    /\ NotAssessedReason(InvalidSignalEv) = "InvalidQuantity"

ResultHistoryMatchesPublic ==
    \A i \in 1..Len(history) :
          /\ history[i].evidence = Calls[i]
          /\ (history[i].status = "prepared" =>
              /\ history[i].evidence.source = Calls[i].source
              /\ history[i].evidence.signal = Calls[i].signal
              /\ history[i].source = PublicResult(history[i].evidence).source
              /\ history[i].signal = PublicResult(history[i].evidence).signal
              /\ history[i].classification = PublicResult(history[i].evidence).classification
              /\ history[i].recommendation = "not-priced"
              /\ history[i].savings = PublicResult(history[i].evidence).savings
              /\ history[i].error = NoError)
          /\ (history[i].status = "error" =>
              /\ history[i].source = Calls[i].source
              /\ history[i].signal = Calls[i].signal
              /\ history[i].classification = "none"
              /\ history[i].recommendation = "none"
              /\ history[i].savings = 0
              /\ history[i].error.kind # "none")

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllEvidence)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ public_result.source \in {"memorydb://DescribeClusters", "route53://ListHealthChecks"}
    /\ (public_result.signal = MissingSignal \/ public_result.signal \in SignalDomain)
    /\ consumer_result \in ConsumerResultDomain
    /\ consumer_result.source \in {"memorydb://DescribeClusters", "route53://ListHealthChecks"}
    /\ (consumer_result.signal = MissingSignal \/ consumer_result.signal \in SignalDomain)
    /\ history \in Seq(ConsumerResultDomain)
    /\ Len(history) <= CallLimit
    /\ \A i \in 1..Len(history) : history[i].source \in {"memorydb://DescribeClusters", "route53://ListHealthChecks"}
    /\ \A i \in 1..Len(history) : history[i].signal = MissingSignal \/ history[i].signal \in SignalDomain
    /\ publication \in {<<n>> : n \in 0..5000} \cup {<<>>}
    /\ \A index \in 1..CallLimit : RequestedCurrencyAt(index) \in {"USD", "EUR"}

EvidenceTypes ==
    /\ \A ev \in AllEvidence :
         /\ ev.check \in Checks
         /\ ev.kind \in Kinds
         /\ ev.source \in {"memorydb://DescribeClusters", "route53://ListHealthChecks"}
         /\ (ev.check = "wother07.idle_memorydb_cluster" => ev.source = "memorydb://DescribeClusters")
         /\ (ev.check = "wother07.unused_route53_health_check" => ev.source = "route53://ListHealthChecks")
         /\ (ev.signal = MissingSignal \/ ev.signal \in SignalDomain)
         /\ (ev.days = MissingDays \/ ev.days \in DaysDomain)
         /\ ev.scope \in Scopes
         /\ ev.cost \in CostDomain
         /\ ev.exclusion \in Exclusions
         /\ ev.subject \in 0..10000
         /\ ev.resource_key = [kind |-> ev.kind, subject |-> ev.subject]
         /\ ev.inventory_key \in {[kind |-> kind, subject |-> subject] :
                                    kind \in Kinds \cup {"unbound", "none"}, subject \in 0..10000}

EligibilityIsolatesCheck ==
    \A ev \in AllEvidence :
        (Eligible(ev) <=> Classify(ev) # "not-eligible")
    /\ Classify(WrongKind) = "not-eligible"
    /\ Classify(IdleMemoryDb) = "not-assessed"
    /\ Classify(UnusedHealthCheck) = "not-assessed"

NotAssessedHasNoSavings ==
    \A ev \in AllEvidence :
        Classify(ev) \in {"not-assessed", "excluded", "not-eligible", "not-idle"}
            => PricedSavings(ev) = 0
    /\ Classify(NoScope) = "not-assessed"
    /\ Classify(PartialScope) = "not-assessed"
    /\ Classify(MissingCostEv) = "not-assessed"
    /\ Classify(ShortLookback) = "not-assessed"
    /\ Classify(ActiveMemoryDb) = "not-idle"
    /\ Classify(ProtectedMemoryDb) = "excluded"
    /\ PricedSavings(NoScope) = 0

ExcludedHasNoSavings ==
    \A ev \in AllEvidence :
        (Excluded(ev) => Classify(ev) = "excluded" /\ PricedSavings(ev) = 0)
    /\ Classify(ProtectedMemoryDb) = "excluded"
    /\ (publication # <<>> => public_result.classification = "not-assessed")

AnActiveSubjectIsNotIdle ==
    \A ev \in AllEvidence :
        (Eligible(ev) /\ SignalAboveIdle(ev)
            => Classify(ev) = "not-idle" /\ PricedSavings(ev) = 0)
    /\ Classify(ActiveMemoryDb) = "not-idle"

RawCostNeverPrices ==
    /\ Classify(BelowThresholdCost) = "not-assessed"
    /\ Classify(BelowGateHealthCheck) = "not-assessed"
    /\ Classify(IdleMemoryDb) = "not-assessed"
    /\ Classify(UnusedHealthCheck) = "not-assessed"
    /\ PricedSavings(BelowThresholdCost) = 0
    /\ IdleMemoryDb.cost = 4000
    /\ BelowThresholdCost.cost = MemoryDbThreshold - 1

SavingsAlwaysAbsent ==
    \A ev \in AllEvidence : PricedSavings(ev) = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = ResultFor(Calls[i], RequestedCurrencyAt(i))
    /\ ResultHistoryMatchesPublic
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = PublicResult(Calls[Len(history)]))

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result.evidence = public_result.evidence
    /\ consumer_result.source = public_result.source
    /\ consumer_result.signal = public_result.signal
    /\ (consumer_result.status # "error" =>
          consumer_result.classification = public_result.classification)
    /\ (consumer_result.status = "prepared" =>
          /\ consumer_result.recommendation = "not-priced"
          /\ consumer_result.savings = 0
          /\ consumer_result.error = NoError)
    /\ (consumer_result.status = "error" =>
          /\ consumer_result.classification = "none"
          /\ consumer_result.recommendation = "none"
          /\ consumer_result.savings = 0
          /\ consumer_result.error.kind # "none")
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ consumer_result.recommendation # "accepted"
    /\ consumer_result.savings = 0
    /\ publication = <<>>
    /\ (consumer_result.status = "prepared" =>
          consumer_result.recommendation = "not-priced")
    /\ (consumer_result.status = "error" =>
          consumer_result.error.kind # "none")

ValidAdverseRecoveryHasNoStalePublication ==
    /\ (Scenario = "edge" /\ Len(history) >= 1 =>
          /\ history[1] = ResultFor(IdleMemoryDb, "USD")
          /\ history[1].status = "prepared"
          /\ history[1].classification = "not-assessed"
          /\ history[1].savings = 0
          /\ publication = <<>>)
    /\ (Scenario = "edge" /\ Len(history) >= 2 =>
          /\ history[2] = ResultFor(UnboundMemoryDb, "EUR")
          /\ history[2].classification = "none"
          /\ history[2].status = "error"
          /\ history[2].recommendation = "none"
          /\ history[2].error.reason = "InventoryBindingMismatch"
          /\ history[2].savings = 0
          /\ publication = <<>>)
    /\ (Scenario = "edge" /\ Len(history) = 3 =>
          /\ history[3] = ResultFor(IdleMemoryDb, "USD")
          /\ history[3].status = "prepared"
          /\ history[3].classification = "not-assessed"
          /\ history[3].savings = 0
          /\ consumer_result = history[3]
          /\ publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1].source = "memorydb://DescribeClusters"
    /\ history[1].signal = 0
    /\ history[2].source = "route53://ListHealthChecks"
    /\ history[2].signal = 0
    /\ history[1] = Result(IdleMemoryDb)
    /\ history[1].classification = "not-assessed"
    /\ history[1].currency = "USD"
    /\ history[1].recommendation = "not-priced"
    /\ history[1].savings = 0
    /\ history[2] = Result(UnusedHealthCheck)
    /\ history[2].classification = "not-assessed"
    /\ history[2].currency = "USD"
    /\ history[2].recommendation = "not-priced"
    /\ history[2].savings = 0
    /\ public_result = PublicResult(UnusedHealthCheck)
    /\ consumer_result = ResultFor(UnusedHealthCheck, "USD")
    /\ publication = <<>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1].source = "memorydb://DescribeClusters"
    /\ history[1].signal = 0
    /\ history[2].source = "memorydb://DescribeClusters"
    /\ history[2].signal = 0
    /\ history[1] = Result(IdleMemoryDb)
    /\ history[1].classification = "not-assessed"
    /\ history[1].savings = 0
    /\ history[2] = Result(NoScope)
    /\ history[2].classification = "none"
    /\ history[2].status = "error"
    /\ history[2].recommendation = "none"
    /\ history[2].error = [kind |-> "Unpriced", reason |-> "MissingDependencyScope"]
    /\ history[2].savings = 0
    /\ public_result = PublicResult(NoScope)
    /\ consumer_result = ResultFor(NoScope, "USD")
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1].source = "memorydb://DescribeClusters"
    /\ history[1].signal = 0
    /\ history[2].source = "memorydb://DescribeClusters"
    /\ history[2].signal = 0
    /\ history[3].source = "memorydb://DescribeClusters"
    /\ history[3].signal = 0
    /\ history[1] = Result(IdleMemoryDb)
    /\ history[1].status = "prepared"
    /\ history[1].classification = "not-assessed"
    /\ history[1].recommendation = "not-priced"
    /\ history[1].savings = 0
    /\ history[2] = ResultFor(UnboundMemoryDb, "EUR")
    /\ history[2].classification = "none"
    /\ history[2].currency = "EUR"
    /\ history[2].status = "error"
    /\ history[2].recommendation = "none"
    /\ history[2].error = [kind |-> "InventoryBindingMismatch",
                            reason |-> "InventoryBindingMismatch"]
    /\ history[2].savings = 0
    /\ history[3] = ResultFor(IdleMemoryDb, "USD")
    /\ history[3].status = "prepared"
    /\ history[3].classification = "not-assessed"
    /\ history[3].currency = "USD"
    /\ history[3].recommendation = "not-priced"
    /\ history[3].savings = 0
    /\ public_result = PublicResult(IdleMemoryDb)
    /\ consumer_result = ResultFor(IdleMemoryDb, "USD")
    /\ publication = <<>>

HappyWitnessAbsent == ~HappyWitness
FailureWitnessAbsent == ~FailureWitness
EdgeWitnessAbsent == ~EdgeWitness

HappyEventually == <>HappyWitness
FailureEventually == <>FailureWitness
EdgeEventually == <>EdgeWitness

HappyLiveness == HappyEventually
FailureLiveness == FailureEventually
EdgeLiveness == EdgeEventually

=============================================================================
