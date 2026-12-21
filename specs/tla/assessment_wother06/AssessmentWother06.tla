---- MODULE AssessmentWother06 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwother06"
ConsumerID == "aws-inventory-v2-aitssavings"

Checks == {"unused-mq-broker", "idle-docdb-cluster"}
ResourceKinds == {"broker", "cluster", "other"}
Signals == {"connections", "cpu-percent"}
Units == {"count", "percent"}
MaxDomain == {-1, 0, 1000, 1001, 2000}
NoneSentinel == -100
DaysDomain == {0, 29, 30}

LookbackDays == 30
MqIdleThreshold == 0
DocDbIdleThresholdMilli == 1000

Broker(id) == [kind |-> "broker", id |-> id]
Cluster(id) == [kind |-> "cluster", id |-> id]
Other(id) == [kind |-> "other", id |-> id]

MqResource == Broker("b-wother06")
DocDbResource == Cluster("docdb-wother06")
ForeignResource == Other("other-wother06")

Evidence(kind, scope, days, window, signal, unit, metric, maxv) ==
    [kind |-> kind, scope_matches |-> scope, observed_days |-> days,
     window_complete |-> window, signal |-> signal, unit |-> unit,
     metric |-> metric, max_value |-> maxv]

Metric(check) ==
    IF check = "unused-mq-broker"
    THEN "AWS/AmazonMQ:CurrentConnectionsCount:Maximum"
    ELSE "AWS/DocDB:CPUUtilization:Maximum"

MqIdleEvidence == Evidence("broker", TRUE, 30, TRUE, "connections", "count", Metric("unused-mq-broker"), 0)
DocDbIdleEvidence == Evidence("cluster", TRUE, 30, TRUE, "cpu-percent", "percent", Metric("idle-docdb-cluster"), DocDbIdleThresholdMilli)
MqMissingScope == Evidence("broker", FALSE, 30, TRUE, "connections", "count", Metric("unused-mq-broker"), 0)
DocDbMissingScope == Evidence("cluster", FALSE, 30, TRUE, "cpu-percent", "percent", Metric("idle-docdb-cluster"), DocDbIdleThresholdMilli)
DocDbAbovePrecision == Evidence("cluster", TRUE, 30, TRUE, "cpu-percent", "percent", Metric("idle-docdb-cluster"), 1001)
MqMissingInterval == Evidence("broker", TRUE, 29, FALSE, "connections", "count", Metric("unused-mq-broker"), 0)
MqMissingSignal == Evidence("broker", TRUE, 30, TRUE, "connections", "count", Metric("unused-mq-broker"), NoneSentinel)
MqWrongSignal == Evidence("broker", TRUE, 30, TRUE, "cpu-percent", "count", Metric("unused-mq-broker"), 0)
MqWrongUnit == Evidence("broker", TRUE, 30, TRUE, "connections", "percent", Metric("unused-mq-broker"), 0)
MqInvalidValue == Evidence("broker", TRUE, 30, TRUE, "connections", "count", Metric("unused-mq-broker"), -1)
MqActive == Evidence("broker", TRUE, 30, TRUE, "connections", "count", Metric("unused-mq-broker"), 1000)
DocDbActive == Evidence("cluster", TRUE, 30, TRUE, "cpu-percent", "percent", Metric("idle-docdb-cluster"), 2000)
DocDbOnMq == Evidence("cluster", TRUE, 30, TRUE, "connections", "count", Metric("unused-mq-broker"), 0)
OtherKind == Evidence("other", TRUE, 30, TRUE, "connections", "count", Metric("unused-mq-broker"), 0)
MqWrongMetric == Evidence("broker", TRUE, 30, TRUE, "connections", "count", "AWS/AmazonMQ:ConcurrentConnections:Average", 0)

PolicyRule(check) ==
    IF check = "unused-mq-broker"
    THEN [kind |-> "broker", signal |-> "connections", unit |-> "count",
          metric |-> Metric(check), idle_threshold |-> MqIdleThreshold,
          lookback_days |-> LookbackDays]
    ELSE [kind |-> "cluster", signal |-> "cpu-percent", unit |-> "percent",
          metric |-> Metric(check), idle_threshold |-> DocDbIdleThresholdMilli,
          lookback_days |-> LookbackDays]

Input(check, resource, ev) ==
    [check |-> check, resource |-> resource, ev |-> ev,
     post_validation |-> TRUE,
     meter_source |-> Metric(check), meter_unit |-> PolicyRule(check).unit,
     finding_available |-> TRUE, evidence_linked |-> TRUE,
     period_matches |-> TRUE, current_finding |-> TRUE,
     safe_report_binding |-> TRUE,
     report_admissible |-> TRUE,
     redacted_identity |-> FALSE,
     safe_account_visible |-> TRUE,
     period |-> 1,
     view_finding_id |-> <<check, resource.id>>,
     view_evidence_reference |-> <<ev.kind, ev.metric, ev.signal, ev.unit, ev.observed_days>>,
     view_period |-> 1]

MqPricedInput == Input("unused-mq-broker", MqResource, MqIdleEvidence)
MqWrongMetricInput == Input("unused-mq-broker", MqResource, MqWrongMetric)
DocDbPricedInput == Input("idle-docdb-cluster", DocDbResource, DocDbIdleEvidence)
BadMeterInput == [MqPricedInput EXCEPT !.meter_source = "AWS/AmazonMQ:ConcurrentConnections:Average"]
MissingScopeInput == Input("unused-mq-broker", MqResource, MqMissingScope)
DocDbMissingScopeInput == Input("idle-docdb-cluster", DocDbResource, DocDbMissingScope)
DocDbAbovePrecisionInput == Input("idle-docdb-cluster", DocDbResource, DocDbAbovePrecision)
MissingIntervalInput == Input("unused-mq-broker", MqResource, MqMissingInterval)
MissingSignalInput == Input("unused-mq-broker", MqResource, MqMissingSignal)
WrongSignalInput == Input("unused-mq-broker", MqResource, MqWrongSignal)
WrongUnitInput == Input("unused-mq-broker", MqResource, MqWrongUnit)
InvalidValueInput == Input("unused-mq-broker", MqResource, MqInvalidValue)
ActiveCounterexampleInput == Input("unused-mq-broker", MqResource, MqActive)
DocDbActiveInput == Input("idle-docdb-cluster", DocDbResource, DocDbActive)
DocDbOnMqInput == Input("unused-mq-broker", MqResource, DocDbOnMq)
OtherKindInput == Input("unused-mq-broker", ForeignResource, OtherKind)
DocDbBoundaryInput == Input("idle-docdb-cluster", DocDbResource, DocDbIdleEvidence)
DocDbAboveInput == Input("idle-docdb-cluster", DocDbResource, DocDbActive)
UnboundConsumerInput == [MqPricedInput EXCEPT !.safe_report_binding = FALSE]
InadmissibleReportInput == [MqPricedInput EXCEPT !.report_admissible = FALSE]
RedactedConsumerInput == [MqPricedInput EXCEPT !.redacted_identity = TRUE]
HiddenAccountConsumerInput == [MqPricedInput EXCEPT !.safe_account_visible = FALSE]
MismatchedConsumerEvidenceInput ==
    [MqPricedInput EXCEPT !.view_evidence_reference = <<"broker", "wrong-metric", "connections", "count", 30>>]
MismatchedConsumerPeriodInput == [MqPricedInput EXCEPT !.view_period = 2]
HistoricalConsumerFindingInput == [MqPricedInput EXCEPT !.current_finding = FALSE]

AllInputs == {MqPricedInput, DocDbPricedInput, MissingScopeInput, MissingIntervalInput,
              BadMeterInput,
              MissingSignalInput, WrongSignalInput, WrongUnitInput, InvalidValueInput,
              ActiveCounterexampleInput, DocDbActiveInput, DocDbOnMqInput,
              OtherKindInput, DocDbBoundaryInput, DocDbAboveInput, MqWrongMetricInput,
              DocDbMissingScopeInput, DocDbAbovePrecisionInput, UnboundConsumerInput,
              MismatchedConsumerEvidenceInput, MismatchedConsumerPeriodInput,
              HistoricalConsumerFindingInput, InadmissibleReportInput,
              RedactedConsumerInput, HiddenAccountConsumerInput}

Classify(input) ==
    LET rule == PolicyRule(input.check)
    IN IF input.ev.kind # rule.kind
       THEN "not-eligible"
       ELSE IF ~input.ev.scope_matches
            THEN "not-assessed-missing-scope"
            ELSE IF ~input.ev.window_complete \/ input.ev.observed_days # rule.lookback_days
                 THEN "not-assessed-missing-interval"
                 ELSE IF input.ev.signal # rule.signal \/ input.ev.unit # rule.unit
                      \/ input.ev.metric # rule.metric
                      THEN "not-assessed-wrong-signal"
                      ELSE IF input.ev.max_value = NoneSentinel
                           THEN "not-assessed-missing-signal"
                           ELSE IF input.ev.max_value < 0
                                THEN "not-assessed-invalid-value"
                                ELSE IF input.ev.max_value > rule.idle_threshold
                                     THEN "not-eligible"
                                     ELSE "finding-unpriced"

IntakeClassify(input) ==
    IF ~input.post_validation
    THEN "invalid-post-validation-evidence"
    ELSE IF input.meter_source # Metric(input.check)
        \/ input.meter_unit # PolicyRule(input.check).unit
        \/ input.ev.metric # PolicyRule(input.check).metric
    THEN "rejected-invalid-meter"
    ELSE Classify(input)

Savings(input) == IF IntakeClassify(input) = "finding-unpriced" THEN "unknown" ELSE "none"

Result(input) ==
    [classification |-> IntakeClassify(input),
     amount |-> "none",
     savings |-> Savings(input),
     coverage |-> "unknown",
     finding_coverage |-> IF IntakeClassify(input) = "finding-unpriced" THEN "no-coverage" ELSE "other",
     finding_reason |-> IF IntakeClassify(input) = "finding-unpriced" THEN "field-absent" ELSE "other",
     input |-> input]

FindingID(input) == <<input.check, input.resource.id>>
EvidenceIdentity(input) == <<input.ev.kind, input.ev.metric, input.ev.signal,
                               input.ev.unit, input.ev.observed_days>>
CurrentFinding(input) ==
    [finding_id |-> input.view_finding_id,
     evidence_reference |-> input.view_evidence_reference,
     period |-> input.view_period,
     current |-> input.current_finding]

Recommendation(input) ==
    [finding_id |-> FindingID(input),
     evidence_reference |-> EvidenceIdentity(input),
     period |-> input.period,
     amount |-> "none",
     currency |-> "USD",
     billing_period |-> "monthly"]

RecommendationMatchesCurrent(input) ==
    LET finding == CurrentFinding(input)
        recommendation == Recommendation(input)
    IN recommendation.finding_id = finding.finding_id
       /\ recommendation.evidence_reference = finding.evidence_reference
       /\ recommendation.period = finding.period
       /\ finding.current
       /\ recommendation.amount = "none"

ConsumerFindingMatches(input) ==
    input.finding_available
    /\ input.evidence_linked
    /\ input.period_matches
    /\ input.safe_report_binding
    /\ input.report_admissible
    /\ CurrentFinding(input).finding_id = FindingID(input)
    /\ CurrentFinding(input).evidence_reference = EvidenceIdentity(input)
    /\ CurrentFinding(input).period = input.period
    /\ RecommendationMatchesCurrent(input)

CSVDataRow(input) ==
    [account |-> IF input.safe_account_visible /\ ~input.redacted_identity
                 THEN input.resource.account ELSE "",
     amount |-> "",
     currency |-> Recommendation(input).currency,
     period |-> Recommendation(input).billing_period,
     coverage |-> "unknown"]

ConsumerResult(input) ==
    LET result == Result(input)
        eligible == result.classification = "finding-unpriced"
        matched == eligible /\ ConsumerFindingMatches(input)
    IN [classification |-> result.classification,
        status |-> IF matched THEN "published" ELSE IF eligible THEN "unbound" ELSE "not-matched",
        finding_id |-> IF matched THEN Recommendation(input).finding_id ELSE "none",
        evidence_reference |-> IF matched THEN Recommendation(input).evidence_reference ELSE "none",
        amount |-> IF matched THEN Recommendation(input).amount ELSE "none",
        csv_rows |-> IF matched THEN <<CSVDataRow(input)>> ELSE <<>>,
        input |-> input]

NoResult == Result(OtherKindInput)
NoConsumerResult == ConsumerResult(OtherKindInput)

Calls ==
    CASE Scenario = "happy" -> <<MqPricedInput, DocDbPricedInput>>
      [] Scenario = "failure" -> <<DocDbPricedInput, DocDbMissingScopeInput, DocDbPricedInput>>
      [] Scenario = "edge" -> <<MqPricedInput, MismatchedConsumerEvidenceInput,
                                 MismatchedConsumerPeriodInput, HistoricalConsumerFindingInput,
                                 UnboundConsumerInput, InadmissibleReportInput,
                                 RedactedConsumerInput, HiddenAccountConsumerInput,
                                 MqWrongMetricInput, BadMeterInput, MqPricedInput>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
ConsumerResultDomain == {NoConsumerResult} \cup {ConsumerResult(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, consumer_history, publication
vars == <<phase, call, public_result, consumer_result, history, consumer_history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoConsumerResult
    /\ history = <<>>
    /\ consumer_history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
           result == Result(input)
           consumer == ConsumerResult(input)
       IN /\ public_result' = result
          /\ consumer_result' = consumer
          /\ history' = Append(history, result)
          /\ consumer_history' = Append(consumer_history, consumer)
          /\ publication' = IF Len(consumer.csv_rows) > 0
                            THEN <<"unknown">>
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
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ConsumerResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ consumer_history \in Seq(ConsumerResultDomain)
    /\ Len(consumer_history) = Len(history)
    /\ Len(consumer_history) <= CallLimit
    /\ publication \in {<<"unknown">>, <<>>}

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.post_validation = TRUE
         /\ input.meter_source \in {Metric("unused-mq-broker"), Metric("idle-docdb-cluster"),
                                    "AWS/AmazonMQ:ConcurrentConnections:Average"}
         /\ input.meter_unit \in Units
         /\ input.resource.kind \in ResourceKinds
         /\ input.ev.kind \in ResourceKinds
         /\ input.ev.signal \in Signals
         /\ input.ev.unit \in Units
         /\ input.ev.metric \in {Metric("unused-mq-broker"), Metric("idle-docdb-cluster"),
                                  "AWS/AmazonMQ:ConcurrentConnections:Average"}
         /\ input.ev.observed_days \in DaysDomain
         /\ input.ev.max_value \in {NoneSentinel} \cup MaxDomain
    /\ PolicyRule("unused-mq-broker").idle_threshold = MqIdleThreshold
    /\ PolicyRule("idle-docdb-cluster").idle_threshold = DocDbIdleThresholdMilli


IntakeRejectsBadMeterBeforeClassification ==
    /\ BadMeterInput.meter_source # Metric(BadMeterInput.check)
    /\ Classify(BadMeterInput) = "finding-unpriced"
    /\ IntakeClassify(BadMeterInput) = "rejected-invalid-meter"
    /\ Savings(BadMeterInput) = "none"
    /\ Result(BadMeterInput).finding_coverage = "other"
    /\ Result(BadMeterInput).finding_reason = "other"
    /\ MqWrongMetricInput.ev.metric # PolicyRule(MqWrongMetricInput.check).metric
    /\ Classify(MqWrongMetricInput) = "not-assessed-wrong-signal"
    /\ IntakeClassify(MqWrongMetricInput) = "rejected-invalid-meter"
    /\ Savings(MqWrongMetricInput) = "none"
    /\ Result(MqWrongMetricInput).finding_coverage = "other"
    /\ Result(MqWrongMetricInput).finding_reason = "other"

EligibilityIsolatesCheck ==
    \A input \in AllInputs :
        (Classify(input) # "not-eligible" =>
            input.ev.kind = PolicyRule(input.check).kind)
    /\ Classify(DocDbOnMqInput) = "not-eligible"
    /\ Classify(MqWrongMetricInput) = "not-assessed-wrong-signal"
    /\ Classify(OtherKindInput) = "not-eligible"
    /\ Classify(ActiveCounterexampleInput) = "not-eligible"
    /\ Classify(DocDbActiveInput) = "not-eligible"
    /\ Classify(MqPricedInput) = "finding-unpriced"
    /\ Classify(DocDbPricedInput) = "finding-unpriced"

ThresholdEitherSide ==
    \A input \in AllInputs :
        (input.ev.kind = PolicyRule(input.check).kind
         /\ input.ev.scope_matches
         /\ input.ev.window_complete
         /\ input.ev.observed_days = LookbackDays
         /\ input.ev.signal = PolicyRule(input.check).signal
         /\ input.ev.unit = PolicyRule(input.check).unit
         /\ input.ev.metric = PolicyRule(input.check).metric
         /\ input.ev.max_value # NoneSentinel =>
            (Classify(input) = "not-eligible" <=>
                input.ev.max_value > PolicyRule(input.check).idle_threshold)
            /\ (Classify(input) = "finding-unpriced" <=>
                input.ev.max_value <= PolicyRule(input.check).idle_threshold
                /\ input.ev.max_value >= 0))
    /\ Classify(DocDbBoundaryInput) = "finding-unpriced"
    /\ Classify(DocDbAboveInput) = "not-eligible"
    /\ Classify(DocDbAbovePrecisionInput) = "not-eligible"

NotAssessedNeverASavingsClaim ==
    \A input \in AllInputs :
        (input.ev.scope_matches = FALSE =>
            Classify(input) = "not-assessed-missing-scope")
        /\ (input.ev.window_complete = FALSE =>
            Classify(input) = "not-assessed-missing-interval")
        /\ (input.ev.max_value = NoneSentinel =>
            Classify(input) = "not-assessed-missing-signal")
        /\ (input.ev.max_value < 0 /\ input.ev.max_value # NoneSentinel =>
            Classify(input) = "not-assessed-invalid-value")
    /\ Classify(MissingScopeInput) = "not-assessed-missing-scope"
    /\ Classify(MissingIntervalInput) = "not-assessed-missing-interval"
    /\ Classify(MissingSignalInput) = "not-assessed-missing-signal"
    /\ Classify(WrongSignalInput) = "not-assessed-wrong-signal"
    /\ Classify(WrongUnitInput) = "not-assessed-wrong-signal"
    /\ Classify(InvalidValueInput) = "not-assessed-invalid-value"
    /\ Savings(MissingScopeInput) = "none"
    /\ Classify(DocDbMissingScopeInput) = "not-assessed-missing-scope"
    /\ Savings(DocDbMissingScopeInput) = "none"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ \A i \in 1..Len(consumer_history) : consumer_history[i] = ConsumerResult(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (Len(history) = 0 => consumer_result = NoConsumerResult)
    /\ (Len(history) > 0 =>
          /\ consumer_result = ConsumerResult(history[Len(history)].input)
          /\ consumer_result.classification = history[Len(history)].classification
          /\ (consumer_result.status = "published" =>
                /\ consumer_result.amount = "none"
                /\ consumer_result.finding_id = <<history[Len(history)].input.check, history[Len(history)].input.resource.id>>
                /\ consumer_result.evidence_reference = EvidenceIdentity(history[Len(history)].input)
                /\ Len(consumer_result.csv_rows) = 1
                /\ consumer_result.csv_rows[1].account =
                     IF consumer_result.input.safe_account_visible /\ ~consumer_result.input.redacted_identity
                     THEN consumer_result.input.resource.account ELSE ""
                /\ consumer_result.csv_rows[1].amount = ""
                /\ consumer_result.csv_rows[1].currency = "USD"
                /\ consumer_result.csv_rows[1].period = "monthly"
                /\ consumer_result.csv_rows[1].coverage = "unknown")
          /\ (consumer_result.status # "published" => consumer_result.csv_rows = <<>>))
    /\ Len(consumer_history) = Len(history)

NoUnverifiedPublication ==
    /\ public_result.amount = "none"
    /\ (Len(consumer_result.csv_rows) > 0 <=> publication = <<"unknown">>)
    /\ (Len(consumer_result.csv_rows) > 0 =>
          /\ public_result.classification = "finding-unpriced"
          /\ consumer_result.amount = "none"
          /\ consumer_result.csv_rows[1].amount = ""
          /\ consumer_result.csv_rows[1].coverage = "unknown")
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

Safety == TypeOK /\ EvidenceTypes /\ IntakeRejectsBadMeterBeforeClassification
    /\ EligibilityIsolatesCheck /\ ThresholdEitherSide
    /\ NotAssessedNeverASavingsClaim /\ HistoryMatchesCalls
    /\ ConsumerBoundaryMatchesPublic /\ NoUnverifiedPublication

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1].input.post_validation = TRUE
    /\ history[1].classification = "finding-unpriced"
    /\ history[2].input.post_validation = TRUE
    /\ history[2].classification = "finding-unpriced"
    /\ history[1].coverage = "unknown"
    /\ history[2].coverage = "unknown"
    /\ history[1].amount = "none"
    /\ history[2].amount = "none"
    /\ history[1].finding_coverage = "no-coverage"
    /\ history[1].finding_reason = "field-absent"
    /\ publication = <<"unknown">>
    /\ consumer_result.status = "published"
    /\ consumer_result.csv_rows[1].finding_id = <<"idle-docdb-cluster", "docdb-wother06">>
    /\ consumer_result.csv_rows[1].evidence_reference = EvidenceIdentity(DocDbPricedInput)
    /\ consumer_result.csv_rows[1].amount = ""
    /\ consumer_result.csv_rows[1].currency = "USD"
    /\ consumer_result.csv_rows[1].period = "monthly"
    /\ consumer_result.csv_rows[1].coverage = "unknown"

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1].input.post_validation = TRUE
    /\ history[1].classification = "finding-unpriced"
    /\ history[2].input.post_validation = TRUE
    /\ history[2].classification = "not-assessed-missing-scope"
    /\ history[2].input.check = "idle-docdb-cluster"
    /\ history[2].savings = "none"
    /\ history[2].coverage = "unknown"
    /\ consumer_result.status = "published"
    /\ consumer_result.csv_rows[1].finding_id = <<"idle-docdb-cluster", "docdb-wother06">>
    /\ consumer_result.csv_rows[1].evidence_reference = EvidenceIdentity(DocDbPricedInput)
    /\ history[3].input.post_validation = TRUE
    /\ history[3].classification = "finding-unpriced"
    /\ history[1].amount = "none"
    /\ history[3].amount = "none"
    /\ history[1].finding_coverage = "no-coverage"
    /\ history[1].finding_reason = "field-absent"
    /\ history[3].finding_coverage = "no-coverage"
    /\ history[3].finding_reason = "field-absent"
    /\ publication = <<"unknown">>
    /\ consumer_result.status = "published"
    /\ consumer_result.csv_rows[1].finding_id = <<"idle-docdb-cluster", "docdb-wother06">>
    /\ consumer_result.csv_rows[1].evidence_reference = EvidenceIdentity(DocDbPricedInput)
    /\ consumer_result.csv_rows[1].amount = ""

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 11
    /\ history[1].input.post_validation = TRUE
    /\ history[1].classification = "finding-unpriced"
    /\ history[2].input.post_validation = TRUE
    /\ history[2].classification = "finding-unpriced"
    /\ history[2].input.view_evidence_reference # EvidenceIdentity(history[2].input)
    /\ consumer_history[2].status = "unbound"
    /\ consumer_history[2].csv_rows = <<>>
    /\ history[3].classification = "finding-unpriced"
    /\ history[3].input.view_period # history[3].input.period
    /\ consumer_history[3].status = "unbound"
    /\ consumer_history[3].csv_rows = <<>>
    /\ history[4].classification = "finding-unpriced"
    /\ consumer_history[4].input.current_finding = FALSE
    /\ consumer_history[4].status = "unbound"
    /\ consumer_history[4].csv_rows = <<>>
    /\ history[5].classification = "finding-unpriced"
    /\ history[5].input.safe_report_binding = FALSE
    /\ consumer_history[5].status = "unbound"
    /\ consumer_history[5].csv_rows = <<>>
    /\ history[6].input.post_validation = TRUE
    /\ history[6].classification = "finding-unpriced"
    /\ history[6].input.report_admissible = FALSE
    /\ consumer_history[6].status = "unbound"
    /\ consumer_history[6].csv_rows = <<>>
    /\ history[7].classification = "finding-unpriced"
    /\ history[7].input.redacted_identity = TRUE
    /\ consumer_history[7].status = "published"
    /\ consumer_history[7].csv_rows[1].account = ""
    /\ history[8].classification = "finding-unpriced"
    /\ history[8].input.safe_account_visible = FALSE
    /\ consumer_history[8].status = "published"
    /\ consumer_history[8].csv_rows[1].account = ""
    /\ history[9].classification = "rejected-invalid-meter"
    /\ history[9].input.ev.metric # Metric(history[9].input.check)
    /\ history[9].savings = "none"
    /\ history[9].coverage = "unknown"
    /\ history[10].classification = "rejected-invalid-meter"
    /\ history[10].input.meter_source # Metric(history[10].input.check)
    /\ history[10].savings = "none"
    /\ history[10].coverage = "unknown"
    /\ history[11].classification = "finding-unpriced"
    /\ history[1].amount = "none"
    /\ history[11].amount = "none"
    /\ history[1].finding_coverage = "no-coverage"
    /\ history[1].finding_reason = "field-absent"
    /\ history[8].finding_coverage = "no-coverage"
    /\ history[8].finding_reason = "field-absent"
    /\ publication = <<"unknown">>
    /\ consumer_result.status = "published"
    /\ consumer_result.finding_id = <<"unused-mq-broker", "b-wother06">>
    /\ consumer_result.evidence_reference = EvidenceIdentity(MqPricedInput)
    /\ consumer_result.csv_rows[1].amount = ""

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
