---- MODULE AssessmentWml02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "adverse", "boundary"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwml02"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"bedrock-provisioned-throughput", "inactive-notebook"}
Kinds == {"bedrock-throughput", "notebook", "other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1
SpendDomain == {Missing, 0, 99, 100, 101, 12340000, 50000000}
UsageDomain == {Missing, 0, 1, 42}
LookbackDomain == {Missing, 0, 744}
Threshold == 100
PeriodDomain == {202601, 202602, 202603, 202604}
QuantityDomain == SpendDomain \cup {1, 12340001}
RateDomain == SpendDomain \cup {7}
SourceRowDomain == {Missing, 0, 1}

Base(check, kind, spend, usage, lookback, guard) ==
    [check |-> check, kind |-> kind,
     deployed_resource_digest |-> 7,
     finding_deployed_resource_digest |-> 7,
     committed_spend_usd_micros |-> spend,
     observed_usage_events |-> usage,
     lookback_hours |-> lookback,
     threshold |-> Threshold,
     retention_guard |-> guard,
     subject |-> "ml-0abc1234", evidence |-> check, period |-> 202601,
     source |-> "cur://ml",
     quantity |-> spend,
     lookback_observation_authoritative |-> FALSE,
     monthly_deployed_resource_digest |-> 7,
     monthly_period_year |-> 2026, monthly_period_month |-> 1,
     monthly_range_start |-> [year |-> 2026, month |-> 1, day |-> 1,
                              hour |-> 0, minute |-> 0, second |-> 0],
     monthly_range_end |-> [year |-> 2026, month |-> 2, day |-> 1,
                            hour |-> 0, minute |-> 0, second |-> 0],
     monthly_usage_rate_usd_micros |-> spend,
     monthly_quantity |-> spend,
     monthly_source_checksum |-> 7, monthly_source_row_number |-> 1,
     finding_rule |-> check, finding_subject |-> "ml-0abc1234",
     finding_source |-> "cur://ml", finding_period |-> 202601,
     finding_evidence |-> check, finding_quantity |-> spend]

Bedrock == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                50000000, 0, 744, FALSE)
BedrockAtThreshold == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                           100, 0, 744, FALSE)
Notebook == Base("inactive-notebook", "notebook",
                 12340000, 0, 744, FALSE)
NoSpend == Base("inactive-notebook", "notebook",
                Missing, 0, 744, FALSE)
NoUsageObs == Base("inactive-notebook", "notebook",
                   12340000, Missing, 744, FALSE)
BedrockNoUsageObs == [Bedrock EXCEPT !.observed_usage_events = Missing]
BedrockNoMonthly == [Bedrock EXCEPT !.monthly_quantity = Missing,
                      !.monthly_source_row_number = Missing]
NoLookback == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                   50000000, 0, Missing, FALSE)
ZeroLookback == Base("inactive-notebook", "notebook",
                     12340000, 0, 0, FALSE)
NoIdentity == [Bedrock EXCEPT !.deployed_resource_digest = Missing]
Guarded == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                50000000, 0, 744, TRUE)
ActiveBedrock == Base("bedrock-provisioned-throughput", "bedrock-throughput",
                      50000000, 1, 744, FALSE)
ActiveNotebook == Base("inactive-notebook", "notebook",
                       12340000, 42, 744, FALSE)
WrongKind == Base("bedrock-provisioned-throughput", "other",
                  50000000, 0, 744, FALSE)
CrossKind == [Notebook EXCEPT !.check = "bedrock-provisioned-throughput"]
AdverseNotebook == [NoUsageObs EXCEPT !.period = 202602, !.finding_period = 202602,
                    !.evidence = "notebook-adverse", !.finding_evidence = "notebook-adverse",
                    !.monthly_period_month = 2,
                    !.monthly_range_start = [year |-> 2026, month |-> 2, day |-> 1,
                                             hour |-> 0, minute |-> 0, second |-> 0],
                    !.monthly_range_end = [year |-> 2026, month |-> 3, day |-> 1,
                                           hour |-> 0, minute |-> 0, second |-> 0]]
MismatchedDigestNotebook == [Notebook EXCEPT !.deployed_resource_digest = 8,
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
                      !.monthly_quantity = 12340001, !.monthly_usage_rate_usd_micros = 100]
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

AllInputs == {Bedrock, BedrockAtThreshold, BedrockBelowThreshold, Notebook, NoSpend,
              NoUsageObs, NoLookback, ZeroLookback, NoIdentity, Guarded, ActiveBedrock,
              ActiveNotebook, WrongKind, CrossKind, AdverseNotebook, MismatchedDigestNotebook,
              NoMonthlyNotebook, WrongMonthlySubjectNotebook, BadMonthlyRangeNotebook,
              ZeroMonthlyRateNotebook, RecoveredNotebook, NonIntegralRateNotebook,
              ForgedRecovery, RepeatAdverse,
              BedrockNoUsageObs, BedrockNoMonthly}
Calls == CASE Scenario = "happy" -> <<Bedrock, Notebook>>
         [] Scenario = "failure" ->
             <<Bedrock, NoUsageObs, NoSpend, NoLookback, ZeroLookback, NoIdentity,
               ActiveNotebook, Notebook, Notebook>>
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

RequiredPresent(input) ==
    /\ input.deployed_resource_digest >= 0
    /\ input.committed_spend_usd_micros >= 0
    /\ input.observed_usage_events >= 0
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
    ELSE IF input.observed_usage_events > 0 THEN "not-eligible"
    ELSE IF Delta(input) > 0 /\ Delta(input) >= input.threshold
         THEN "priced" ELSE "below-threshold"

Savings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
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
    /\ MonthlyRangeValid(input)
    /\ input.monthly_usage_rate_usd_micros > 0
    /\ input.monthly_quantity > 0
    /\ input.monthly_source_row_number > 0
\* Monthly evidence is independent input, never a lookback-to-month conversion.
MonthlyRateConstructible(input) ==
    LET scaled_amount == input.monthly_quantity * 10000
        numerator == scaled_amount * 1000000
        rate == input.monthly_usage_rate_usd_micros
    IN
        IF scaled_amount <= 0 \/ rate <= 0
        THEN FALSE
        ELSE
            /\ scaled_amount % 10000 = 0
            /\ numerator <= 170141183460469231731687303715884105727
            /\ numerator % rate = 0
            /\ rate * (numerator / rate) = numerator

MonthlyRowAvailable(input) ==
    /\ Classify(input) = "priced"
    /\ Bound(input)
    /\ MonthlyRateConstructible(input)
Publishable(input) ==
    /\ MonthlyRowAvailable(input)
    /\ input.lookback_observation_authoritative
ConsumerSavings(input) ==
    IF Publishable(input) THEN input.monthly_quantity ELSE 0
ConsumerOutput(input) ==
    IF MonthlyRowAvailable(input)
    THEN <<IF Publishable(input) THEN "known" ELSE "unknown",
          IF Publishable(input) THEN input.monthly_quantity ELSE Missing>>
    ELSE <<>>
PublicationFor(input) == IF MonthlyRowAvailable(input) THEN <<ConsumerOutput(input)>> ELSE <<>>
Result(input) == [classification |-> Classify(input), savings |-> Savings(input), input |-> input]
NoResult == [classification |-> "not-eligible", savings |-> 0, input |-> WrongKind]
ConsumerResult(input) ==
    IF MonthlyRowAvailable(input) THEN Result(input) ELSE NoResult
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
PublicationDomain == {<<>>} \cup {PublicationFor(i) : i \in AllInputs}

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
    /\ Calls \in Seq(AllInputs)
    /\ Len(history) <= CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ publication \in PublicationDomain
    /\ publication_history \in Seq(PublicationDomain)
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.committed_spend_usd_micros \in SpendDomain
        /\ input.observed_usage_events \in UsageDomain
        /\ input.lookback_hours \in LookbackDomain
        /\ input.lookback_observation_authoritative \in BOOLEAN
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
    /\ Guarded.retention_guard
    /\ ActiveBedrock.observed_usage_events = 1
    /\ ActiveNotebook.observed_usage_events = 42
    /\ WrongKind.kind = "other"
    /\ CrossKind.check # CheckKind(CrossKind.check)
    /\ Bound(Bedrock) /\ Bound(Notebook)
    /\ ~Bound(NoIdentity) /\ ~Bound(CrossKind) /\ ~Bound(ForgedRecovery)
    /\ MismatchedDigestNotebook.deployed_resource_digest = 8
    /\ MismatchedDigestNotebook.finding_deployed_resource_digest = 7
    /\ Classify(MismatchedDigestNotebook) = "priced"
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
    /\ ConsumerOutput(RecoveredNotebook) = <<"unknown", Missing>>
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
    /\ Classify(Bedrock) = "priced"
    /\ Classify(Notebook) = "priced"
    /\ Classify(WrongKind) = "not-eligible"
    /\ Classify(ActiveBedrock) = "not-eligible"
    /\ Classify(ActiveNotebook) = "not-eligible"
    /\ Bedrock.check # Notebook.check

ThresholdEitherSide ==
    /\ Classify(BedrockAtThreshold) = "priced"
    /\ Delta(BedrockAtThreshold) = Threshold
    /\ \A input \in AllInputs:
        Classify(input) = "priced" <=>
            (Eligible(input) /\ RequiredPresent(input)
             /\ input.observed_usage_events = 0
             /\ Delta(input) > 0 /\ Delta(input) >= input.threshold)

NotAssessedHasNoSavings ==
    /\ Classify(NoSpend) = "not-assessed"
    /\ Classify(NoUsageObs) = "not-assessed"
    /\ Classify(NoLookback) = "not-assessed"
    /\ Classify(ZeroLookback) = "not-assessed"
    /\ Classify(NoIdentity) = "not-assessed"
    /\ Classify(Guarded) = "not-assessed"
    /\ \A input \in AllInputs: Classify(input) = "not-assessed" => Savings(input) = 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs: Classify(input) = "priced" => Savings(input) = Delta(input)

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
    /\ publication = PublicationFor(public_result.input)
    /\ \A input \in AllInputs:
        /\ (~Publishable(input) => ConsumerSavings(input) = 0)
        /\ (MonthlyRowAvailable(input) /\ ~Publishable(input) =>
            ConsumerOutput(input) = <<"unknown", Missing>>)
        /\ (Publishable(input) =>
            ConsumerOutput(input) = <<"known", input.monthly_quantity>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(Bedrock)
    /\ history[2] = Result(Notebook)
    /\ history[1].classification = "priced" /\ history[1].savings = 50000000
    /\ history[2].classification = "priced" /\ history[2].savings = 12340000
    /\ public_result = history[2]
    /\ consumer_result = Result(Notebook)
    /\ publication_history[1] = PublicationFor(Bedrock)
    /\ publication_history[2] = PublicationFor(Notebook)
    /\ publication = publication_history[2]

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 9
    /\ history[1] = Result(Bedrock)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 50000000
    /\ history[2] = Result(NoUsageObs)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(NoSpend)
    /\ history[3].classification = "not-assessed"
    /\ history[4] = Result(NoLookback)
    /\ history[4].classification = "not-assessed"
    /\ history[5] = Result(ZeroLookback)
    /\ history[5].classification = "not-assessed"
    /\ history[6] = Result(NoIdentity)
    /\ history[6].classification = "not-assessed"
    /\ history[7] = Result(ActiveNotebook)
    /\ history[7].classification = "not-eligible"
    /\ history[8] = Result(Notebook)
    /\ history[8].classification = "priced"
    /\ history[9] = history[8]
    /\ public_result = history[9]
    /\ consumer_result = Result(Notebook)
    /\ publication_history[8] = PublicationFor(Notebook)
    /\ publication_history[9] = PublicationFor(Notebook)
    /\ publication = PublicationFor(Notebook)

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(BedrockAtThreshold)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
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
    /\ history[11].classification = "priced"
    /\ ~Publishable(Bedrock)
    /\ MonthlyRowAvailable(Bedrock)
    /\ ConsumerOutput(Bedrock) = <<"unknown", Missing>>
    /\ publication_history[11] = PublicationFor(Bedrock)
    /\ publication_history[12] = <<>>
    /\ publication_history[13] = <<>>
    /\ history[12].classification = "not-assessed"
    /\ history[12].savings = 0
    /\ ConsumerResult(BedrockNoUsageObs) = NoResult
    /\ history[13] = Result(BedrockNoMonthly)
    /\ history[13].classification = "priced"
    /\ ~Publishable(BedrockNoMonthly)
    /\ ConsumerResult(BedrockNoMonthly) = NoResult
    /\ history[14] = Result(Bedrock)
    /\ history[14].classification = "priced"
    /\ ConsumerResult(Bedrock) = Result(Bedrock)
    /\ ConsumerOutput(Bedrock) = <<"unknown", Missing>>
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
    /\ history[1].classification = "priced"
    /\ publication_history[1] = PublicationFor(Notebook)
    /\ history[2] = Result(MismatchedDigestNotebook)
    /\ history[2].classification = "priced"
    /\ history[2].savings = 12340000
    /\ ~Bound(MismatchedDigestNotebook)
    /\ ConsumerResult(MismatchedDigestNotebook) = NoResult
    /\ ConsumerSavings(MismatchedDigestNotebook) = 0
    /\ history[3] = Result(RecoveredNotebook)
    /\ history[3].classification = "priced"
    /\ ~Publishable(RecoveredNotebook)
    /\ MonthlyRowAvailable(RecoveredNotebook)
    /\ MonthlyRateConstructible(RecoveredNotebook)
    /\ ~MonthlyRateConstructible(NonIntegralRateNotebook)
    /\ ~MonthlyRowAvailable(NonIntegralRateNotebook)
    /\ ConsumerResult(NonIntegralRateNotebook) = NoResult
    /\ ConsumerSavings(NonIntegralRateNotebook) = 0
    /\ ConsumerResult(RecoveredNotebook) = Result(RecoveredNotebook)
    /\ ConsumerOutput(RecoveredNotebook) = <<"unknown", Missing>>
    /\ ConsumerSavings(RecoveredNotebook) = 0
    /\ history[4] = Result(AdverseNotebook)
    /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = Result(ForgedRecovery)
    /\ history[5].classification = "priced"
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
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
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
