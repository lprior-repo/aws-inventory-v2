---- MODULE AssessmentWml02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "adverse", "boundary"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwml02"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"bedrock-provisioned-throughput", "inactive-notebook"}
Kinds == {"bedrock-throughput", "notebook", "other"}
Classifications == {"candidate", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1
SpendDomain == {Missing, 0, 99, 100, 101, 12340, 50000}
QuantityDomain == SpendDomain \union {1, 10, 12340}
UsageDomain == {Missing, 0, 1, 42}
LookbackDomain == {Missing, 0, 743, 744}
Threshold == 100
PeriodDomain == {202601, 202602, 202603, 202604}
RateDomain == SpendDomain \union {1, 7, 10, 12340}
SourceRowDomain == {Missing, 0, 1}
NumeratorScale == 1
NumeratorLimit == 50000

Base(check, kind, spend, usage, lookback, guard) ==
    [check |-> check, kind |-> kind,
     deployed_resource_digest |-> 7,
     usage_deployed_resource_digest |-> 7,
     finding_deployed_resource_digest |-> 7,
     committed_spend_usd_micros |-> spend,
     observed_usage_events |-> usage,
     usage_lookback_hours |-> lookback,
     usage_window_start |-> 1, usage_window_end |-> 745,
     spend_window_start |-> 1, spend_window_end |-> 745,
     lookback_hours |-> lookback,
     threshold |-> Threshold,
     retention_guard |-> guard,
     subject |-> "ml-0abc1234", evidence |-> check, period |-> 202601,
     source |-> "cur://ml",
     quantity |-> spend,
     monthly_deployed_resource_digest |-> 7,
     monthly_period_year |-> 2026, monthly_period_month |-> 1,
     monthly_range_start |-> [year |-> 2026, month |-> 1, day |-> 1,
                              hour |-> 0, minute |-> 0, second |-> 0],
     monthly_range_end |-> [year |-> 2026, month |-> 2, day |-> 1,
                            hour |-> 0, minute |-> 0, second |-> 0],
     monthly_usage_rate_usd_micros |-> 10,
     monthly_quantity |-> spend,
     monthly_source_checksum |-> 7, monthly_source_row_number |-> 1,
     finding_rule |-> check, finding_subject |-> "ml-0abc1234",
     finding_source |-> "cur://ml", finding_period |-> 202601,
     finding_evidence |-> check, finding_quantity |-> spend]

Bedrock == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                50000, 0, 744, FALSE)
BedrockAtThreshold == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                           100, 0, 744, FALSE)
Notebook == Base("inactive-notebook", "notebook",
                 12340, 0, 744, FALSE)
NoSpend == Base("inactive-notebook", "notebook",
                Missing, 0, 744, FALSE)
NoUsageObs == Base("inactive-notebook", "notebook",
                   12340, Missing, 744, FALSE)
BedrockNoUsageObs == [Bedrock EXCEPT !.observed_usage_events = Missing]
BedrockNoMonthly == [Bedrock EXCEPT !.monthly_quantity = Missing,
                      !.monthly_source_row_number = Missing]
NoLookback == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                   50000, 0, Missing, FALSE)
ZeroLookback == Base("inactive-notebook", "notebook",
                     12340, 0, 0, FALSE)
NoIdentity == [Bedrock EXCEPT !.deployed_resource_digest = Missing]
NoUsageIdentity == [Notebook EXCEPT !.usage_deployed_resource_digest = Missing]
MismatchedUsageDigest == [Notebook EXCEPT !.usage_deployed_resource_digest = 8]
MismatchedUsagePeriod == [Bedrock EXCEPT !.usage_lookback_hours = 743]
MismatchedUsageWindow == [Notebook EXCEPT !.usage_window_start = 2,
                          !.usage_window_end = 746]
NoUsageWindow == [Notebook EXCEPT !.usage_window_end = Missing]
Guarded == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                50000, 0, 744, TRUE)
ActiveBedrock == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                      50000, 1, 744, FALSE)
ActiveNotebook == Base("inactive-notebook", "notebook",
                       12340, 42, 744, FALSE)
WrongKind == Base("bedrock-provisioned-throughput", "other",
                  50000, 0, 744, FALSE)
CrossKind == [Notebook EXCEPT !.check = "bedrock-provisioned-throughput"]
AdverseNotebook == [NoUsageObs EXCEPT !.period = 202602, !.finding_period = 202602,
                    !.evidence = "notebook-adverse", !.finding_evidence = "notebook-adverse",
                    !.monthly_period_month = 2,
                    !.monthly_range_start = [year |-> 2026, month |-> 2, day |-> 1,
                                             hour |-> 0, minute |-> 0, second |-> 0],
                    !.monthly_range_end = [year |-> 2026, month |-> 3, day |-> 1,
                                           hour |-> 0, minute |-> 0, second |-> 0]]
MismatchedDigestNotebook == [Notebook EXCEPT !.deployed_resource_digest = 8,
                             !.usage_deployed_resource_digest = 8,
                             !.period = 202602, !.finding_period = 202602,
                             !.evidence = "notebook-digest-mismatch",
                             !.finding_evidence = "notebook-digest-mismatch",
                             !.monthly_period_month = 2,
                             !.monthly_range_start = [year |-> 2026, month |-> 2, day |-> 1,
                                                      hour |-> 0, minute |-> 0, second |-> 0],
                             !.monthly_range_end = [year |-> 2026, month |-> 3, day |-> 1,
                                                    hour |-> 0, minute |-> 0, second |-> 0]]
NoMonthlyNotebook == [Notebook EXCEPT !.monthly_quantity = Missing,
                      !.monthly_source_row_number = Missing]
WrongMonthlySubjectNotebook == [Notebook EXCEPT !.monthly_deployed_resource_digest = 8]
BadMonthlyRangeNotebook == [Notebook EXCEPT !.monthly_range_end =
    [year |-> 2026, month |-> 1, day |-> 1, hour |-> 0, minute |-> 0, second |-> 0]]
ZeroMonthlyRateNotebook == [Notebook EXCEPT !.monthly_usage_rate_usd_micros = 0]
RecoveredNotebook == [Notebook EXCEPT !.period = 202603, !.finding_period = 202603,
                      !.evidence = "notebook-recovered", !.finding_evidence = "notebook-recovered",
                      !.monthly_period_month = 3,
                      !.monthly_range_start = [year |-> 2026, month |-> 3, day |-> 1,
                                               hour |-> 0, minute |-> 0, second |-> 0],
                      !.monthly_range_end = [year |-> 2026, month |-> 4, day |-> 1,
                                             hour |-> 0, minute |-> 0, second |-> 0],
                      !.monthly_quantity = 12340, !.monthly_usage_rate_usd_micros = 12340]
NonIntegralRateNotebook == [RecoveredNotebook EXCEPT !.monthly_usage_rate_usd_micros = 7]
ForgedRecovery == [RecoveredNotebook EXCEPT !.quantity = 1]
RepeatAdverse == [AdverseNotebook EXCEPT !.period = 202604, !.finding_period = 202604,
                  !.evidence = "notebook-repeat", !.finding_evidence = "notebook-repeat",
                  !.monthly_period_month = 4,
                  !.monthly_range_start = [year |-> 2026, month |-> 4, day |-> 1,
                                           hour |-> 0, minute |-> 0, second |-> 0],
                  !.monthly_range_end = [year |-> 2026, month |-> 5, day |-> 1,
                                         hour |-> 0, minute |-> 0, second |-> 0]]
BedrockBelowThreshold == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                              99, 0, 744, FALSE)
ZeroDeltaWithValidUsage == Base("inactive-notebook", "notebook",
                                0, 0, 744, FALSE)

AllInputs == {Bedrock, BedrockAtThreshold, BedrockBelowThreshold, Notebook, NoSpend,
              NoUsageObs, NoLookback, ZeroLookback, NoIdentity, Guarded, ActiveBedrock,
               ActiveNotebook, WrongKind, CrossKind, AdverseNotebook, MismatchedDigestNotebook,
              NoUsageIdentity, NoUsageWindow,
               MismatchedUsageDigest, MismatchedUsagePeriod, MismatchedUsageWindow,
              NoMonthlyNotebook, WrongMonthlySubjectNotebook, BadMonthlyRangeNotebook,
              ZeroMonthlyRateNotebook, RecoveredNotebook, NonIntegralRateNotebook,
              ForgedRecovery, RepeatAdverse,
              BedrockNoUsageObs, BedrockNoMonthly, ZeroDeltaWithValidUsage}
Calls == CASE Scenario = "happy" -> <<Bedrock, Notebook>>
         [] Scenario = "failure" ->
             <<Bedrock, MismatchedUsageDigest, NoUsageObs, NoSpend, NoLookback, ZeroLookback, NoIdentity,
               ActiveNotebook, Notebook, Notebook, MismatchedUsageWindow, NoUsageWindow>>
         [] Scenario = "edge" -> <<BedrockAtThreshold>>
         [] Scenario = "adverse" ->
             <<Notebook, MismatchedDigestNotebook, RecoveredNotebook, AdverseNotebook,
               ForgedRecovery, RepeatAdverse, WrongMonthlySubjectNotebook,
               BadMonthlyRangeNotebook, ZeroMonthlyRateNotebook, NoMonthlyNotebook,
               Bedrock, BedrockNoUsageObs, BedrockNoMonthly, Bedrock>>
         [] Scenario = "boundary" -> <<BedrockAtThreshold, BedrockBelowThreshold>>
CallLimit == Len(Calls)

CheckKind(check) ==
    IF check = "bedrock-provisioned-throughput"
    THEN "bedrock-throughput" ELSE "notebook"

Eligible(input) == input.kind = CheckKind(input.check)

ObservationWindowsValid(input) ==
    IF input.usage_window_start = Missing
       \/ input.usage_window_end = Missing
       \/ input.spend_window_start = Missing
       \/ input.spend_window_end = Missing
    THEN FALSE
    ELSE
        /\ input.spend_window_end > input.spend_window_start
        /\ input.usage_window_end > input.usage_window_start
        /\ input.spend_window_end - input.spend_window_start = input.lookback_hours
        /\ input.usage_window_end - input.usage_window_start = input.usage_lookback_hours

RequiredPresent(input) ==
    /\ input.deployed_resource_digest >= 0
    /\ input.committed_spend_usd_micros >= 0
    /\ input.observed_usage_events = 0
    /\ input.usage_deployed_resource_digest = input.deployed_resource_digest
    /\ input.usage_lookback_hours = input.lookback_hours
    /\ input.usage_window_start = input.spend_window_start
    /\ input.usage_window_end = input.spend_window_end
    /\ ObservationWindowsValid(input)
    /\ input.lookback_hours > 0
    /\ ~input.retention_guard

Delta(input) == input.committed_spend_usd_micros

Classify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF input.deployed_resource_digest < 0 THEN "not-assessed"
    ELSE IF input.committed_spend_usd_micros < 0
         \/ input.observed_usage_events < 0
         \/ input.lookback_hours = 0 THEN "not-assessed"
    ELSE IF input.retention_guard THEN "not-assessed"
    ELSE IF input.committed_spend_usd_micros = Missing THEN "not-assessed"
    ELSE IF input.lookback_hours = Missing THEN "not-assessed"
    ELSE IF input.observed_usage_events = Missing THEN "not-assessed"
    ELSE IF ~ObservationWindowsValid(input) THEN "not-assessed"
    ELSE IF input.usage_deployed_resource_digest # input.deployed_resource_digest
         \/ input.usage_lookback_hours # input.lookback_hours
         \/ input.usage_window_start # input.spend_window_start
         \/ input.usage_window_end # input.spend_window_end THEN "not-assessed"
     ELSE IF input.observed_usage_events > 0 THEN "not-eligible"
    ELSE IF Delta(input) > 0 /\ Delta(input) >= input.threshold
         THEN "candidate" ELSE "below-threshold"

Savings(input) == 0
MonthlyBoundaryValid(boundary) ==
    /\ boundary.year \in 1..9999
    /\ boundary.month \in 1..12
    /\ boundary.day = 1
    /\ boundary.hour = 0
    /\ boundary.minute = 0
    /\ boundary.second = 0

MonthlyRangeValid(input) ==
    /\ MonthlyBoundaryValid(input.monthly_range_start)
    /\ MonthlyBoundaryValid(input.monthly_range_end)
    /\ input.monthly_range_start.year = input.monthly_period_year
    /\ input.monthly_range_start.month = input.monthly_period_month
    /\ IF input.monthly_range_start.month < 12
       THEN /\ input.monthly_range_end.year = input.monthly_range_start.year
            /\ input.monthly_range_end.month = input.monthly_range_start.month + 1
       ELSE /\ input.monthly_range_start.year < 9999
            /\ input.monthly_range_end.year = input.monthly_range_start.year + 1
            /\ input.monthly_range_end.month = 1

BoundaryType(boundary) ==
    /\ boundary.year = 2026
    /\ boundary.month \in 1..12
    /\ boundary.day = 1
    /\ boundary.hour = 0
    /\ boundary.minute = 0
    /\ boundary.second = 0

Bound(input) ==
    /\ input.check = input.finding_rule
    /\ input.subject = input.finding_subject
    /\ input.source = input.finding_source
    /\ input.period = input.finding_period
    /\ input.period = input.monthly_period_year * 100 + input.monthly_period_month
    /\ input.evidence = input.finding_evidence
    /\ input.quantity = input.finding_quantity
    /\ input.quantity = input.committed_spend_usd_micros
    /\ input.deployed_resource_digest = input.finding_deployed_resource_digest
    /\ input.deployed_resource_digest >= 0
    /\ input.monthly_deployed_resource_digest = input.deployed_resource_digest
    /\ input.usage_deployed_resource_digest = input.deployed_resource_digest
    /\ input.usage_lookback_hours = input.lookback_hours
    /\ input.usage_window_start = input.spend_window_start
    /\ input.usage_window_end = input.spend_window_end
    /\ ObservationWindowsValid(input)
    /\ MonthlyRangeValid(input)
    /\ input.monthly_usage_rate_usd_micros > 0
    /\ input.monthly_quantity > 0
    /\ input.monthly_source_row_number > 0
DeltaEstablished(input) ==
    input.committed_spend_usd_micros >= 0
    /\ input.observed_usage_events >= 0

MonthlyRateConstructible(input) ==
    LET quantity == input.monthly_quantity
        rate == input.monthly_usage_rate_usd_micros
    IN
        IF quantity <= 0 \/ rate <= 0 \/ quantity > NumeratorLimit
        THEN FALSE
        ELSE
            /\ (quantity * NumeratorScale) % rate = 0
            /\ rate * ((quantity * NumeratorScale) \div rate) = quantity * NumeratorScale

MonthlyRowAvailable(input) ==
    /\ Classify(input) = "candidate"
    /\ DeltaEstablished(input)
    /\ Bound(input)
    /\ MonthlyRateConstructible(input)
Publishable(input) == FALSE
ConsumerSavings(input) == 0
ConsumerOutput(input) ==
    IF MonthlyRowAvailable(input) THEN <<Missing, "USD", "monthly", "unknown">> ELSE <<>>
PublicationFor(input) == ConsumerOutput(input)
Result(input) == [classification |-> Classify(input), savings |-> Savings(input), input |-> input]
NoResult == Result(WrongKind)
ConsumerResult(input) == IF MonthlyRowAvailable(input) THEN Result(input) ELSE NoResult
ResultDomain == {NoResult} \union {Result(i) : i \in AllInputs}
PublicationDomain == {<<>>} \union {PublicationFor(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication, publication_history
vars == <<phase, call, public_result, consumer_result, history, publication, publication_history>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ publication_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
        IN /\ public_result' = result
           /\ consumer_result' = ConsumerResult(Calls[call])
            /\ history' = Append(history, result)
            /\ publication' = PublicationFor(result.input)
            /\ publication_history' = Append(publication_history, PublicationFor(result.input))
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ publication \in PublicationDomain
    /\ publication_history \in Seq(PublicationDomain)
    /\ Len(history) <= CallLimit
    /\ Len(publication_history) <= CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.committed_spend_usd_micros \in SpendDomain
        /\ input.committed_spend_usd_micros = 0
            => input.monthly_quantity = 0
        /\ input.observed_usage_events \in UsageDomain
        /\ input.usage_deployed_resource_digest \in {Missing, 7, 8}
        /\ input.usage_lookback_hours \in LookbackDomain
        /\ input.usage_window_start \in {Missing} \union 1..745
        /\ input.usage_window_end \in {Missing} \union 1..746
        /\ input.spend_window_start \in {Missing} \union 1..745
        /\ input.spend_window_end \in {Missing} \union 1..746
        /\ input.lookback_hours \in LookbackDomain
        /\ input.retention_guard \in BOOLEAN
        /\ input.deployed_resource_digest \in {Missing, 7, 8}
        /\ input.finding_deployed_resource_digest \in {Missing, 7, 8}
        /\ input.monthly_deployed_resource_digest \in {Missing, 7, 8}
        /\ input.monthly_period_year = 2026
        /\ input.monthly_period_month \in 1..12
        /\ BoundaryType(input.monthly_range_start)
        /\ BoundaryType(input.monthly_range_end)
        /\ input.monthly_usage_rate_usd_micros \in RateDomain
        /\ input.monthly_quantity \in QuantityDomain
        /\ input.monthly_source_checksum = 7
        /\ input.monthly_source_row_number \in SourceRowDomain
        /\ input.threshold = Threshold
        /\ input.subject = "ml-0abc1234"
        /\ input.period \in PeriodDomain
        /\ input.finding_period \in PeriodDomain
        /\ input.quantity \in QuantityDomain
        /\ input.finding_quantity \in SpendDomain
        /\ input.finding_rule \in Checks
        /\ input.source = "cur://ml"
        /\ input.finding_source = "cur://ml"

EvidenceTypes ==
    /\ Bedrock.check # Notebook.check
    /\ Bedrock.evidence # Notebook.evidence
    /\ Bedrock.kind = "bedrock-throughput"
    /\ Notebook.kind = "notebook"
    /\ NoUsageObs.observed_usage_events = Missing
    /\ NoSpend.committed_spend_usd_micros = Missing
    /\ NoLookback.lookback_hours = Missing
    /\ ZeroLookback.lookback_hours = 0
    /\ NoIdentity.deployed_resource_digest = Missing
    /\ Classify(NoUsageIdentity) = "not-assessed"
    /\ Classify(MismatchedUsageDigest) = "not-assessed"
    /\ Classify(MismatchedUsagePeriod) = "not-assessed"
    /\ Classify(MismatchedUsageWindow) = "not-assessed"
    /\ Classify(NoUsageWindow) = "not-assessed"
    /\ Classify(MismatchedDigestNotebook) = "candidate"
    /\ Guarded.retention_guard
    /\ ActiveBedrock.observed_usage_events = 1
    /\ ActiveNotebook.observed_usage_events = 42
    /\ WrongKind.kind = "other"
    /\ CrossKind.check # CheckKind(CrossKind.check)
    /\ Bound(Bedrock) /\ Bound(Notebook)
    /\ ~Bound(NoIdentity) /\ ~Bound(CrossKind) /\ ~Bound(ForgedRecovery)
    /\ MismatchedDigestNotebook.deployed_resource_digest = 8
    /\ MismatchedDigestNotebook.finding_deployed_resource_digest = 7
    /\ Classify(MismatchedDigestNotebook) = "candidate"
    /\ ~Bound(MismatchedDigestNotebook)
    /\ ConsumerSavings(MismatchedDigestNotebook) = 0
    /\ ~Publishable(RecoveredNotebook)
    /\ MonthlyRowAvailable(RecoveredNotebook)
    /\ MonthlyRateConstructible(RecoveredNotebook)
    /\ ~MonthlyRateConstructible(NonIntegralRateNotebook)
    /\ ~MonthlyRowAvailable(NonIntegralRateNotebook)
    /\ ConsumerResult(NonIntegralRateNotebook) = NoResult
    /\ ConsumerSavings(NonIntegralRateNotebook) = 0
    /\ ConsumerResult(RecoveredNotebook) = Result(RecoveredNotebook)
    /\ ConsumerOutput(RecoveredNotebook) = <<Missing, "USD", "monthly", "unknown">>
    /\ ConsumerSavings(RecoveredNotebook) = 0
    /\ ~Publishable(NoMonthlyNotebook)
    /\ ~MonthlyRowAvailable(NoMonthlyNotebook)
    /\ ConsumerSavings(NoMonthlyNotebook) = 0
    /\ ~Publishable(WrongMonthlySubjectNotebook)
    /\ ConsumerSavings(WrongMonthlySubjectNotebook) = 0
    /\ ~Publishable(BadMonthlyRangeNotebook)
    /\ ConsumerSavings(BadMonthlyRangeNotebook) = 0
    /\ ~Publishable(ZeroMonthlyRateNotebook)
    /\ ConsumerSavings(ZeroMonthlyRateNotebook) = 0
    /\ ConsumerSavings(ForgedRecovery) = 0
    /\ ~MonthlyRowAvailable(ForgedRecovery)
    /\ ConsumerResult(ForgedRecovery) = NoResult

EligibilityIsolatesCheck ==
    /\ Classify(Bedrock) = "candidate"
    /\ Classify(Notebook) = "candidate"
    /\ Classify(WrongKind) = "not-eligible"
    /\ Classify(ActiveBedrock) = "not-eligible"
    /\ Classify(ActiveNotebook) = "not-eligible"
    /\ Bedrock.check # Notebook.check

ThresholdEitherSide ==
    /\ Classify(ZeroDeltaWithValidUsage) = "below-threshold"
    /\ RequiredPresent(ZeroDeltaWithValidUsage)
    /\ ZeroDeltaWithValidUsage.monthly_quantity = 0
    /\ ~MonthlyRowAvailable(ZeroDeltaWithValidUsage)
    /\ Classify(BedrockAtThreshold) = "candidate"
    /\ Delta(BedrockAtThreshold) = Threshold
    /\ \A input \in AllInputs:
        (Classify(input) = "candidate" <=>
            (Eligible(input) /\ RequiredPresent(input)
             /\ Delta(input) > 0 /\ Delta(input) >= input.threshold))
        /\ (Classify(input) = "below-threshold" <=>
            (Eligible(input) /\ RequiredPresent(input)
             /\ (Delta(input) <= 0 \/ Delta(input) < input.threshold)))

NotAssessedHasNoSavings ==
    /\ Classify(NoSpend) = "not-assessed"
    /\ Classify(NoUsageObs) = "not-assessed"
    /\ Classify(NoLookback) = "not-assessed"
    /\ Classify(ZeroLookback) = "not-assessed"
    /\ Classify(NoIdentity) = "not-assessed"
    /\ Classify(Guarded) = "not-assessed"
    /\ \A input \in AllInputs: Classify(input) = "not-assessed" => Savings(input) = 0

CandidatesDoNotClaimSavings ==
    \A input \in AllInputs: Classify(input) = "candidate" => Savings(input) = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history): history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 => consumer_result = ConsumerResult(Calls[Len(history)]))

PublicationHistoryMatchesCalls ==
    /\ Len(publication_history) = Len(history)
    /\ \A i \in 1..Len(history):
        publication_history[i] = PublicationFor(Calls[i])
    /\ (Len(history) = 0 => publication = <<>>)
    /\ (Len(history) > 0 => publication = publication_history[Len(history)])

NoUnverifiedPublication ==
    /\ publication \in {<<>>, <<Missing, "USD", "monthly", "unknown">>}
    /\ \A i \in 1..Len(publication_history):
        publication_history[i] = <<>> \/ publication_history[i] = <<Missing, "USD", "monthly", "unknown">>
    /\ \A input \in AllInputs:
        /\ ConsumerSavings(input) = 0
        /\ (MonthlyRowAvailable(input) =>
            ConsumerOutput(input) = <<Missing, "USD", "monthly", "unknown">>)
        /\ (~MonthlyRowAvailable(input) => ConsumerOutput(input) = <<>>)
        /\ (Classify(input) = "not-assessed" => Savings(input) = 0)

CandidateHasNoEstimatedSavings ==
    \A input \in AllInputs:
        Classify(input) = "candidate" => Savings(input) = 0

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(Bedrock)
    /\ history[2] = Result(Notebook)
    /\ history[1].classification = "candidate" /\ history[1].savings = 0
    /\ history[2].classification = "candidate" /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = Result(Notebook)
    /\ publication_history[1] = PublicationFor(Bedrock)
    /\ publication_history[2] = PublicationFor(Notebook)
    /\ publication = publication_history[2]

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 12
    /\ history[1] = Result(Bedrock)
    /\ history[1].classification = "candidate"
    /\ history[2] = Result(MismatchedUsageDigest)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(NoUsageObs)
    /\ history[3].classification = "not-assessed"
    /\ history[4] = Result(NoSpend)
    /\ history[4].classification = "not-assessed"
    /\ history[5] = Result(NoLookback)
    /\ history[5].classification = "not-assessed"
    /\ history[6] = Result(ZeroLookback)
    /\ history[6].classification = "not-assessed"
    /\ history[7] = Result(NoIdentity)
    /\ history[7].classification = "not-assessed"
    /\ history[8] = Result(ActiveNotebook)
    /\ history[8].classification = "not-eligible"
    /\ history[9] = Result(Notebook)
    /\ history[9].classification = "candidate"
    /\ history[10] = history[9]
    /\ history[11] = Result(MismatchedUsageWindow)
    /\ history[11].classification = "not-assessed"
    /\ history[11].savings = 0
    /\ publication_history[9] = PublicationFor(Notebook)
    /\ publication_history[10] = PublicationFor(Notebook)
    /\ publication_history[11] = <<>>
    /\ history[12] = Result(NoUsageWindow)
    /\ history[12].classification = "not-assessed"
    /\ history[12].savings = 0
    /\ public_result = history[12]
    /\ consumer_result = NoResult
    /\ publication_history[12] = <<>>
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(BedrockAtThreshold)
    /\ history[1].classification = "candidate"
    /\ history[1].savings = 0
    /\ Delta(BedrockAtThreshold) = Threshold
    /\ public_result = history[1]
    /\ consumer_result = Result(BedrockAtThreshold)
    /\ publication_history[1] = PublicationFor(BedrockAtThreshold)
    /\ publication = PublicationFor(BedrockAtThreshold)

AdverseWitness ==
    /\ Scenario = "adverse"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 14
    /\ history[11] = Result(Bedrock)
    /\ history[11].classification = "candidate"
    /\ ~Publishable(Bedrock)
    /\ MonthlyRowAvailable(Bedrock)
    /\ ConsumerOutput(Bedrock) = <<Missing, "USD", "monthly", "unknown">>
    /\ publication_history[11] = PublicationFor(Bedrock)
    /\ publication_history[12] = <<>>
    /\ publication_history[13] = <<>>
    /\ history[12].classification = "not-assessed"
    /\ history[12].savings = 0
    /\ ConsumerResult(BedrockNoUsageObs) = NoResult
    /\ history[13] = Result(BedrockNoMonthly)
    /\ history[13].classification = "candidate"
    /\ ~Publishable(BedrockNoMonthly)
    /\ ConsumerResult(BedrockNoMonthly) = NoResult
    /\ history[14] = Result(Bedrock)
    /\ history[14].classification = "candidate"
    /\ ConsumerResult(Bedrock) = Result(Bedrock)
    /\ ConsumerOutput(Bedrock) = <<Missing, "USD", "monthly", "unknown">>
    /\ public_result = history[14]
    /\ consumer_result = Result(Bedrock)
    /\ publication_history[1] = PublicationFor(Notebook)
    /\ publication_history[2] = <<>>
    /\ publication_history[3] = PublicationFor(RecoveredNotebook)
    /\ \A i \in 4..10: publication_history[i] = <<>>
    /\ publication_history[11] = PublicationFor(Bedrock)
    /\ publication_history[12] = <<>>
    /\ publication_history[13] = <<>>
    /\ publication_history[14] = PublicationFor(Bedrock)
    /\ publication = PublicationFor(Bedrock)
    /\ history[1] = Result(Notebook)
    /\ history[1].classification = "candidate"
    /\ publication_history[1] = PublicationFor(Notebook)
    /\ history[2] = Result(MismatchedDigestNotebook)
    /\ history[2].classification = "candidate"
    /\ history[2].savings = 0
    /\ ~Bound(MismatchedDigestNotebook)
    /\ ConsumerResult(MismatchedDigestNotebook) = NoResult
    /\ ConsumerSavings(MismatchedDigestNotebook) = 0
    /\ history[3] = Result(RecoveredNotebook)
    /\ history[3].classification = "candidate"
    /\ ~Publishable(RecoveredNotebook)
    /\ MonthlyRowAvailable(RecoveredNotebook)
    /\ MonthlyRateConstructible(RecoveredNotebook)
    /\ ~MonthlyRateConstructible(NonIntegralRateNotebook)
    /\ ~MonthlyRowAvailable(NonIntegralRateNotebook)
    /\ ConsumerResult(NonIntegralRateNotebook) = NoResult
    /\ ConsumerSavings(NonIntegralRateNotebook) = 0
    /\ ConsumerResult(RecoveredNotebook) = Result(RecoveredNotebook)
    /\ ConsumerOutput(RecoveredNotebook) = <<Missing, "USD", "monthly", "unknown">>
    /\ ConsumerSavings(RecoveredNotebook) = 0
    /\ history[4] = Result(AdverseNotebook)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = Result(ForgedRecovery)
    /\ history[5].classification = "candidate"
    /\ ~Bound(ForgedRecovery)
    /\ ConsumerResult(ForgedRecovery) = NoResult
    /\ ConsumerSavings(ForgedRecovery) = 0
    /\ \A i \in 1..CallLimit:
        publication_history[i] =
            IF i \in {1, 3, 11, 14} THEN PublicationFor(Calls[i]) ELSE <<>>
    /\ Classify(BedrockNoUsageObs) = "not-assessed"
    /\ ConsumerResult(BedrockNoUsageObs) = NoResult
    /\ ConsumerSavings(BedrockNoUsageObs) = 0
    /\ history[6] = Result(RepeatAdverse)
    /\ history[6].classification = "not-assessed"
    /\ history[7] = Result(WrongMonthlySubjectNotebook)
    /\ ~Publishable(WrongMonthlySubjectNotebook)
    /\ ConsumerResult(WrongMonthlySubjectNotebook) = NoResult
    /\ history[8] = Result(BadMonthlyRangeNotebook)
    /\ ~Publishable(BadMonthlyRangeNotebook)
    /\ ConsumerResult(BadMonthlyRangeNotebook) = NoResult
    /\ history[9] = Result(ZeroMonthlyRateNotebook)
    /\ ~Publishable(ZeroMonthlyRateNotebook)
    /\ ConsumerResult(ZeroMonthlyRateNotebook) = NoResult
    /\ history[10] = Result(NoMonthlyNotebook)
    /\ ~Publishable(NoMonthlyNotebook)
    /\ ConsumerResult(NoMonthlyNotebook) = NoResult
    /\ publication_history[1] = PublicationFor(Notebook)
    /\ publication_history[2] = <<>>
    /\ publication_history[3] = PublicationFor(RecoveredNotebook)
    /\ \A i \in 4..10: publication_history[i] = <<>>
    /\ publication_history[11] = PublicationFor(Bedrock)
    /\ publication_history[12] = <<>>
    /\ publication_history[13] = <<>>
    /\ publication_history[14] = PublicationFor(Bedrock)
    /\ publication = PublicationFor(Bedrock)

BoundaryWitness ==
    /\ Scenario = "boundary"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(BedrockAtThreshold)
    /\ history[1].classification = "candidate"
    /\ history[1].savings = 0
    /\ history[2] = Result(BedrockBelowThreshold)
    /\ history[2].classification = "below-threshold"
    /\ history[2].savings = 0
    /\ public_result = history[2]
    /\ consumer_result = NoResult
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedAdverse == ~AdverseWitness
NotReachedBoundary == ~BoundaryWitness
====
