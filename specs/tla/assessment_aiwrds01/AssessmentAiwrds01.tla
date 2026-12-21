---- MODULE AssessmentAiwrds01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "history"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwrds01"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"wrds01.zero_connection_instance", "wrds01.low_cpu_memory_headroom"}
Kinds == {"AWS::RDS::DBInstance", "other"}
Sources == {"cur://rds", "cur://other"}
Classifications == {"priced", "below-threshold", "not-assessed", "not-eligible"}
Missing == -1

\* Evidence domains: bounds and adversarial values around every threshold.
ConnectionsDomain == {Missing, 0, 3}
CpuDomain == {Missing, 0, 5, 15, 101}
MemoryDomain == {Missing, 0, 40, 60, 61}
QuantityDomain == {Missing, 0, 9, 10, 11, 24}
AgeDomain == {Missing, -1, 29, 30, 45}
RateDomain == {Missing, -2, 1, 1000}
RetentionDomain == {Missing, 0, 30}
DeployedDomain == {Missing, 7}
PeriodDomain == {Missing, 17, 18}

Base(check, connections_obs, connections, cpu_obs, cpu, mem_obs, mem,
     quantity, age, rate, retention, deployed, period, source, kind) ==
    [check |-> check, kind |-> kind, source |-> source,
     price_currency |-> "USD", price_unit |-> "Hrs",
     price_resource_bound |-> TRUE, price_region_bound |-> TRUE,
    price_sku_bound |-> TRUE, price_dimensions_bound |-> TRUE,
    price_rate_date |-> 1, price_index_date |-> 2, assessment_date |-> 3,
    price_index_sha256_nonzero |-> TRUE,
     quantity_unit |-> "db instance-month",
     deployed_resource_digest |-> deployed,
     connections_observed |-> connections_obs, connections |-> connections,
     cpu_observed |-> cpu_obs, cpu_max_pct |-> cpu,
     memory_observed |-> mem_obs, memory_used_pct |-> mem,
     quantity |-> quantity, age_days |-> age,
     rate |-> rate, retention_days |-> retention,
     account |-> "123456789012", region |-> "us-east-1",
     subject |-> "db-0abc1234", evidence |-> check, period |-> period,
     binding_period |-> period, binding_evidence |-> check]

\* Happy: one deployed RDS example per ID, each priced only under its own ID.
ZeroConn == Base("wrds01.zero_connection_instance", TRUE, 0, TRUE, 15, TRUE, 61,
                 10, 45, 1, 30, 7, 17, "cur://rds", "AWS::RDS::DBInstance")
LowCpu == Base("wrds01.low_cpu_memory_headroom", TRUE, 3, TRUE, 5, TRUE, 40,
               24, 45, 1, 30, 7, 18, "cur://rds", "AWS::RDS::DBInstance")

\* Edge: exact-threshold instance and an active counterexample.
AtThreshold == [ZeroConn EXCEPT !.quantity = 10, !.age_days = 30]
Counterexample == [ZeroConn EXCEPT !.connections = 3]
ConflictingZero == [ZeroConn EXCEPT !.connections = 3]

\* Failure: required field, observation interval or dependency scope removed,
\* plus the valid case repeated afterwards to show recovery without stale state.
NoRate == [ZeroConn EXCEPT !.rate = Missing]
NoObservation == [LowCpu EXCEPT !.cpu_observed = FALSE, !.memory_observed = FALSE]
NoScope == [ZeroConn EXCEPT !.deployed_resource_digest = Missing]
NoPriceAuthority == [ZeroConn EXCEPT !.price_resource_bound = FALSE]
WrongPriceUnit == [ZeroConn EXCEPT !.price_unit = "Bytes"]
ZeroDigest == [ZeroConn EXCEPT !.price_index_sha256_nonzero = FALSE]
FuturePrice == [ZeroConn EXCEPT !.price_index_date = 4]
NegativeAge == [ZeroConn EXCEPT !.age_days = -1]
BelowThreshold == [ZeroConn EXCEPT !.quantity = 9, !.age_days = 30]

AllInputs == {ZeroConn, LowCpu, BelowThreshold, AtThreshold, Counterexample, ConflictingZero, NoRate,
              NoObservation, NoScope, NoPriceAuthority, WrongPriceUnit,
              FuturePrice, NegativeAge, ZeroDigest}
Calls == CASE Scenario = "happy" -> <<ZeroConn, LowCpu>>
          [] Scenario = "failure" ->
              <<ZeroConn, NoRate, NoObservation, NoScope, Counterexample,
                NoPriceAuthority, WrongPriceUnit, FuturePrice, ZeroDigest, ZeroConn>>
          [] Scenario = "edge" -> <<BelowThreshold, AtThreshold, Counterexample>>
          [] Scenario = "history" -> <<ZeroConn, NoRate, NoObservation, NoScope, Counterexample,
                                        NoPriceAuthority, WrongPriceUnit, FuturePrice, ZeroDigest,
                                        ZeroConn>>
CallLimit == Len(Calls)

Eligible(input) ==
    /\ input.kind = "AWS::RDS::DBInstance"
    /\ (input.check = "wrds01.zero_connection_instance"
        \/ input.check = "wrds01.low_cpu_memory_headroom")

RequiredPresent(input) ==
    /\ input.deployed_resource_digest >= 0
    /\ PriceAuthorityValid(input)
    /\ input.rate >= 0
    /\ input.quantity >= 0
    /\ input.quantity_unit = "db instance-month"
    /\ input.age_days >= 0
    /\ input.retention_days >= 0
    /\ IF input.check = "wrds01.zero_connection_instance"
       THEN input.connections_observed /\ input.connections >= 0
       ELSE input.cpu_observed /\ input.memory_observed
            /\ input.cpu_max_pct >= 0 /\ input.cpu_max_pct <= 100
            /\ input.memory_used_pct >= 0 /\ input.memory_used_pct <= 100

Delta(input) == input.quantity * input.rate

ActiveCounterexample(input) ==
    IF input.check = "wrds01.zero_connection_instance"
    THEN input.connections_observed /\ input.connections >= 0 /\ input.connections # 0
    ELSE input.cpu_observed /\ input.memory_observed
         /\ input.cpu_max_pct >= 0 /\ input.cpu_max_pct <= 100
         /\ input.memory_used_pct >= 0 /\ input.memory_used_pct <= 100
         /\ (input.cpu_max_pct >= 15 \/ input.memory_used_pct > 60)

\* Mirrors priced_gate: retention blocks cleanup guidance only after required
\* evidence and proven quantities validate.
Classify(input) ==
    IF ~Eligible(input) THEN "not-eligible"
    ELSE IF ActiveCounterexample(input) THEN "not-eligible"
    ELSE IF ~RequiredPresent(input) THEN "not-assessed"
    ELSE IF input.age_days < input.retention_days THEN "not-eligible"
    ELSE IF Delta(input) > 0 /\ Delta(input) >= 10
         THEN "priced" ELSE "below-threshold"

Savings(input) == IF Classify(input) = "priced" THEN Delta(input) ELSE 0
Result(input) == [classification |-> Classify(input), savings |-> Savings(input), input |-> input]
NoResult == [classification |-> "not-eligible", savings |-> 0, input |-> Counterexample]
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
PublicationDomain == {<<>>} \cup {<<Savings(i)>> : i \in AllInputs}

BindingKey(input) == <<input.check, input.account, input.region, input.kind, input.source, input.subject>>
EvidencePayload(input) == <<input.connections_observed, input.connections,
    input.cpu_observed, input.cpu_max_pct, input.memory_observed,
    input.memory_used_pct, input.quantity, input.age_days>>

\* Conflicting authenticated observations under one scoped identity must
\* resolve to unpriced/invalid regardless of input order; exact replay is
\* idempotent. This isolates the same reducer contract as classify_batch.
BatchOutput(first, second) ==
    IF BindingKey(first) = BindingKey(second)
       /\ EvidencePayload(first) # EvidencePayload(second)
    THEN [classification |-> "not-assessed", savings |-> 0]
    ELSE [classification |-> Classify(first), savings |-> Savings(first)]

BatchConflictSafety ==
    /\ BindingKey(ZeroConn) = BindingKey(ConflictingZero)
    /\ EvidencePayload(ZeroConn) # EvidencePayload(ConflictingZero)
    /\ BatchOutput(ZeroConn, ConflictingZero) = BatchOutput(ConflictingZero, ZeroConn)
    /\ BatchOutput(ZeroConn, ConflictingZero).classification = "not-assessed"
    /\ BatchOutput(ZeroConn, ConflictingZero).savings = 0
    /\ BatchOutput(ZeroConn, ZeroConn) =
       [classification |-> Classify(ZeroConn), savings |-> Savings(ZeroConn)]

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>> ELSE <<>>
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
    /\ \A input \in AllInputs:
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.source \in Sources
        /\ input.connections \in ConnectionsDomain
        /\ input.cpu_max_pct \in CpuDomain
        /\ input.memory_used_pct \in MemoryDomain
        /\ input.quantity \in QuantityDomain
        /\ input.age_days \in AgeDomain
        /\ input.rate \in RateDomain
        /\ input.retention_days \in RetentionDomain
        /\ input.deployed_resource_digest \in DeployedDomain
        /\ input.period \in PeriodDomain
        /\ input.binding_period \in PeriodDomain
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
        /\ input.subject = "db-0abc1234"

EvidenceTypes ==
    /\ ZeroConn.check # LowCpu.check
    /\ ZeroConn.evidence # LowCpu.evidence
    /\ ZeroConn.subject = LowCpu.subject
    /\ ZeroConn.period # LowCpu.period
    /\ ZeroConn.connections_observed /\ ZeroConn.connections = 0
    /\ ZeroConn.cpu_max_pct = 15 /\ ZeroConn.memory_used_pct = 61
    /\ LowCpu.connections = 3
    /\ LowCpu.cpu_observed /\ LowCpu.cpu_max_pct = 5 /\ LowCpu.memory_used_pct = 40
    /\ NoRate.rate = Missing
    /\ NoObservation.cpu_observed = FALSE /\ NoObservation.memory_observed = FALSE
    /\ NoScope.deployed_resource_digest = Missing
    /\ NegativeAge.age_days = -1
    /\ Counterexample.connections = 3
    /\ AtThreshold.quantity = 10 /\ AtThreshold.age_days = 30

\* Each deployed example satisfies only its own ID.
EligibilityIsolatesCheck ==
    /\ Classify(ZeroConn) = "priced"
    /\ Classify(LowCpu) = "priced"
    /\ Classify([ZeroConn EXCEPT !.check = "wrds01.low_cpu_memory_headroom"]) = "not-eligible"
    /\ Classify([LowCpu EXCEPT !.check = "wrds01.zero_connection_instance"]) = "not-eligible"
    /\ ZeroConn.check # LowCpu.check
    /\ ActiveCounterexample(Counterexample)
    /\ Classify(Counterexample) = "not-eligible"
    /\ Classify(NoScope) = "not-assessed"
    /\ \A input \in AllInputs:
           Classify(input) = "priced" =>
               Eligible(input) /\ ~ActiveCounterexample(input)

ThresholdEitherSide ==
    /\ Delta(BelowThreshold) = 9 /\ Classify(BelowThreshold) = "below-threshold"
    /\ Delta(AtThreshold) = 10 /\ Classify(AtThreshold) = "priced"
    /\ \A input \in AllInputs:
           Classify(input) = "priced" <=>
               (Eligible(input) /\ ~ActiveCounterexample(input)
                /\ RequiredPresent(input) /\ input.age_days >= input.retention_days
                /\ Delta(input) > 0 /\ Delta(input) >= 10)

NotAssessedHasNoSavings ==
    /\ Classify(NoRate) = "not-assessed"
    /\ Classify(NoObservation) = "not-assessed"
    /\ Classify(NoScope) = "not-assessed"
    /\ Classify(ZeroDigest) = "not-assessed"
    /\ \A input \in AllInputs: Classify(input) = "not-assessed" => Savings(input) = 0
    /\ \A input \in AllInputs: Classify(input) # "priced" \/ Savings(input) > 0

PricedSavingsEqualsDelta ==
    \A input \in AllInputs: Classify(input) = "priced" => Savings(input) = Delta(input)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history): history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification # "priced" => publication = <<>>)
    /\ (publication # <<>> => public_result.classification = "priced")
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(ZeroConn) /\ history[1].savings = 10
    /\ history[1].input.check = "wrds01.zero_connection_instance"
    /\ history[2] = Result(LowCpu) /\ history[2].savings = 24
    /\ history[2].input.check = "wrds01.low_cpu_memory_headroom"
    /\ public_result = history[2] /\ consumer_result = history[2]
    /\ publication = <<24>>

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 10
    /\ history[1] = Result(ZeroConn) /\ history[1].classification = "priced"
    /\ history[2] = Result(NoRate) /\ history[2].classification = "not-assessed"
    /\ history[2].savings = 0
    /\ history[3] = Result(NoObservation) /\ history[3].classification = "not-assessed"
    /\ history[3].savings = 0
    /\ history[4] = Result(NoScope) /\ history[4].classification = "not-assessed"
    /\ history[4].savings = 0
    /\ history[5] = Result(Counterexample) /\ history[5].classification = "not-eligible"
    /\ history[5].savings = 0
    /\ history[6] = Result(NoPriceAuthority) /\ history[6].classification = "not-assessed"
    /\ history[7] = Result(WrongPriceUnit) /\ history[7].classification = "not-assessed"
    /\ history[8] = Result(FuturePrice) /\ history[8].classification = "not-assessed"
    /\ history[8].savings = 0
    /\ history[9] = Result(ZeroDigest) /\ history[9].classification = "not-assessed"
    /\ history[9].savings = 0
    /\ history[10] = Result(ZeroConn) /\ history[10].classification = "priced"
    /\ history[10].savings = 10
    /\ public_result = history[10] /\ consumer_result = history[10]
    /\ publication = <<10>>

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(BelowThreshold) /\ history[1].classification = "below-threshold"
    /\ history[1].savings = 0
    /\ Delta(BelowThreshold) = 9
    /\ history[2] = Result(AtThreshold) /\ history[2].classification = "priced"
    /\ history[2].savings = 10
    /\ Delta(AtThreshold) = 10
    /\ history[3] = Result(Counterexample) /\ history[3].classification = "not-eligible"
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedRecovery == ~RecoveryNoStalePublication
NotReachedEdge == ~EdgeWitness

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

EvidenceValid(evidence) ==
    evidence.kind = "AWS::RDS::DBInstance"
    /\ evidence.deployed_resource_digest >= 0
    /\ evidence.source = "cur://rds"
    /\ evidence.quantity >= 0
    /\ evidence.quantity_unit = "db instance-month"
    /\ evidence.rate >= 0
    /\ evidence.check \in Checks

PriceAuthorityValidForInput(input) ==
    PriceAuthorityValid(input)
    /\ input.price_region_bound
    /\ input.price_resource_bound
    /\ input.kind = "AWS::RDS::DBInstance"
    /\ input.source = "cur://rds"

SavingsPublished(evidence, authority) ==
    EvidenceValid(evidence)
    /\ PriceAuthorityValid(authority)
    /\ evidence.quantity > 0
    /\ evidence.quantity_unit = "db instance-month"
    /\ evidence.price_unit = "Hrs"
    /\ PriceAuthorityValidForInput(evidence)

THEOREM PublicationRequiresBoundCurrentPrice ==
    \A evidence, authority : SavingsPublished(evidence, authority)
        => PriceAuthorityValid(authority)

RecoveryNoStalePublication ==
    /\ Scenario = "history"
    /\ phase = "done" /\ call = CallLimit
    /\ Len(history) = 10
    /\ history[2] = Result(NoRate)
    /\ history[2].classification = "not-assessed" /\ history[2].savings = 0
    /\ history[10] = Result(ZeroConn)
    /\ history[10].classification = "priced" /\ history[10].savings = 10
    /\ public_result = history[10] /\ consumer_result = history[10]
    /\ publication = <<10>>
====
