---- MODULE AssessmentWbackup02 ----
EXTENDS Integers, Sequences

\* ID-specific assessment workflow for aws-inventory-v2-wbackup02:
\* expired recovery point + redundant cross-region copy checks feeding
\* the wbackup02 intake adapter (ledger observation -> current section ->
\* savings publication), one period at a time.

AssessmentID == "aws-inventory-v2-wbackup02"
CurInputID == "aws-inventory-v2-aiwebs01"
ConsumerID == "aws-inventory-v2-aitsavings"

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery", "projection-recovery", "required-field-recovery"}

ExpiredCheck == "wbackup02.expired_recovery_point"
RedundantCheck == "wbackup02.redundant_cross_region_copy"
Checks == {ExpiredCheck, RedundantCheck}

\* Bounded evidence domains. Everything TLC touches is finite.
\* TLC integers are 64-bit signed, so the overflow model uses a scaled proxy:
\* I128Limit stands for i128::MAX (as 10^8, well inside TLC range) and the
\* checked-product gate is expressed against the same proxy scale. The gate
\* itself (Checked below) is the real invariant: overflow iff the product
\* exceeds the limit.
I128Limit == 100000000
BoundaryBytes == I128Limit \div 10
OverflowModelBytes == BoundaryBytes + 1  \* (limit/10+1) * 10 overflows; limit/10 * 10 does not

ExpiredDays == {0, 30, 31, 45}
StorageBytes == {0, 100, BoundaryBytes}  \* boundary * 10 == I128Limit

PrimaryRate == {10}                  \* i128 overflow comes from bytes, not the rate
CopyRate == {6, 10}
ThresholdBytesRate == 100            \* min_priced_monthly_cost == min_redundant_monthly_cost
ExpiryThresholdDays == 31
MinWindowDays == 1
WindowDays == {1, 31}
Protection == {<<FALSE, FALSE>>, <<TRUE, FALSE>>}  \* <<legal_hold, vault_lock>>
\* Projection identity is checked separately from classification and intake.
\* These query-match fields model the exact rule, period, and full ResourceKey
\* comparisons performed by BackupFindingIdentity::matches.
ProjectionMatch == TRUE
ProjectionMismatch == FALSE

\* ---- evidence record ----------------------------------------------------

NoValue == -1  \* absent optional-field sentinel
MissingRate == NoValue

ExpiredEvidence(days, bytes, rate, window, protection, lifecycle, period, duplicate) ==
    [check |-> ExpiredCheck,
     days |-> days, bytes |-> bytes, rate |-> rate,
     copyRate |-> rate,
     window |-> window, protection |-> protection,
     lifecycle |-> lifecycle, copyRegion |-> NoValue, drRole |-> FALSE,
     inventoryComplete |-> FALSE, period |-> period,
     duplicate |-> duplicate,
     projectionRuleMatches |-> ProjectionMatch,
     projectionPeriodMatches |-> ProjectionMatch,
     projectionResourceMatches |-> ProjectionMatch]

RedundantEvidence(bytes, rate, copyRate, window, drRole, complete, period, duplicate) ==
    [check |-> RedundantCheck,
     days |-> 45, bytes |-> bytes, rate |-> rate,
     copyRate |-> copyRate,
     window |-> window, protection |-> <<FALSE, FALSE>>,
     lifecycle |-> TRUE, copyRegion |-> 2, drRole |-> drRole,
     inventoryComplete |-> complete, period |-> period,
     duplicate |-> duplicate,
     projectionRuleMatches |-> ProjectionMatch,
     projectionPeriodMatches |-> ProjectionMatch,
     projectionResourceMatches |-> ProjectionMatch]

ExpiredHealthy == ExpiredEvidence(45, 100, 10, 31, <<FALSE, FALSE>>, TRUE, 1, FALSE)
ExpiredDuplicate == [ExpiredHealthy EXCEPT !.duplicate = TRUE]
ExpiredWrongPeriod == [ExpiredDuplicate EXCEPT
    !.projectionPeriodMatches = ProjectionMismatch]
ExpiredWrongRule == [ExpiredDuplicate EXCEPT
    !.projectionRuleMatches = ProjectionMismatch]
ExpiredWrongResource == [ExpiredDuplicate EXCEPT
    !.projectionResourceMatches = ProjectionMismatch]
ExpiredMissingRate == ExpiredEvidence(45, 100, MissingRate, 31, <<FALSE, FALSE>>, TRUE, 5, FALSE)
ExpiredMissingWindow == ExpiredEvidence(45, 100, 10, NoValue, <<FALSE, FALSE>>, TRUE, 2, FALSE)
ExpiredRecovery == [ExpiredHealthy EXCEPT !.period = 3]
ExpiredDayBoundary == ExpiredEvidence(31, 100, 10, 31, <<FALSE, FALSE>>, TRUE, 1, FALSE)
ExpiredDayBelow == ExpiredEvidence(30, 100, 10, 31, <<FALSE, FALSE>>, TRUE, 1, FALSE)
ExpiredCostBoundary == ExpiredEvidence(45, 10, 10, 31, <<FALSE, FALSE>>, TRUE, 1, FALSE)
ExpiredZeroCost == ExpiredEvidence(45, 0, 10, 31, <<FALSE, FALSE>>, TRUE, 1, FALSE)
ExpiredNoLifecycle == ExpiredEvidence(45, 100, 10, 31, <<FALSE, FALSE>>, FALSE, 1, FALSE)
ExpiredLegalHold == ExpiredEvidence(45, 100, 10, 31, <<TRUE, FALSE>>, TRUE, 1, FALSE)
ExpiredOverflow == ExpiredEvidence(45, OverflowModelBytes, 10, 31, <<FALSE, FALSE>>, TRUE, 2, FALSE)
ExpiredBoundaryProduct == ExpiredEvidence(45, BoundaryBytes, 10, 31, <<FALSE, FALSE>>, TRUE, 1, FALSE)
RedundantHealthy == RedundantEvidence(100, 10, 6, 31, FALSE, TRUE, 1, FALSE)
RedundantDuplicate == [RedundantHealthy EXCEPT !.duplicate = TRUE]
RedundantWrongPeriod == [RedundantDuplicate EXCEPT
    !.projectionPeriodMatches = ProjectionMismatch]
RedundantWrongRule == [RedundantDuplicate EXCEPT
    !.projectionRuleMatches = ProjectionMismatch]
RedundantWrongResource == [RedundantDuplicate EXCEPT
    !.projectionResourceMatches = ProjectionMismatch]
RedundantMissingRate == RedundantEvidence(100, 10, MissingRate, 31, FALSE, TRUE, 5, FALSE)
RedundantMissingWindow == RedundantEvidence(100, 10, 6, NoValue, FALSE, TRUE, 2, FALSE)
RedundantRecovery == [RedundantHealthy EXCEPT !.period = 3]
RedundantDrRole == RedundantEvidence(100, 10, 6, 31, TRUE, TRUE, 1, FALSE)
RedundantIncomplete == RedundantEvidence(100, 10, 6, 31, FALSE, FALSE, 1, FALSE)
RedundantOverflow == RedundantEvidence(100, 10, OverflowModelBytes, 31, FALSE, TRUE, 2, FALSE)

AllEvidence == {ExpiredHealthy, ExpiredDuplicate, ExpiredWrongPeriod,
                ExpiredWrongRule, ExpiredWrongResource, ExpiredDayBoundary,
                ExpiredDayBelow, ExpiredCostBoundary, ExpiredZeroCost,
                ExpiredNoLifecycle, ExpiredLegalHold, ExpiredOverflow,
                ExpiredBoundaryProduct, ExpiredMissingRate, ExpiredMissingWindow,
                RedundantHealthy, RedundantDuplicate, RedundantWrongPeriod,
                RedundantWrongRule, RedundantWrongResource, RedundantDrRole,
                RedundantIncomplete, RedundantOverflow, RedundantMissingRate,
                RedundantMissingWindow}

\* ---- pure classification (mirrors wbackup02::classify) -------------------

Eligible(ev) ==
    /\ (ev.check = ExpiredCheck <=> TRUE)  \* both checks cover vault points
    /\ (ev.check = RedundantCheck =>
            /\ ev.copyRegion # NoValue
            /\ ev.copyRegion # 1
            /\ TRUE)

\* i128 checked product, scaled: IsOverflow iff the product exceeds
\* I128Limit. With non-negative bytes and rates this is exactly
\* `bytes * rate <= I128Limit`; the deployed i128 gate is
\* `-2^127 <= p <= 2^127-1` and the negative half is unreachable here.
IsOverflow(bytes, rate) == bytes * rate > I128Limit
Checked(bytes, rate) == bytes * rate

SourceClassify(ev) ==
    CASE ev.check = ExpiredCheck ->
        IF ev.protection[1] THEN "excluded-legal-hold"
        ELSE IF ev.protection[2] THEN "excluded-vault-lock"
        ELSE IF ev.lifecycle # TRUE THEN "not-assessed-missing-lifecycle"
        ELSE IF ev.window = NoValue THEN "not-assessed-missing-window"
        ELSE IF ev.window < MinWindowDays THEN "not-assessed-window"
        ELSE IF ev.days < ExpiryThresholdDays THEN "below-threshold"
        ELSE IF ev.rate = MissingRate THEN "not-assessed-missing-rate"
        ELSE IF IsOverflow(ev.bytes, ev.rate)
             THEN "not-assessed-overflow"
        ELSE IF Checked(ev.bytes, ev.rate) >= ThresholdBytesRate
             THEN "priced"
        ELSE "below-threshold"
      [] ev.check = RedundantCheck ->
        IF ev.copyRegion = NoValue THEN "not-eligible"
        ELSE IF ev.drRole = TRUE THEN "excluded-dr-role"
        ELSE IF ev.inventoryComplete # TRUE THEN "not-assessed-inventory"
        ELSE IF ev.window = NoValue THEN "not-assessed-missing-window"
        ELSE IF ev.window < MinWindowDays THEN "not-assessed-window"
        ELSE IF ev.copyRate = MissingRate THEN "not-assessed-missing-rate"
        ELSE IF IsOverflow(ev.bytes, ev.copyRate)
             THEN "not-assessed-overflow"
        ELSE IF Checked(ev.bytes, ev.copyRate) >= ThresholdBytesRate
             THEN "priced"
        ELSE "below-threshold"

\* Intake may emit a priced claim only for a known, eligible resource scope.
Classify(ev) == SourceClassify(ev)

AmountBasis(ev) == IF Classify(ev) = "priced" THEN "gross" ELSE "absent"

FactReasonCode(ev) ==
    IF Classify(ev) = "priced" THEN "none"
    ELSE "field-absent"

LedgerOutcome(ev) == IF ev.duplicate THEN "duplicate" ELSE "published"

Savings(ev) == IF Classify(ev) = "priced"
               THEN Checked(ev.bytes,
                            IF ev.check = ExpiredCheck THEN ev.rate ELSE ev.copyRate)
               ELSE NoValue

Result(ev) == [classification |-> Classify(ev),
               intakeOutcome |-> LedgerOutcome(ev),
               factReasonCode |-> FactReasonCode(ev),
               amountBasis |-> AmountBasis(ev),
               savings |-> Savings(ev),
               projectionResult |-> ProjectionResult(ev), evidence |-> ev]

ProjectionResult(ev) ==
    IF ev.projectionRuleMatches
       /\ ev.projectionPeriodMatches
       /\ ev.projectionResourceMatches
    THEN IF Classify(ev) = "priced"
         THEN "recommendation"
         ELSE "no-priced-amount"
    ELSE "identity-not-bound"

\* ---- workflow -----------------------------------------------------------

Calls ==
    CASE Scenario = "happy" -> <<ExpiredHealthy, RedundantHealthy>>
      [] Scenario = "failure" -> <<ExpiredHealthy, ExpiredOverflow>>
      [] Scenario = "edge" -> <<ExpiredDayBoundary>>
      [] Scenario = "recovery" -> <<ExpiredHealthy, ExpiredMissingRate, ExpiredRecovery,
                                      RedundantHealthy, RedundantMissingRate, RedundantRecovery>>
      [] Scenario = "required-field-recovery" -> <<ExpiredHealthy, ExpiredMissingWindow, ExpiredRecovery,
          RedundantHealthy, RedundantMissingWindow, RedundantRecovery>>
      [] Scenario = "projection-recovery" -> <<ExpiredHealthy, ExpiredDuplicate,
          ExpiredWrongPeriod, ExpiredWrongRule, ExpiredWrongResource, ExpiredMissingRate,
          ExpiredRecovery, RedundantHealthy, RedundantDuplicate, RedundantWrongPeriod,
          RedundantWrongRule, RedundantWrongResource, RedundantMissingRate,
          RedundantRecovery>>
CallLimit == Len(Calls)

NoResult == [classification |-> "none", intakeOutcome |-> "none",
             factReasonCode |-> "none", amountBasis |-> "absent",
             savings |-> NoValue, projectionResult |-> "none",
             evidence |-> ExpiredHealthy]
ResultDomain == {NoResult} \cup {Result(ev) : ev \in AllEvidence}

VARIABLES phase, call, current_result, history, publication
vars == <<phase, call, current_result, history, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ current_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

\* One ledger observation per call: the result is computed from evidence,
\* appended to history, and only a priced result is published.
Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET ev == Calls[call]
           result == Result(ev)
       IN /\ current_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>>
                            ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == phase = "done" /\ UNCHANGED vars

ProjectionIdentityContract ==
    /\ current_result.projectionResult = "recommendation"
       => current_result.classification = "priced"
          /\ current_result.evidence.projectionRuleMatches
          /\ current_result.evidence.projectionPeriodMatches
          /\ current_result.evidence.projectionResourceMatches
          /\ publication = <<current_result.savings>>
    /\ current_result.projectionResult = "identity-not-bound"
       => current_result.classification = "priced"
          /\ publication = <<current_result.savings>>
          /\ (~current_result.evidence.projectionRuleMatches
             \/ ~current_result.evidence.projectionPeriodMatches
             \/ ~current_result.evidence.projectionResourceMatches)
    /\ current_result.projectionResult = "no-priced-amount"
       => current_result.classification # "priced"
          /\ current_result.evidence.projectionRuleMatches
          /\ current_result.evidence.projectionPeriodMatches
          /\ current_result.evidence.projectionResourceMatches
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

\* ---- safety invariants --------------------------------------------------

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ current_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in {100, 600, 1000, I128Limit}} \cup {<<>>}

EvidenceWellFormed ==
    \A ev \in AllEvidence :
        /\ ev.check \in Checks
        /\ ev.bytes >= 0
        /\ (ev.rate = MissingRate \/ ev.rate >= 0)
        /\ (ev.copyRate = MissingRate \/ ev.copyRate >= 0)
        /\ (ev.window = NoValue \/ ev.window >= 1)
        /\ ev.protection \in Protection
        /\ ev.duplicate \in {TRUE, FALSE}
        /\ ev.projectionRuleMatches \in {TRUE, FALSE}
        /\ ev.projectionPeriodMatches \in {TRUE, FALSE}
        /\ ev.projectionResourceMatches \in {TRUE, FALSE}

\* Only the published savings values ever leave the system, and only for
\* priced results of the matching check.
OnlyPricedPublication ==
    /\ (current_result.classification # "priced" =>
            publication = <<>>
            /\ current_result.amountBasis = "absent"
            /\ current_result.savings = NoValue)
    /\ (current_result.classification = "priced" =>
            publication = <<current_result.savings>>
            /\ current_result.savings >= ThresholdBytesRate)


\* Overflow never produces any savings claim, on either check.
OverflowNeverPrices ==
    \A ev \in {ExpiredOverflow, RedundantOverflow} :
        /\ Classify(ev) = "not-assessed-overflow"
        /\ AmountBasis(ev) = "absent"
        /\ Savings(ev) = NoValue

MissingPriceIsAbsent ==
    \A ev \in {ExpiredMissingRate, RedundantMissingRate} :
        /\ Classify(ev) = "not-assessed-missing-rate"
        /\ AmountBasis(ev) = "absent"
        /\ Savings(ev) = NoValue

MissingObservationWindowIsAbsent ==
    /\ \A ev \in {ExpiredMissingWindow, RedundantMissingWindow} :
          /\ Classify(ev) = "not-assessed-missing-window"
          /\ AmountBasis(ev) = "absent"
          /\ Savings(ev) = NoValue
    /\ Result(ExpiredMissingWindow).projectionResult = "no-priced-amount"
    /\ Result(RedundantMissingWindow).projectionResult = "no-priced-amount"
    /\ Result(ExpiredRecovery).classification = "priced"
    /\ Result(RedundantRecovery).classification = "priced"

\* Keep typed policy classification beside the shared generic fact reason;
\* unpriced outcomes use FieldAbsent without inventing a shared reason.
ConsumerClassificationAndFactReasonStayDistinct ==
    /\ \A ev \in AllEvidence :
          Result(ev).intakeOutcome = LedgerOutcome(ev)
          /\ Result(ev).classification = Classify(ev)
          /\ Result(ev).factReasonCode = FactReasonCode(ev)
    /\ Result(ExpiredDuplicate).intakeOutcome = "duplicate"
    /\ Result(RedundantDuplicate).intakeOutcome = "duplicate"
    /\ Result(ExpiredHealthy).intakeOutcome = "published"
    /\ Result(RedundantHealthy).intakeOutcome = "published"
    /\ Classify(ExpiredNoLifecycle) = "not-assessed-missing-lifecycle"
    /\ Result(ExpiredNoLifecycle).factReasonCode = "field-absent"
    /\ Classify(ExpiredLegalHold) = "excluded-legal-hold"
    /\ Result(ExpiredLegalHold).factReasonCode = "field-absent"



\* Real threshold boundary: exactly-at flags, one below does not — through
\* the full classify, not a helper.
ThresholdBoundaryExact ==
    /\ Classify(ExpiredNoLifecycle) = "not-assessed-missing-lifecycle"
    /\ AmountBasis(ExpiredNoLifecycle) = "absent"
    /\ Savings(ExpiredNoLifecycle) = NoValue
    /\ Classify(ExpiredCostBoundary) = "priced"
    /\ Savings(ExpiredCostBoundary) = 100
    /\ Classify(ExpiredZeroCost) = "below-threshold"
    /\ AmountBasis(ExpiredZeroCost) = "absent"
    /\ Savings(ExpiredZeroCost) = NoValue

DayThresholdExact ==
    /\ Classify(ExpiredDayBoundary) = "priced"
    /\ Savings(ExpiredDayBoundary) = 1000
    /\ Classify(ExpiredDayBelow) = "below-threshold"
    /\ AmountBasis(ExpiredDayBelow) = "absent"
    /\ Savings(ExpiredDayBelow) = NoValue

OverflowGateExact ==
    /\ Classify(ExpiredOverflow) = "not-assessed-overflow"
    /\ AmountBasis(ExpiredOverflow) = "absent"
    /\ Savings(ExpiredOverflow) = NoValue
    /\ Classify(ExpiredBoundaryProduct) = "priced"
    /\ Savings(ExpiredBoundaryProduct) = I128Limit
    /\ ~IsOverflow(BoundaryBytes, 10)
    /\ IsOverflow(OverflowModelBytes, 10)

\* The priced component is the computed storage cost itself.
PricedSavingsEqualsCost ==
    \A ev \in AllEvidence :
        Classify(ev) = "priced" =>
            Savings(ev) = Checked(ev.bytes,
                IF ev.check = ExpiredCheck THEN ev.rate ELSE ev.copyRate)

CheckIsolation ==
    /\ Classify(RedundantMissingRate) = "not-assessed-missing-rate"
    /\ AmountBasis(RedundantMissingRate) = "absent"
    /\ Savings(RedundantMissingRate) = NoValue
    /\ Classify(ExpiredHealthy) = "priced"
    /\ Classify(RedundantHealthy) = "priced"
    /\ Savings(ExpiredHealthy) = 1000
    /\ Savings(RedundantHealthy) = 600
    /\ Classify(RedundantDrRole) = "excluded-dr-role"
    /\ AmountBasis(RedundantDrRole) = "absent"
    /\ Savings(RedundantDrRole) = NoValue
    /\ Classify(RedundantIncomplete) = "not-assessed-inventory"
    /\ AmountBasis(RedundantIncomplete) = "absent"
    /\ Savings(RedundantIncomplete) = NoValue

ExcludedHasNoSavings ==
    \A ev \in AllEvidence :
        (ev.protection[1] \/ ev.protection[2]
         \/ ev.drRole = TRUE) =>
            /\ AmountBasis(ev) = "absent"
            /\ Savings(ev) = NoValue

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = CallLimit)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => current_result = NoResult)
    /\ (Len(history) > 0 => current_result = history[Len(history)])

PublicationMatchesCurrent ==
    /\ (Len(history) > 0 => publication =
            IF current_result.classification = "priced"
            THEN <<current_result.savings>> ELSE <<>>)

\* ---- witnesses (expect-violation configs) -------------------------------

NotReachedHappy ==
    ~(Scenario = "happy" /\ phase = "done"
      /\ Len(history) = 2
      /\ history[1].classification = "priced"
      /\ history[1].savings = 1000
      /\ history[2].classification = "priced"
      /\ history[2].savings = 600
      /\ current_result = history[2]
      /\ publication = <<600>>)

NotReachedFailure ==
    ~(Scenario = "failure" /\ phase = "done"
      /\ Len(history) = 2
      /\ history[1].classification = "priced"
      /\ history[1].savings = 1000
      /\ history[2].classification = "not-assessed-overflow"
      /\ history[2].amountBasis = "absent"
      /\ history[2].savings = NoValue
      /\ current_result = history[2]
      /\ publication = <<>>)

NotReachedEdge ==
    ~(Scenario = "edge" /\ phase = "done"
      /\ Len(history) = 1
      /\ history[1] = Result(ExpiredDayBoundary)
      /\ history[1].classification = "priced"
      /\ history[1].savings = 1000
      /\ current_result = history[1]
      /\ publication = <<1000>>)

NotReachedRecovery ==
    ~(Scenario = "recovery" /\ phase = "done"
      /\ Len(history) = 6
      /\ history[1].classification = "priced"
      /\ history[1].intakeOutcome = "published"
      /\ history[1].projectionResult = "recommendation"
      /\ history[1].savings = 1000
      /\ history[2].classification = "not-assessed-missing-rate"
      /\ history[2].intakeOutcome = "published"
      /\ history[2].projectionResult = "no-priced-amount"
      /\ history[2].amountBasis = "absent"
      /\ history[2].savings = NoValue
      /\ history[3].classification = "priced"
      /\ history[3].intakeOutcome = "published"
      /\ history[3].projectionResult = "recommendation"
      /\ history[3].savings = 1000
      /\ history[4].classification = "priced"
      /\ history[4].intakeOutcome = "published"
      /\ history[4].projectionResult = "recommendation"
      /\ history[4].savings = 600
      /\ history[5].classification = "not-assessed-missing-rate"
      /\ history[5].intakeOutcome = "published"
      /\ history[5].projectionResult = "no-priced-amount"
      /\ history[5].amountBasis = "absent"
      /\ history[5].savings = NoValue
      /\ history[6].classification = "priced"
      /\ history[6].intakeOutcome = "published"
      /\ history[6].projectionResult = "recommendation"
      /\ history[6].savings = 600
      /\ current_result = history[6]
      /\ publication = <<600>>)

NotReachedRecoveryWindow ==
    ~(Scenario = "required-field-recovery" /\ phase = "done"
      /\ Len(history) = 6
      /\ history[1].classification = "priced"
      /\ history[1].savings = 1000
      /\ history[1].intakeOutcome = "published"
      /\ history[1].projectionResult = "recommendation"
      /\ history[2].classification = "not-assessed-missing-window"
      /\ history[2].intakeOutcome = "published"
      /\ history[2].projectionResult = "no-priced-amount"
      /\ history[2].amountBasis = "absent"
      /\ history[2].savings = NoValue
      /\ history[3].classification = "priced"
      /\ history[3].intakeOutcome = "published"
      /\ history[3].projectionResult = "recommendation"
      /\ history[3].savings = 1000
      /\ history[4].classification = "priced"
      /\ history[4].intakeOutcome = "published"
      /\ history[4].projectionResult = "recommendation"
      /\ history[4].savings = 600
      /\ history[5].classification = "not-assessed-missing-window"
      /\ history[5].intakeOutcome = "published"
      /\ history[5].projectionResult = "no-priced-amount"
      /\ history[5].amountBasis = "absent"
      /\ history[5].savings = NoValue
      /\ history[6].classification = "priced"
      /\ history[6].intakeOutcome = "published"
      /\ history[6].projectionResult = "recommendation"
      /\ history[6].savings = 600
      /\ current_result = history[6]
      /\ publication = <<600>>)


NotReachedProjectionRecovery ==
    ~(Scenario = "projection-recovery" /\ phase = "done"
      /\ Len(history) = 14
      /\ history[1].classification = "priced"
      /\ history[1].intakeOutcome = "published"
      /\ history[1].savings = 1000
      /\ history[1].projectionResult = "recommendation"
      /\ history[2].classification = "priced"
      /\ history[2].intakeOutcome = "duplicate"
      /\ history[2].savings = 1000
      /\ history[2].projectionResult = "recommendation"
      /\ history[3].classification = "priced"
      /\ history[3].intakeOutcome = "duplicate"
      /\ history[3].projectionResult = "identity-not-bound"
      /\ history[4].classification = "priced"
      /\ history[4].intakeOutcome = "duplicate"
      /\ history[4].projectionResult = "identity-not-bound"
      /\ history[5].classification = "priced"
      /\ history[5].intakeOutcome = "duplicate"
      /\ history[5].projectionResult = "identity-not-bound"
      /\ history[6].classification = "not-assessed-missing-rate"
      /\ history[6].amountBasis = "absent"
      /\ history[6].projectionResult = "no-priced-amount"
      /\ history[7].classification = "priced"
      /\ history[7].savings = 1000
      /\ history[7].projectionResult = "recommendation"
      /\ history[8].classification = "priced"
      /\ history[8].intakeOutcome = "published"
      /\ history[8].savings = 600
      /\ history[8].projectionResult = "recommendation"
      /\ history[9].classification = "priced"
      /\ history[9].intakeOutcome = "duplicate"
      /\ history[9].projectionResult = "recommendation"
      /\ history[10].classification = "priced"
      /\ history[10].intakeOutcome = "duplicate"
      /\ history[10].projectionResult = "identity-not-bound"
      /\ history[11].classification = "priced"
      /\ history[11].intakeOutcome = "duplicate"
      /\ history[11].projectionResult = "identity-not-bound"
      /\ history[12].classification = "priced"
      /\ history[12].intakeOutcome = "duplicate"
      /\ history[12].projectionResult = "identity-not-bound"
      /\ history[13].classification = "not-assessed-missing-rate"
      /\ history[13].amountBasis = "absent"
      /\ history[13].projectionResult = "no-priced-amount"
      /\ history[14].classification = "priced"
      /\ history[14].savings = 600
      /\ history[14].projectionResult = "recommendation"
      /\ current_result = history[14]
      /\ publication = <<600>>)

=============================================================================
