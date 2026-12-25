---- MODULE AssessmentAiwrds01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "history", "batch", "retention", "accounting", "double-count", "overlap", "first-wins", "full-rate"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwrds01"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"rds.zero_connection_instance", "rds.low_cpu_memory_headroom"}
Kinds == {"AWS::RDS::DBInstance", "other"}
Sources == {"cur://rds", "cur://other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1
HourlyRateMicros == 96000
MonthlyHours == 730
MonthlyRateMicros == HourlyRateMicros * MonthlyHours
MonthlyThresholdMicros == MonthlyRateMicros
LowCpuThresholdMicros == 36000000
LowCpuAltRate == MonthlyRateMicros - LowCpuThresholdMicros
LowCpuSavingsMicros == MonthlyRateMicros - LowCpuAltRate
ThresholdFor(check) ==
    IF check = "rds.zero_connection_instance" THEN MonthlyThresholdMicros ELSE LowCpuThresholdMicros

ConnectionsDomain == {Missing, 0, 3}
CpuDomain == {Missing, 0, 5, 9, 10, 11, 101}
MemoryDomain == {Missing, 0, 20, 25, 26, 101}
QuantityDomain == {Missing, -1, 0, 1, 2}
AgeDomain == {Missing, -1, 29, 30, 45}
RateDomain == {Missing, -1, MonthlyRateMicros - 1, MonthlyRateMicros}
AlternativeRateDomain == {Missing, -1, LowCpuAltRate, MonthlyRateMicros}
RetentionDomain == {Missing, 0, 30}
DeployedDomain == {Missing, 7}
PeriodDomain == {Missing, 17, 18}
StableIdDomain == {"rds-zero-stable-id", "rds-low-stable-id"}
SubjectDomain == {"db-0abc1234", "db-1def5678"}

Base(check, connections_obs, connections, cpu_obs, cpu, mem_obs, mem,
     quantity, age, rate, retention, deployed, period, source, kind) ==
    [check |-> check, kind |-> kind, source |-> source,
     price_currency |-> "USD", price_unit |-> "Hrs",
     rate_unit |-> "USD-micros-per-db-instance-month",
     price_resource_bound |-> TRUE, price_region_bound |-> TRUE,
    price_sku_bound |-> TRUE, price_dimensions_bound |-> TRUE,
    price_rate_date |-> 1, price_index_date |-> 2, assessment_date |-> 3,
     price_index_sha256_nonzero |-> TRUE,
     finding_matches |-> TRUE, consumer_evidence_matches |-> TRUE,
     quantity_unit |-> "db instance-month",
     deployed_resource_digest |-> deployed,
     connections_observed |-> connections_obs, connections |-> connections,
     cpu_observed |-> cpu_obs, cpu_p95_pct |-> cpu,
     memory_observed |-> mem_obs, memory_p95_used_pct |-> mem,
     quantity |-> quantity, age_days |-> age,
     rate |-> rate, threshold |-> ThresholdFor(check), alternative_rate |-> Missing,
     retention_days |-> retention,
     lookback_days |-> 30,
     account |-> "123456789012", region |-> "us-east-1",
     subject |-> "db-0abc1234", evidence |-> check, period |-> period,
     stable_id |-> IF check = "rds.zero_connection_instance"
                   THEN "rds-zero-stable-id" ELSE "rds-low-stable-id"]

ZeroConn == Base("rds.zero_connection_instance", TRUE, 0, TRUE, 11, TRUE, 26,
                 1, 45, MonthlyRateMicros, 30, 7, 17, "cur://rds", "AWS::RDS::DBInstance")
LowCpu == [Base("rds.low_cpu_memory_headroom", TRUE, 3, TRUE, 5, TRUE, 20,
               1, 45, MonthlyRateMicros, 30, 7, 18, "cur://rds", "AWS::RDS::DBInstance")
           EXCEPT !.alternative_rate = LowCpuAltRate]
AltNotCheaper == [LowCpu EXCEPT !.alternative_rate = MonthlyRateMicros]

CpuBoundary == [LowCpu EXCEPT !.cpu_p95_pct = 10]
OtherSubjectLowCpu == [LowCpu EXCEPT !.subject = "db-1def5678"]
RetainedZero == [ZeroConn EXCEPT !.age_days = 29]
RetentionEligible == [ZeroConn EXCEPT !.age_days = 30]

AtThreshold == [ZeroConn EXCEPT !.age_days = 30]
Counterexample == [ZeroConn EXCEPT !.connections = 3]
ConflictingZero == [ZeroConn EXCEPT !.lookback_days = 29]

InflatedQuantity == [ZeroConn EXCEPT !.quantity = 2]
ZeroQuantity == [ZeroConn EXCEPT !.quantity = 0]
NegativeQuantity == [ZeroConn EXCEPT !.quantity = -1]
NoConsumerEvidence == [ZeroConn EXCEPT !.consumer_evidence_matches = FALSE]
NoMatchingFinding == [ZeroConn EXCEPT !.finding_matches = FALSE]
NoRate == [ZeroConn EXCEPT !.rate = Missing]
NoObservation == [LowCpu EXCEPT !.cpu_observed = FALSE, !.memory_observed = FALSE]
NoScope == [ZeroConn EXCEPT !.deployed_resource_digest = Missing]
NoPriceAuthority == [ZeroConn EXCEPT !.price_resource_bound = FALSE]
WrongPriceUnit == [ZeroConn EXCEPT !.price_unit = "Bytes"]
ZeroDigest == [ZeroConn EXCEPT !.price_index_sha256_nonzero = FALSE]
FuturePrice == [ZeroConn EXCEPT !.price_index_date = 4]
NegativeAge == [ZeroConn EXCEPT !.age_days = -1]
BelowThreshold == [ZeroConn EXCEPT !.rate = MonthlyRateMicros - 1, !.age_days = 30]

AllInputs == {ZeroConn, LowCpu, RetainedZero, RetentionEligible, BelowThreshold, AtThreshold, Counterexample, ConflictingZero, NoRate, NoMatchingFinding, NoConsumerEvidence, InflatedQuantity, ZeroQuantity, NegativeQuantity,
              NoObservation, NoScope, NoPriceAuthority, WrongPriceUnit,
              FuturePrice, NegativeAge, ZeroDigest, OtherSubjectLowCpu, AltNotCheaper}
Calls == CASE Scenario = "happy" -> <<ZeroConn, LowCpu>>
          [] Scenario = "failure" ->
              <<ZeroConn, NoConsumerEvidence, NoRate, NoObservation, NoScope, Counterexample,
                NoPriceAuthority, WrongPriceUnit, FuturePrice, ZeroDigest, ZeroConn>>
          [] Scenario = "edge" -> <<BelowThreshold, AtThreshold, Counterexample>>
          [] Scenario = "history" ->
              <<ZeroConn, NoConsumerEvidence, NoRate, NoObservation, NoScope, Counterexample,
                NoPriceAuthority, WrongPriceUnit, FuturePrice, ZeroDigest, ZeroConn>>
          [] Scenario = "batch" -> <<ZeroConn>>
          [] Scenario = "retention" -> <<RetainedZero, RetentionEligible>>
          [] Scenario = "accounting" -> <<ZeroConn, OtherSubjectLowCpu>>
          [] Scenario = "double-count" -> <<ZeroConn, LowCpu>>
          [] Scenario = "overlap" -> <<LowCpu, ZeroConn>>
          [] Scenario = "first-wins" -> <<LowCpu, ZeroConn>>
          [] Scenario = "full-rate" -> <<LowCpu>>
CallLimit == Len(Calls)

Eligible(input) ==
    /\ input.kind = "AWS::RDS::DBInstance"
    /\ (input.check = "rds.zero_connection_instance"
        \/ input.check = "rds.low_cpu_memory_headroom")

PriceAuthorityValid(authority) ==
    authority.price_currency = "USD"
    /\ authority.price_unit = "Hrs"
    /\ authority.price_resource_bound
    /\ authority.price_region_bound
    /\ authority.price_sku_bound
    /\ authority.price_dimensions_bound
    /\ authority.price_index_sha256_nonzero
    /\ authority.price_rate_date <= authority.price_index_date
    /\ authority.price_index_date <= authority.assessment_date

LookbackPresent(input) == input.lookback_days >= 30

RequiredPresent(input) ==
    /\ input.deployed_resource_digest >= 0
    /\ PriceAuthorityValid(input)
    /\ input.rate >= 0
    /\ input.rate_unit = "USD-micros-per-db-instance-month"
    /\ LookbackPresent(input)
    /\ input.quantity = 1
    /\ input.quantity_unit = "db instance-month"
    /\ input.age_days >= 0
    /\ input.retention_days >= 0
    /\ (input.check = "rds.low_cpu_memory_headroom" => input.alternative_rate >= 0)
    /\ IF input.check = "rds.zero_connection_instance"
       THEN input.connections_observed /\ input.connections >= 0
       ELSE input.cpu_observed /\ input.memory_observed
            /\ input.cpu_p95_pct >= 0 /\ input.cpu_p95_pct <= 100
            /\ input.memory_p95_used_pct >= 0 /\ input.memory_p95_used_pct <= 100

Delta(input) ==
    IF input.check = "rds.low_cpu_memory_headroom"
    THEN IF Scenario = "full-rate"
         THEN input.quantity * input.rate
         ELSE input.quantity * (input.rate - input.alternative_rate)
    ELSE input.quantity * input.rate

ActiveCounterexample(input) ==
    IF input.check = "rds.zero_connection_instance"
    THEN input.connections_observed /\ LookbackPresent(input)
         /\ input.connections >= 0 /\ input.connections # 0
    ELSE input.cpu_observed /\ input.memory_observed /\ LookbackPresent(input)
         /\ input.cpu_p95_pct >= 0 /\ input.cpu_p95_pct <= 100
         /\ input.memory_p95_used_pct >= 0 /\ input.memory_p95_used_pct <= 100
         /\ (input.cpu_p95_pct > 10 \/ input.memory_p95_used_pct > 25)

SignalClassification(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF ActiveCounterexample(input) THEN "not-eligible"
    ELSE IF ~RequiredPresent(input) THEN "not-assessed"
    ELSE IF input.age_days < input.retention_days THEN "not-eligible"
    ELSE IF input.check = "rds.low_cpu_memory_headroom" /\ input.alternative_rate >= input.rate THEN "not-eligible"
    ELSE IF Delta(input) > 0 /\ Delta(input) >= input.threshold
         THEN "priced" ELSE "below-threshold"

Classify(input) ==
    IF SignalClassification(input) \in {"priced", "below-threshold"}
       /\ (~input.finding_matches \/ ~input.consumer_evidence_matches)
    THEN "not-assessed" ELSE SignalClassification(input)
Savings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
ResultReason(input) ==
    IF SignalClassification(input) = "not-assessed"
       /\ input.quantity # 1
       /\ RequiredPresent([input EXCEPT !.quantity = 1])
    THEN "InvalidQuantity"
    ELSE IF SignalClassification(input) \in {"priced", "below-threshold"}
       /\ (~input.finding_matches \/ ~input.consumer_evidence_matches)
    THEN "InvalidBinding" ELSE "none"
Result(input) == [classification |-> Classify(input), reason |-> ResultReason(input),
                  savings |-> Savings(input), input |-> input]
ConsumerPriceAccepted(input) ==
    /\ input.kind = "AWS::RDS::DBInstance"
    /\ input.source = "cur://rds"
    /\ input.deployed_resource_digest >= 0
    /\ input.period >= 0
    /\ input.stable_id \in StableIdDomain
    /\ input.finding_matches
    /\ input.consumer_evidence_matches
    /\ input.quantity = 1
    /\ PriceAuthorityValid(input)
    /\ RequiredPresent(input)
    /\ Delta(input) > 0
    /\ Delta(input) >= input.threshold
ConsumerRejected(input) == [classification |-> "not-assessed", reason |-> "InvalidBinding",
                            savings |-> 0, input |-> input]

Consume(input) ==
    LET assessed == Result(input)
    IN IF assessed.classification = "priced" /\ ConsumerPriceAccepted(input)
       THEN [classification |-> "priced", reason |-> "none", savings |-> Delta(input),
             input |-> input]
       ELSE IF assessed.classification = "priced" THEN ConsumerRejected(input) ELSE assessed
NoResult == [classification |-> "not-eligible", reason |-> "none", savings |-> 0,
             input |-> Counterexample]
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
ConsumerResultDomain == ResultDomain \cup {ConsumerRejected(i) : i \in AllInputs}

EvidencePayload(input) == <<input.connections_observed, input.lookback_days,
    input.connections, input.cpu_observed, input.cpu_p95_pct, input.memory_observed,
    input.memory_p95_used_pct, input.quantity, input.age_days>>

PublicationInputDomain == {input \in AllInputs : Consume(input).classification = "priced"}
PublicationResource(input) == <<input.account, input.region, input.kind, input.source, input.subject>>
PublicationResources == {PublicationResource(input) : input \in PublicationInputDomain}
PublicationTotalDomain == {0} \cup {Savings(i) : i \in PublicationInputDomain}
                         \cup {Savings(i) + Savings(j) : i, j \in PublicationInputDomain}

PublicationSavingsDomain == {MonthlyRateMicros, LowCpuSavingsMicros}
SeqToSet(seq) == {seq[i] : i \in 1..Len(seq)}
RECURSIVE SumSeq(_)
SumSeq(seq) == IF Len(seq) = 0 THEN 0 ELSE SumSeq(SubSeq(seq, 1, Len(seq) - 1)) + seq[Len(seq)]

VARIABLES phase, call, public_result, consumer_result, history, publication,
          publication_inputs, publication_total, publication_checks, batch_step, batch_seen, batch_key,
          batch_payload, batch_classification, batch_savings, batch_reason,
          batch_forward, batch_reverse, batch_replay,
          batch_forward_payload, batch_reverse_payload, batch_replay_payload
vars == <<phase, call, public_result, consumer_result, history, publication,
          publication_inputs, publication_total, publication_checks, batch_step, batch_seen, batch_key,
          batch_payload, batch_classification, batch_savings, batch_reason,
          batch_forward, batch_reverse, batch_replay,
          batch_forward_payload, batch_reverse_payload, batch_replay_payload>>

BatchConflictSafety ==
    /\ (Scenario = "batch" /\ batch_step > 2 => batch_forward = <<"not-assessed", "InvalidBinding", 0>>)
    /\ (Scenario = "batch" /\ batch_step > 4 => batch_reverse = <<"not-assessed", "InvalidBinding", 0>>)
    /\ (Scenario = "batch" /\ batch_step > 6 => batch_replay = <<"priced", "none", MonthlyRateMicros>>)
    /\ (batch_forward # <<>> => batch_forward = <<"not-assessed", "InvalidBinding", 0>>)
    /\ (batch_reverse # <<>> => batch_reverse = <<"not-assessed", "InvalidBinding", 0>>)
    /\ (batch_replay # <<>> => batch_replay = <<"priced", "none", MonthlyRateMicros>>)
    /\ (batch_forward # <<>> => batch_forward_payload = EvidencePayload(ConflictingZero))
    /\ (batch_reverse # <<>> => batch_reverse_payload = EvidencePayload(ConflictingZero))
    /\ (batch_forward # <<>> /\ batch_reverse # <<>> => batch_forward = batch_reverse)

BatchRecoverySafety ==
    /\ (Scenario = "batch" /\ batch_step > 2 => batch_forward = <<"not-assessed", "InvalidBinding", 0>>)
    /\ (Scenario = "batch" /\ batch_step > 4 => batch_reverse = <<"not-assessed", "InvalidBinding", 0>>)
    /\ (Scenario = "batch" /\ batch_step > 6 => batch_replay = <<"priced", "none", MonthlyRateMicros>>)
    /\ (batch_replay # <<>> => batch_replay = <<"priced", "none", MonthlyRateMicros>>)
    /\ (batch_replay # <<>> => batch_forward = <<"not-assessed", "InvalidBinding", 0>>)
    /\ (batch_replay # <<>> => batch_reverse = <<"not-assessed", "InvalidBinding", 0>>)
    /\ (batch_replay # <<>> => batch_forward_payload = EvidencePayload(ConflictingZero))
    /\ (batch_replay # <<>> => batch_reverse_payload = EvidencePayload(ConflictingZero))
    /\ (batch_replay # <<>> => batch_replay_payload = EvidencePayload(ZeroConn))
    /\ (batch_replay # <<>> => batch_payload = EvidencePayload(ZeroConn))

RetentionSafety ==
    /\ (public_result.input.age_days < public_result.input.retention_days
        => public_result.classification = "not-eligible")
    /\ (Scenario = "retention" /\ phase = "ready" /\ call = 2
        => public_result.classification = "not-eligible"
           /\ public_result.input.age_days = 29 /\ publication = <<>>)
    /\ (Scenario = "retention" /\ phase = "done" /\ call = 2
        => public_result.classification = "priced"
           /\ public_result.input.age_days = 30 /\ publication # <<>>)

PriceAuthoritySafety ==
    /\ (public_result.classification = "priced"
        => PriceAuthorityValid(public_result.input)
           /\ public_result.input.deployed_resource_digest >= 0)
    /\ (Scenario = "history" /\ phase = "done" /\ call = CallLimit
        => public_result.classification = "priced")
    /\ (publication # <<>> => \E i \in 1..Len(history): Consume(Calls[i]).classification = "priced")


CheckRank(check) == IF check = "rds.low_cpu_memory_headroom" THEN 1 ELSE 2
PositionOf(resource) == CHOOSE i \in 1..Len(publication_inputs) : publication_inputs[i] = resource
Beats(savings, check, i) ==
    \/ savings > publication[i]
    \/ (savings = publication[i] /\ CheckRank(check) < CheckRank(publication_checks[i]))

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>
    /\ publication_inputs = <<>>
    /\ publication_checks = <<>>
    /\ publication_total = 0
    /\ batch_step = 1
    /\ batch_seen = FALSE
    /\ batch_key = <<>>
    /\ batch_payload = <<>>
    /\ batch_classification = "not-assessed"
    /\ batch_savings = 0
    /\ batch_reason = "none"
    /\ batch_forward = <<>>
    /\ batch_reverse = <<>>
    /\ batch_replay = <<>>
    /\ batch_forward_payload = <<>>
    /\ batch_reverse_payload = <<>>
    /\ batch_replay_payload = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
           consumed == Consume(Calls[call])
           resource == PublicationResource(consumed.input)
           known == resource \in SeqToSet(publication_inputs)
           pos == IF known THEN PositionOf(resource) ELSE 0
           priced == consumed.classification = "priced"
           appends == priced /\ (~known \/ Scenario = "double-count")
           replaces == IF priced /\ known /\ Scenario \notin {"double-count", "first-wins"}
                       THEN Beats(consumed.savings, consumed.input.check, pos)
                       ELSE FALSE
       IN /\ public_result' = result
          /\ consumer_result' = consumed
          /\ history' = Append(history, result)
          /\ IF appends
             THEN /\ publication_inputs' = Append(publication_inputs, resource)
                  /\ publication_total' = publication_total + consumed.savings
                  /\ publication' = Append(publication, consumed.savings)
                  /\ publication_checks' = Append(publication_checks, consumed.input.check)
             ELSE IF replaces
             THEN /\ publication_inputs' = publication_inputs
                  /\ publication_total' = publication_total - publication[pos] + consumed.savings
                  /\ publication' = [publication EXCEPT ![pos] = consumed.savings]
                  /\ publication_checks' = [publication_checks EXCEPT ![pos] = consumed.input.check]
             ELSE /\ publication_inputs' = publication_inputs
                  /\ publication_total' = publication_total
                  /\ publication' = publication
                  /\ publication_checks' = publication_checks
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call
    /\ UNCHANGED <<batch_step, batch_seen,
                   batch_key, batch_payload, batch_classification, batch_savings,
                   batch_reason, batch_forward, batch_reverse, batch_replay,
                   batch_forward_payload, batch_reverse_payload,
                   batch_replay_payload>>

BatchObservation(step) ==
    CASE step = 1 -> ZeroConn
      [] step = 2 -> ConflictingZero
      [] step = 3 -> ConflictingZero
      [] step = 4 -> ZeroConn
      [] step = 5 -> ZeroConn
      [] step = 6 -> ZeroConn

BatchKey(input) == <<input.check, input.account, input.region, input.kind,
                     input.source, input.subject, input.stable_id>>

BatchObserve ==
    /\ batch_step \in 1..6
    /\ LET input == BatchObservation(batch_step)
           key == BatchKey(input)
           payload == EvidencePayload(input)
           next_payload == IF batch_payload = <<>>
                          THEN payload
                          ELSE IF input.lookback_days < batch_payload[2]
                               THEN payload ELSE batch_payload
           classification == Classify(input)
           savings == Savings(input)
       IN IF batch_step \in {1, 3, 5}
          THEN /\ batch_seen' = TRUE
               /\ batch_key' = key
               /\ batch_payload' = payload
               /\ batch_classification' = classification
               /\ batch_savings' = savings
               /\ batch_reason' = "none"
          ELSE /\ batch_seen' = batch_seen
               /\ batch_key' = batch_key
               /\ IF batch_seen /\ batch_key = key /\ batch_payload # payload
                  THEN /\ batch_classification' = "not-assessed"
                       /\ batch_savings' = 0
                       /\ batch_reason' = "InvalidBinding"
                       /\ batch_payload' = next_payload
                  ELSE /\ batch_payload' = batch_payload
                       /\ UNCHANGED <<batch_classification, batch_savings, batch_reason>>
    /\ IF batch_step = 2
       THEN batch_forward' = <<batch_classification', batch_reason', batch_savings'>>
       ELSE batch_forward' = batch_forward
    /\ IF batch_step = 4
       THEN batch_reverse' = <<batch_classification', batch_reason', batch_savings'>>
       ELSE batch_reverse' = batch_reverse
    /\ IF batch_step = 6
       THEN /\ batch_replay' = <<batch_classification', batch_reason', batch_savings'>>
            /\ batch_replay_payload' = EvidencePayload(BatchObservation(batch_step))
       ELSE /\ batch_replay' = batch_replay
            /\ batch_replay_payload' = batch_replay_payload
    /\ IF batch_step = 2
       THEN batch_forward_payload' = batch_payload'
       ELSE batch_forward_payload' = batch_forward_payload
    /\ IF batch_step = 4
       THEN batch_reverse_payload' = batch_payload'
       ELSE batch_reverse_payload' = batch_reverse_payload
    /\ batch_step' = batch_step + 1
    /\ UNCHANGED <<phase, call, public_result, consumer_result,
                   history, publication, publication_inputs, publication_total, publication_checks>>

BatchTerminal == /\ batch_step = 7 /\ UNCHANGED vars
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ BatchObserve \/ Terminal \/ BatchTerminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(history) <= CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ConsumerResultDomain
    /\ history \in Seq(ResultDomain)
    /\ publication \in Seq(PublicationSavingsDomain)
    /\ publication_checks \in Seq(Checks)
    /\ publication_inputs \in Seq(PublicationResources)
    /\ publication_total \in PublicationTotalDomain
    /\ batch_forward_payload \in {<<>>, EvidencePayload(ConflictingZero)}
    /\ batch_reverse_payload \in {<<>>, EvidencePayload(ConflictingZero)}
    /\ batch_replay_payload \in {<<>>, EvidencePayload(ZeroConn)}
    /\ batch_step \in 1..7
    /\ batch_seen \in BOOLEAN
    /\ batch_key \in {<<>>, <<ZeroConn.check, ZeroConn.account, ZeroConn.region,
                                  ZeroConn.kind, ZeroConn.source, ZeroConn.subject,
                                  ZeroConn.stable_id>>}
    /\ batch_payload \in {<<>>, EvidencePayload(ZeroConn), EvidencePayload(ConflictingZero)}
    /\ batch_classification \in Classifications
    /\ batch_savings \in {0, MonthlyRateMicros}
    /\ batch_reason \in {"none", "InvalidBinding"}
    /\ batch_forward \in {<<>>, <<"not-assessed", "InvalidBinding", 0>>}
    /\ batch_reverse \in {<<>>, <<"not-assessed", "InvalidBinding", 0>>}
    /\ batch_replay \in {<<>>, <<"priced", "none", MonthlyRateMicros>>}
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.source \in Sources
        /\ input.connections \in ConnectionsDomain
        /\ input.connections_observed \in BOOLEAN
        /\ input.cpu_observed \in BOOLEAN
        /\ input.memory_observed \in BOOLEAN
        /\ input.cpu_p95_pct \in CpuDomain
        /\ input.memory_p95_used_pct \in MemoryDomain
        /\ input.quantity \in QuantityDomain
        /\ input.finding_matches \in BOOLEAN
        /\ input.consumer_evidence_matches \in BOOLEAN
        /\ input.age_days \in AgeDomain
        /\ input.rate \in RateDomain
        /\ input.alternative_rate \in AlternativeRateDomain
        /\ input.threshold = ThresholdFor(input.check)
        /\ input.rate_unit = "USD-micros-per-db-instance-month"
        /\ input.lookback_days \in {29, 30}
        /\ input.retention_days \in RetentionDomain
        /\ input.deployed_resource_digest \in DeployedDomain
        /\ input.period \in PeriodDomain
        /\ input.stable_id \in StableIdDomain
        /\ input.price_currency = "USD"
        /\ input.price_unit \in {"Hrs", "Bytes"}
        /\ input.price_resource_bound \in BOOLEAN
        /\ input.price_region_bound \in BOOLEAN
        /\ input.price_sku_bound \in BOOLEAN
        /\ input.price_dimensions_bound \in BOOLEAN
        /\ input.price_index_sha256_nonzero \in BOOLEAN
        /\ input.price_rate_date \in 1..4
        /\ input.price_index_date \in 1..4
        /\ input.assessment_date \in 1..4
        /\ input.quantity_unit = "db instance-month"
        /\ input.subject \in SubjectDomain

EvidenceTypes ==
    /\ ZeroConn.check # LowCpu.check
    /\ ZeroConn.evidence # LowCpu.evidence
    /\ ZeroConn.subject = LowCpu.subject
    /\ ZeroConn.period # LowCpu.period
    /\ ZeroConn.connections_observed /\ ZeroConn.connections = 0
    /\ ZeroConn.cpu_p95_pct = 11 /\ ZeroConn.memory_p95_used_pct = 26
    /\ LowCpu.connections = 3
    /\ LowCpu.cpu_observed /\ LowCpu.cpu_p95_pct = 5 /\ LowCpu.memory_p95_used_pct = 20
    /\ ZeroConn.quantity = 1 /\ LowCpu.quantity = 1
    /\ NoRate.rate = Missing
    /\ NoObservation.cpu_observed = FALSE /\ NoObservation.memory_observed = FALSE
    /\ NoScope.deployed_resource_digest = Missing
    /\ NegativeAge.age_days = -1
    /\ Counterexample.connections = 3
    /\ AtThreshold.quantity = 1 /\ AtThreshold.age_days = 30
    /\ BelowThreshold.quantity = 1
    /\ ZeroConn.rate = MonthlyRateMicros
    /\ LowCpu.rate = MonthlyRateMicros
    /\ ConflictingZero.lookback_days = 29
    /\ Classify(RetainedZero) = "not-eligible"
    /\ Classify(ZeroConn) = "priced"

EligibilityIsolatesCheck ==
    /\ Classify(ZeroConn) = "priced"
    /\ Classify(LowCpu) = "priced"
    /\ Classify(CpuBoundary) = "priced"
    /\ Classify([ZeroConn EXCEPT !.check = "rds.low_cpu_memory_headroom"]) = "not-eligible"
    /\ Classify([LowCpu EXCEPT !.check = "rds.zero_connection_instance"]) = "not-eligible"
    /\ ZeroConn.check # LowCpu.check
    /\ ActiveCounterexample(Counterexample)
    /\ Classify(Counterexample) = "not-eligible"
    /\ Classify(ConflictingZero) = "not-assessed"
    /\ Classify(AltNotCheaper) = "not-eligible"
    /\ Classify(NoScope) = "not-assessed"
    /\ Classify(ZeroQuantity) = "not-assessed"
    /\ Classify(NegativeQuantity) = "not-assessed"
    /\ Classify(InflatedQuantity) = "not-assessed"
    /\ ResultReason(InflatedQuantity) = "InvalidQuantity"
    /\ Savings(InflatedQuantity) = 0
    /\ Classify([Counterexample EXCEPT !.quantity = 2]) = "not-eligible"
    /\ \A input \in AllInputs:
           Classify(input) = "priced" =>
               Eligible(input) /\ ~ActiveCounterexample(input)

ThresholdEitherSide ==
    /\ Delta(BelowThreshold) = MonthlyRateMicros - 1
    /\ BelowThreshold.threshold = MonthlyRateMicros
    /\ Classify(BelowThreshold) = "below-threshold"
    /\ Delta(AtThreshold) = MonthlyRateMicros
    /\ AtThreshold.threshold = MonthlyRateMicros
    /\ Classify(AtThreshold) = "priced"
    /\ \A input \in AllInputs:
           Classify(input) = "priced" <=>
               (Eligible(input) /\ ~ActiveCounterexample(input)
                /\ RequiredPresent(input) /\ input.age_days >= input.retention_days
                /\ input.finding_matches /\ input.consumer_evidence_matches
                /\ Delta(input) > 0 /\ Delta(input) >= input.threshold)

NotAssessedHasNoSavings ==
    /\ Classify(NoRate) = "not-assessed"
    /\ Classify(NoObservation) = "not-assessed"
    /\ Classify(NoScope) = "not-assessed"
    /\ Classify(NoMatchingFinding) = "not-assessed"
    /\ Result(NoMatchingFinding).reason = "InvalidBinding"
    /\ Classify(NoConsumerEvidence) = "not-assessed"
    /\ Result(NoConsumerEvidence).reason = "InvalidBinding"
    /\ Classify(InflatedQuantity) = "not-assessed"
    /\ Classify(ZeroQuantity) = "not-assessed"
    /\ Classify(NegativeQuantity) = "not-assessed"
    /\ Classify(ZeroDigest) = "not-assessed"
    /\ \A input \in AllInputs: Classify(input) = "not-assessed" => Savings(input) = 0
    /\ \A input \in AllInputs: Classify(input) # "priced" \/ Savings(input) > 0
    /\ Savings(ZeroQuantity) = 0 /\ Savings(NegativeQuantity) = 0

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
    /\ (Len(history) > 0 => consumer_result = Consume(Calls[Len(history)]))
    /\ (consumer_result.classification = "priced" =>
        public_result.classification = "priced" /\ consumer_result.savings = public_result.savings)

NoUnverifiedPublication ==
    /\ (publication # <<>> => \A i \in 1..Len(publication): publication[i] > 0)
    /\ (phase = "ready" /\ call = 1 => publication = <<>> /\ publication_total = 0)
    /\ \A i \in 1..Len(publication_inputs): \E input \in PublicationInputDomain: PublicationResource(input) = publication_inputs[i]

PublicationAccountingSafety ==
    /\ Cardinality(SeqToSet(publication_inputs)) = Len(publication_inputs)
    /\ Len(publication) = Len(publication_inputs)
    /\ Len(publication_checks) = Len(publication)
    /\ publication_total = SumSeq(publication)
    /\ (publication_total = 0 <=> publication = <<>>)
    /\ (Scenario = "happy" /\ phase = "done"
        => publication_inputs = <<PublicationResource(ZeroConn)>>
           /\ publication = <<MonthlyRateMicros>>
           /\ publication_total = MonthlyRateMicros)
    /\ (Scenario = "history" /\ phase = "done"
        => publication_inputs = <<PublicationResource(ZeroConn)>>
           /\ publication = <<MonthlyRateMicros>>
           /\ publication_total = MonthlyRateMicros)

PublishedAs(k, resource) == Consume(Calls[k]).classification = "priced" /\ PublicationResource(Consume(Calls[k]).input) = resource
PricedPublishedFor(resource) == {Consume(Calls[j]).savings : j \in {k \in 1..Len(history) : PublishedAs(k, resource)}}
PublishedMax(resource) == CHOOSE s \in PricedPublishedFor(resource) : \A t \in PricedPublishedFor(resource) : s >= t
PublicationMaxRule == \A i \in 1..Len(publication_inputs) : publication[i] = PublishedMax(publication_inputs[i])
LowCpuSavingsIsBaselineMinusAlternative ==
    \A k \in 1..Len(history) :
        LET r == history[k] IN
        (r.input.check = "rds.low_cpu_memory_headroom" /\ r.classification = "priced")
            => r.savings = r.input.rate - r.input.alternative_rate

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ Classify(CpuBoundary) = "priced"
    /\ history[1] = Result(ZeroConn) /\ history[1].savings = MonthlyRateMicros
    /\ history[1].input.check = "rds.zero_connection_instance"
    /\ history[2] = Result(LowCpu) /\ history[2].savings = LowCpuSavingsMicros
    /\ history[2].input.check = "rds.low_cpu_memory_headroom"
    /\ public_result = history[2] /\ consumer_result = Consume(LowCpu)
    /\ publication_inputs = <<PublicationResource(ZeroConn)>>
    /\ publication = <<MonthlyRateMicros>>
    /\ publication_total = MonthlyRateMicros

DistinctResourceAccountingWitness ==
    /\ Scenario = "accounting" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ PublicationResource(ZeroConn) # PublicationResource(OtherSubjectLowCpu)
    /\ publication_inputs = <<PublicationResource(ZeroConn), PublicationResource(OtherSubjectLowCpu)>>
    /\ publication = <<MonthlyRateMicros, LowCpuSavingsMicros>>
    /\ publication_total = MonthlyRateMicros + LowCpuSavingsMicros

OverlapWitness ==
    /\ Scenario = "overlap" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(LowCpu) /\ history[1].savings = LowCpuSavingsMicros
    /\ history[2] = Result(ZeroConn) /\ history[2].savings = MonthlyRateMicros
    /\ publication_inputs = <<PublicationResource(ZeroConn)>>
    /\ publication = <<MonthlyRateMicros>>
    /\ publication_checks = <<"rds.zero_connection_instance">>
    /\ publication_total = MonthlyRateMicros

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 11
    /\ history[1] = Result(ZeroConn) /\ history[1].classification = "priced"
    /\ history[1].savings = MonthlyRateMicros
    /\ SignalClassification(NoConsumerEvidence) = "priced"
    /\ Classify(NoConsumerEvidence) = "not-assessed"
    /\ Result(NoConsumerEvidence).classification = "not-assessed"
    /\ history[2] = Result(NoConsumerEvidence)
    /\ history[2].reason = "InvalidBinding" /\ history[2].savings = 0
    /\ history[3] = Result(NoRate) /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(NoObservation) /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = Result(NoScope) /\ history[5].classification = "not-assessed"
    /\ history[5].savings = 0
    /\ history[6] = Result(Counterexample) /\ history[6].classification = "not-eligible"
    /\ history[6].savings = 0
    /\ history[7] = Result(NoPriceAuthority) /\ history[7].classification = "not-assessed"
    /\ history[8] = Result(WrongPriceUnit) /\ history[8].classification = "not-assessed"
    /\ history[9] = Result(FuturePrice) /\ history[9].classification = "not-assessed"
    /\ history[9].savings = 0
    /\ history[10] = Result(ZeroDigest) /\ history[10].classification = "not-assessed"
    /\ history[10].savings = 0
    /\ history[11] = Result(ZeroConn) /\ history[11].classification = "priced"
    /\ history[11].savings = MonthlyRateMicros
    /\ public_result = history[11] /\ consumer_result = Consume(ZeroConn)
    /\ publication = <<MonthlyRateMicros>>
    /\ publication_inputs = <<PublicationResource(ZeroConn)>>
    /\ publication_total = MonthlyRateMicros

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(BelowThreshold) /\ history[1].classification = "below-threshold"
    /\ history[1].savings = 0
    /\ Delta(BelowThreshold) = MonthlyRateMicros - 1
    /\ history[2] = Result(AtThreshold) /\ history[2].classification = "priced"
    /\ history[2].savings = MonthlyRateMicros
    /\ Delta(AtThreshold) = MonthlyRateMicros
    /\ history[3] = Result(Counterexample) /\ history[3].classification = "not-eligible"
    /\ publication = <<MonthlyRateMicros>>
    /\ publication_inputs = <<PublicationResource(AtThreshold)>>
    /\ publication_total = MonthlyRateMicros

PriceAuthorityValidForInput(input) ==
    PriceAuthorityValid(input)
    /\ input.price_region_bound
    /\ input.price_resource_bound
    /\ input.kind = "AWS::RDS::DBInstance"
    /\ input.source = "cur://rds"

EvidenceValid(evidence) == RequiredPresent(evidence)

SavingsPublished(evidence, authority) ==
    EvidenceValid(evidence)
    /\ PriceAuthorityValid(authority)
    /\ evidence.quantity = 1
    /\ evidence.quantity_unit = "db instance-month"
    /\ evidence.price_unit = "Hrs"
    /\ PriceAuthorityValidForInput(evidence)

THEOREM PublicationRequiresBoundCurrentPrice ==
    \A evidence, authority : SavingsPublished(evidence, authority)
        => PriceAuthorityValid(authority)

BatchTransitionWitness ==
    /\ Scenario = "batch"
    /\ batch_step = 7
    /\ batch_forward = <<"not-assessed", "InvalidBinding", 0>>
    /\ batch_reverse = <<"not-assessed", "InvalidBinding", 0>>
    /\ batch_replay = <<"priced", "none", MonthlyRateMicros>>
    /\ BatchObservation(1) = ZeroConn
    /\ BatchObservation(2) = ConflictingZero
    /\ BatchObservation(3) = ConflictingZero
    /\ BatchObservation(4) = ZeroConn
    /\ BatchObservation(5) = ZeroConn
    /\ BatchObservation(6) = ZeroConn

BatchRecoveryWitness ==
    /\ BatchTransitionWitness
    /\ batch_payload = EvidencePayload(ZeroConn)
    /\ batch_classification = "priced"
    /\ batch_reason = "none"
    /\ batch_savings = MonthlyRateMicros
    /\ batch_key = BatchKey(ZeroConn)
    /\ batch_forward_payload = EvidencePayload(ConflictingZero)
    /\ batch_reverse_payload = EvidencePayload(ConflictingZero)
    /\ batch_replay_payload = EvidencePayload(ZeroConn)

RetentionWitness ==
    /\ Scenario = "retention"
    /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(RetainedZero)
    /\ history[1].classification = "not-eligible" /\ history[1].savings = 0
    /\ history[2] = Result(RetentionEligible)
    /\ history[2].classification = "priced"
    /\ history[2].savings = MonthlyRateMicros
    /\ public_result = history[2] /\ consumer_result = history[2]
    /\ publication = <<MonthlyRateMicros>>
RecoveryNoStalePublication ==
    /\ Scenario = "history"
    /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 11
    /\ history[2] = Result(NoConsumerEvidence)
    /\ SignalClassification(NoConsumerEvidence) = "priced"
    /\ history[2].classification = "not-assessed"
    /\ history[2].reason = "InvalidBinding" /\ history[2].savings = 0
    /\ history[3] = Result(NoRate)
    /\ history[3].classification = "not-assessed" /\ history[3].savings = 0
    /\ history[11] = Result(ZeroConn) /\ history[11].classification = "priced"
    /\ history[11].savings = MonthlyRateMicros
    /\ public_result = history[11] /\ consumer_result = Consume(ZeroConn)
    /\ publication = <<MonthlyRateMicros>>

NotReachedHappy == ~HappyWitness
NotReachedAccounting == ~DistinctResourceAccountingWitness
NotReachedOverlap == ~OverlapWitness
NotReachedFailure == ~FailureWitness
NotReachedRecovery == ~RecoveryNoStalePublication
NotReachedEdge == ~EdgeWitness
NotReachedBatchConflict == ~BatchTransitionWitness
NotReachedBatchRecovery == ~BatchRecoveryWitness
NotReachedRetention == ~RetentionWitness
====
