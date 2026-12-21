---- MODULE AssessmentWother01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "active", "combined"}
ASSUME Scenario \in Scenarios

CacheCheck == "wother01.idle_elasticache_cluster"
RedshiftCheck == "wother01.idle_redshift_cluster"
UnpricedReason == "no-proven-billable-quantity"
Lookback == 30
DayMs == 86400000
WindowStart == 1000000000

Cases == {
    "cache-idle", "cache-active", "cache-partial", "cache-duplicate",
    "cache-wrong-unit", "cache-protected", "cache-retained", "cache-recovered",
    "cache-bad-lookback", "cache-unsupported", "cache-missing-node",
    "cache-gap", "cache-duplicate-time", "cache-out-of-window",
    "redshift-idle", "redshift-cpu-active", "redshift-connection-active",
    "redshift-partial-cpu", "redshift-partial-connections",
    "redshift-node-scoped", "redshift-wrong-metric", "redshift-wrong-unit",
    "redshift-scope-mismatch", "redshift-protected", "redshift-retained",
    "redshift-bad-lookback", "redshift-missing-connections", "redshift-protected-missing",
    "redshift-gap", "redshift-duplicate-time", "redshift-out-of-window"
}

CheckOf(case) ==
    IF case \in {"cache-idle", "cache-active", "cache-partial", "cache-duplicate",
                 "cache-wrong-unit", "cache-protected", "cache-retained", "cache-recovered",
                 "cache-bad-lookback", "cache-unsupported", "cache-missing-node",
                 "cache-gap", "cache-duplicate-time", "cache-out-of-window"}
    THEN CacheCheck ELSE RedshiftCheck

IdleCases == {"cache-idle", "redshift-idle"}
CacheCases == {"cache-idle", "cache-active", "cache-partial", "cache-duplicate",
               "cache-wrong-unit", "cache-protected", "cache-retained", "cache-recovered",
               "cache-bad-lookback", "cache-unsupported", "cache-missing-node",
               "cache-gap", "cache-duplicate-time", "cache-out-of-window"}
SubjectOf(case) == IF case \in CacheCases THEN "cache-1" ELSE "redshift-1"
ActiveCases == {"cache-active", "redshift-cpu-active", "redshift-connection-active"}
RecoveryCases == {"cache-recovered"}
ProtectedCases == {"cache-protected", "redshift-protected", "redshift-protected-missing"}
RetainedCases == {"cache-retained", "redshift-retained"}
InvalidCases == {"cache-partial", "cache-duplicate", "cache-wrong-unit",
                 "cache-bad-lookback", "cache-missing-node", "redshift-partial-cpu",
                 "redshift-partial-connections", "redshift-node-scoped",
    "redshift-wrong-metric", "redshift-wrong-unit", "redshift-scope-mismatch",
                 "redshift-bad-lookback", "redshift-missing-connections",
    "cache-gap", "cache-duplicate-time", "cache-out-of-window", "redshift-gap",
    "redshift-duplicate-time", "redshift-out-of-window"}
UnsupportedCases == {"cache-unsupported"}

SampleValues(case, signal) ==
    [i \in 1..Lookback |-> IF i = 1 /\
        (case = "cache-active" /\ signal = "cache" \/
         case = "redshift-cpu-active" /\ signal = "cpu" \/
         case = "redshift-connection-active" /\ signal = "connections")
        THEN 1 ELSE 0]

SampleTimestamps(case, signal) ==
    [i \in 1..(IF (case = "cache-partial" /\ signal = "cache") \/
                   (case = "redshift-partial-cpu" /\ signal = "cpu") \/
                   (case = "redshift-partial-connections" /\ signal = "connections")
               THEN 29 ELSE Lookback) |->
        WindowStart + (i - 1) * DayMs
        + (IF case \in {"cache-gap", "redshift-gap"} /\ i = 2 THEN 1
           ELSE IF case \in {"cache-duplicate-time", "redshift-duplicate-time"} /\ i = 2 THEN -DayMs
           ELSE IF case \in {"cache-out-of-window", "redshift-out-of-window"} /\ i = 1 THEN -DayMs
           ELSE 0)]

CacheNode(case, index) ==
    [id |-> IF case = "cache-duplicate" /\ index = 2 THEN "node-a"
            ELSE IF index = 1 THEN "node-a" ELSE "node-b",
     namespace |-> "AWS/ElastiCache",
     metric |-> "ProcessedCommands",
     unit |-> IF case = "cache-wrong-unit" THEN "Bytes" ELSE "Count",
     statistic |-> "Sum",
     scope |-> "CacheNode",
     scope_id |-> IF index = 1 THEN "node-a" ELSE "node-b",
     present |-> TRUE,
     owner_cluster_id |-> "cache-1",
     region_id |-> "us-east-1",
     samples |-> IF case = "cache-partial"
                  THEN [i \in 1..29 |-> 0]
                  ELSE SampleValues(case, "cache"),
     timestamps |-> SampleTimestamps(case, "cache"),
     idle_threshold |-> 0]

CacheInput(case) ==
    [engine_supported |-> case # "cache-unsupported",
     protected |-> case = "cache-protected",
     retained |-> case = "cache-retained",
     cluster_id |-> "cache-1",
     region_id |-> "us-east-1",
     window_start_ms |-> WindowStart,
     lookback |-> IF case = "cache-bad-lookback" THEN 29 ELSE Lookback,
     expected_nodes |-> {"node-a", "node-b"},
     nodes |-> IF case = "cache-missing-node" THEN <<CacheNode(case, 1)>>
               ELSE <<CacheNode(case, 1), CacheNode(case, 2)>>]

RedshiftSeries(case, signal) ==
    [namespace |-> "AWS/Redshift",
     metric |-> IF case = "redshift-wrong-metric" /\ signal = "cpu" THEN "NetworkTransmitThroughput"
                ELSE IF signal = "cpu" THEN "CPUUtilization" ELSE "DatabaseConnections",
     unit |-> IF case = "redshift-wrong-unit" /\ signal = "cpu" THEN "Bytes"
              ELSE IF signal = "cpu" THEN "Percent" ELSE "Count",
     statistic |-> IF signal = "cpu" THEN "Maximum" ELSE "Maximum",
     scope |-> IF case = "redshift-node-scoped" THEN "Node" ELSE "Cluster",
     scope_id |-> IF case = "redshift-scope-mismatch" /\ signal = "connections" THEN "another-cluster" ELSE "redshift-1",
     owner_cluster_id |-> "redshift-1",
     region_id |-> "us-east-1",
     present |-> ~(case \in {"redshift-missing-connections", "redshift-protected-missing"}
                  /\ signal = "connections"),
     samples |-> IF (case = "redshift-partial-cpu" /\ signal = "cpu") \/
                     (case = "redshift-partial-connections" /\ signal = "connections")
                  THEN [i \in 1..29 |-> 0]
                  ELSE SampleValues(case, signal),
     timestamps |-> SampleTimestamps(case, signal),
     idle_threshold |-> 0]

RedshiftInput(case) ==
    [cluster_id |-> "redshift-1",
     region_id |-> "us-east-1",
     window_start_ms |-> WindowStart,
     protected |-> case \in {"redshift-protected", "redshift-protected-missing"},
     retained |-> case = "redshift-retained",
     lookback |-> IF case = "redshift-bad-lookback" THEN 29 ELSE Lookback,
     cpu |-> RedshiftSeries(case, "cpu"),
     connections |-> RedshiftSeries(case, "connections")]

SeriesValid(series, namespace, metric, unit, statistic, scope, scope_id, cluster, region,
            window_start) ==
    /\ series.namespace = namespace
    /\ series.metric = metric
    /\ series.unit = unit
    /\ series.statistic = statistic
    /\ series.scope = scope
    /\ series.scope_id = scope_id
    /\ series.owner_cluster_id = cluster
    /\ series.region_id = region
    /\ series.present
    /\ DOMAIN series.samples = 1..Lookback
    /\ Cardinality(DOMAIN series.samples) = Lookback
    /\ DOMAIN series.timestamps = DOMAIN series.samples
    /\ \A i \in DOMAIN series.samples :
         series.timestamps[i] = window_start + (i - 1) * DayMs
         /\ window_start <= series.timestamps[i]
         /\ series.timestamps[i] < window_start + Lookback * DayMs
    /\ series.timestamps[1] = window_start
    /\ series.timestamps[Lookback] = window_start + (Lookback - 1) * DayMs

CacheValid(input) ==
    /\ input.lookback = Lookback
    /\ Cardinality({node.id : node \in Range(input.nodes)}) = Len(input.nodes)
    /\ {node.id : node \in Range(input.nodes)} = input.expected_nodes
    /\ \A node \in Range(input.nodes) :
        /\ node.owner_cluster_id = input.cluster_id
        /\ node.region_id = input.region_id
        /\ SeriesValid(node, "AWS/ElastiCache", "ProcessedCommands", "Count", "Sum", "CacheNode",
                       node.id, input.cluster_id, input.region_id, input.window_start_ms)

RedshiftValid(input) ==
    /\ input.lookback = Lookback
    /\ SeriesValid(input.cpu, "AWS/Redshift", "CPUUtilization", "Percent", "Maximum", "Cluster",
                   input.cluster_id, input.cluster_id, input.region_id, input.window_start_ms)
    /\ SeriesValid(input.connections, "AWS/Redshift", "DatabaseConnections", "Count", "Maximum", "Cluster",
                   input.cluster_id, input.cluster_id, input.region_id, input.window_start_ms)

ClassifyCache(input) ==
    IF ~input.engine_supported THEN "not-eligible"
    ELSE IF input.protected \/ input.retained THEN "not-eligible"
    ELSE IF ~CacheValid(input) THEN "not-assessed"
    ELSE IF \A node \in Range(input.nodes) :
                \A i \in DOMAIN node.samples : node.samples[i] = node.idle_threshold
         THEN "idle"
    ELSE "no-finding"

ClassifyRedshift(input) ==
    IF input.protected \/ input.retained THEN "not-eligible"
    ELSE IF ~RedshiftValid(input) THEN "not-assessed"
    ELSE IF (\A i \in DOMAIN input.cpu.samples : input.cpu.samples[i] = input.cpu.idle_threshold)
            /\ (\A i \in DOMAIN input.connections.samples :
                   input.connections.samples[i] = input.connections.idle_threshold)
         THEN "idle"
    ELSE "no-finding"

InputOf(case) ==
    IF CheckOf(case) = CacheCheck THEN CacheInput(case) ELSE RedshiftInput(case)

ClassifyInput(input, check) ==
    IF check = CacheCheck THEN ClassifyCache(input) ELSE ClassifyRedshift(input)

Result(case) ==
    LET input == InputOf(case)
        check == CheckOf(case)
        classification == ClassifyInput(input, check)
        evidence == IF check = CacheCheck
                    THEN [covered_nodes |-> Cardinality(input.expected_nodes), days |-> Lookback]
                    ELSE [cpu_days |-> Lookback, connection_days |-> Lookback]
    IN [check |-> check,
        subject |-> IF classification = "idle" THEN input.cluster_id ELSE SubjectOf(case),
        input |-> input,
        classification |-> classification,
        evidence |-> IF classification = "idle" THEN evidence
                    ELSE IF classification \in {"no-finding", "not-assessed", "not-eligible"}
                         THEN [coverage |-> "partial", reason |-> "partial-coverage"]
                         ELSE "none",
        savings |-> IF classification = "idle" THEN "unknown" ELSE "none",
        unpriced_reason |-> IF classification = "idle" THEN UnpricedReason
                            ELSE IF classification \in {"no-finding", "not-assessed", "not-eligible"}
                                 THEN "partial-coverage"
                                 ELSE "none",
        case |-> case]

NoResult == Result("cache-partial")

CacheIdleWitness ==
    Result("cache-idle").check = CacheCheck
    /\ Result("cache-idle").classification = "idle"
    /\ Result("cache-idle").unpriced_reason = UnpricedReason
    /\ Result("cache-idle").evidence.covered_nodes = 2
    /\ Result("cache-idle").evidence.days = Lookback
    /\ Result("cache-idle").savings = "unknown"

RedshiftIdleWitness ==
    Result("redshift-idle").check = RedshiftCheck
    /\ Result("redshift-idle").classification = "idle"
    /\ Result("redshift-idle").unpriced_reason = UnpricedReason
    /\ Result("redshift-idle").evidence.cpu_days = Lookback
    /\ Result("redshift-idle").evidence.connection_days = Lookback
    /\ Result("redshift-idle").savings = "unknown"

Calls ==
    CASE Scenario = "happy" -> <<"cache-idle", "redshift-idle">>
      [] Scenario = "failure" -> <<"cache-idle", "cache-wrong-unit", "cache-recovered">>
      [] Scenario = "edge" -> <<"redshift-scope-mismatch">>
      [] Scenario = "active" -> <<"cache-active", "redshift-cpu-active", "redshift-connection-active">>
      [] Scenario = "combined" -> <<"cache-idle", "redshift-idle", "cache-active",
                                     "redshift-cpu-active", "redshift-connection-active">>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(c) : c \in Cases}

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
          /\ LET current == SelectSeq(
                   publication,
                   LAMBDA item : item.check # result.check \/ item.subject # result.subject)
             IN publication' =
                  IF result.classification \in {"idle", "no-finding", "not-assessed", "not-eligible"}
                  THEN Append(current, Published(result))
                  ELSE current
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

Published(result) ==
    [check |-> result.check,
     subject |-> result.subject,
     state |-> IF result.classification = "idle" THEN "idle" ELSE "unknown",
     evidence |-> result.evidence,
     savings |-> result.savings,
     unpriced_reason |-> result.unpriced_reason]

PublicationDomain ==
    {[check |-> c,
      subject |-> s,
      state |-> state,
      evidence |-> e,
      savings |-> savings,
      unpriced_reason |-> reason]
      : c \in {CacheCheck, RedshiftCheck}, s \in {"cache-1", "redshift-1"},
        e \in {"none", [covered_nodes |-> 2, days |-> Lookback],
               [cpu_days |-> Lookback, connection_days |-> Lookback],
               [coverage |-> "partial", reason |-> "partial-coverage"]},
        state \in {"idle", "unknown"}, savings \in {"none", "unknown"},
        reason \in {"none", UnpricedReason, "partial-coverage"}}

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(Cases)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in Seq(PublicationDomain)

ActiveCounterexampleWitness ==
    Result("cache-active").classification = "no-finding"
    /\ Result("redshift-cpu-active").classification = "no-finding"
    /\ Result("redshift-connection-active").classification = "no-finding"

ThreeIDSpecificWitnesses == CacheIdleWitness /\ RedshiftIdleWitness /\ ActiveCounterexampleWitness

PolicyEvidence ==
    /\ \A c \in Cases : CheckOf(c) \in {CacheCheck, RedshiftCheck}
    /\ \A c \in Cases : Result(c).classification \in {"idle", "no-finding", "not-assessed", "not-eligible"}
    /\ ClassifyInput(InputOf("cache-idle"), CacheCheck) = "idle"
    /\ ClassifyInput(InputOf("redshift-idle"), RedshiftCheck) = "idle"
    /\ ClassifyInput(InputOf("cache-unsupported"), CacheCheck) = "not-eligible"
    /\ ClassifyInput(InputOf("cache-bad-lookback"), CacheCheck) = "not-assessed"
    /\ ClassifyInput(InputOf("cache-missing-node"), CacheCheck) = "not-assessed"
    /\ ClassifyInput(InputOf("redshift-missing-connections"), RedshiftCheck) = "not-assessed"
    /\ ClassifyInput(InputOf("redshift-scope-mismatch"), RedshiftCheck) = "not-assessed"
    /\ ClassifyInput(InputOf("redshift-protected-missing"), RedshiftCheck) = "not-eligible"
    /\ ClassifyInput(InputOf("cache-active"), CacheCheck) = "no-finding"
    /\ ClassifyInput(InputOf("redshift-cpu-active"), RedshiftCheck) = "no-finding"
    /\ ClassifyInput(InputOf("redshift-connection-active"), RedshiftCheck) = "no-finding"

FindingIsolation ==
    /\ \A c \in IdleCases \cup RecoveryCases : Result(c).check = CheckOf(c)
    /\ Result("cache-idle").check = CacheCheck
    /\ Result("redshift-idle").check = RedshiftCheck
    /\ Result("cache-recovered").check = CacheCheck
    /\ CacheCheck # RedshiftCheck

NotAssessedHasNoSavings ==
    \A c \in Cases : Result(c).classification = "not-assessed" => Result(c).savings = "none"

ActiveBlocksIdle ==
    \A c \in ActiveCases : Result(c).classification = "no-finding"

EvidenceGates ==
    \A c \in InvalidCases : Result(c).classification = "not-assessed"

ProtectionAndRetentionGate ==
    /\ \A c \in ProtectedCases \cup RetainedCases : Result(c).classification = "not-eligible"
    /\ ClassifyInput(InputOf("redshift-protected-missing"), RedshiftCheck) = "not-eligible"
    /\ ClassifyInput(InputOf("cache-protected"), CacheCheck) = "not-eligible"

NoUnverifiedPublication ==
    /\ \A i \in 1..Len(publication) :
         \E j \in 1..Len(history) :
             /\ history[j].check = publication[i].check
             /\ history[j].subject = publication[i].subject
             /\ history[j].classification \in {"idle", "no-finding", "not-assessed", "not-eligible"}
             /\ publication[i] = Published(history[j])
             /\ \A k \in (j + 1)..Len(history) :
                  ~(history[k].check = publication[i].check
                    /\ history[k].subject = publication[i].subject)
             /\ (publication[i].state = "idle" => history[j].classification = "idle")
             /\ (publication[i].state = "unknown" =>
                   history[j].classification \in {"no-finding", "not-assessed", "not-eligible"})
    /\ \A i \in 1..Len(history) :
         history[i].classification \in {"idle", "no-finding", "not-assessed", "not-eligible"}
         /\ \A j \in (i + 1)..Len(history) :
              ~(history[j].check = history[i].check
                /\ history[j].subject = history[i].subject)
         => \E k \in 1..Len(publication) :
                publication[k].check = history[i].check
                /\ publication[k].subject = history[i].subject
                /\ publication[k].state =
                     IF history[i].classification = "idle" THEN "idle" ELSE "unknown"
                /\ publication[k].evidence = history[i].evidence
                /\ publication[k].savings = history[i].savings
                /\ publication[k].unpriced_reason = history[i].unpriced_reason
    /\ \A i, j \in 1..Len(publication) :
         i # j => publication[i].check # publication[j].check
                   \/ publication[i].subject # publication[j].subject
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ consumer_result = public_result

IntegratedOutputInvariant ==
    /\ public_result = consumer_result
    /\ \A i \in 1..Len(history) :
        IF history[i].classification = "idle"
        THEN /\ history[i].savings = "unknown"
             /\ history[i].unpriced_reason = UnpricedReason
             /\ history[i].evidence # "none"
        ELSE IF history[i].classification \in {"no-finding", "not-assessed", "not-eligible"}
        THEN /\ history[i].savings = "none"
             /\ history[i].unpriced_reason = "partial-coverage"
             /\ history[i].evidence.coverage = "partial"
             /\ history[i].evidence.reason = "partial-coverage"
        ELSE /\ history[i].savings = "none"
             /\ history[i].unpriced_reason = "none"
             /\ history[i].evidence = "none"
    /\ \A i \in 1..Len(publication) :
        IF publication[i].state = "unknown"
        THEN /\ publication[i].savings = "none"
             /\ publication[i].unpriced_reason = "partial-coverage"
             /\ publication[i].evidence.coverage = "partial"
             /\ publication[i].evidence.reason = "partial-coverage"
        ELSE /\ publication[i].savings = "unknown"
             /\ publication[i].unpriced_reason = UnpricedReason
             /\ publication[i].evidence # "none"
    /\ NoUnverifiedPublication

InputShape ==
    /\ \A c \in CacheCases : DOMAIN InputOf(c) = {"cluster_id", "region_id", "window_start_ms",
                                                   "engine_supported", "protected", "retained",
                                                   "lookback", "expected_nodes", "nodes"}
    /\ \A c \in Cases \ CacheCases : DOMAIN InputOf(c) = {"cluster_id", "region_id",
                                                            "window_start_ms", "protected",
                                                            "retained", "lookback", "cpu", "connections"}
    /\ \A c \in CacheCases :
         \A node \in Range(InputOf(c).nodes) :
             DOMAIN node = {"id", "namespace", "metric", "unit", "statistic", "scope", "scope_id",
                            "present", "owner_cluster_id", "region_id", "samples", "timestamps", "idle_threshold"}
             /\ DOMAIN node.samples = 1..(IF c = "cache-partial" THEN 29 ELSE Lookback)
             /\ DOMAIN node.timestamps = DOMAIN node.samples
    /\ \A c \in Cases \ CacheCases :
         DOMAIN InputOf(c).cpu = {"namespace", "metric", "unit", "statistic", "scope", "scope_id",
                                  "owner_cluster_id", "region_id", "present", "samples", "timestamps", "idle_threshold"}
         /\ DOMAIN InputOf(c).connections = {"namespace", "metric", "unit", "statistic", "scope", "scope_id",
                                             "owner_cluster_id", "region_id", "present", "samples", "timestamps", "idle_threshold"}
         /\ DOMAIN InputOf(c).cpu.samples = 1..(IF c = "redshift-partial-cpu" THEN 29 ELSE Lookback)
         /\ DOMAIN InputOf(c).connections.samples =
              1..(IF c = "redshift-partial-connections" THEN 29 ELSE Lookback)
         /\ DOMAIN InputOf(c).cpu.timestamps = DOMAIN InputOf(c).cpu.samples
         /\ DOMAIN InputOf(c).connections.timestamps = DOMAIN InputOf(c).connections.samples

NoSavingsClaim ==
    /\ \A c \in Cases : Result(c).savings = "none" \/ Result(c).savings = "unknown"
    /\ \A c \in IdleCases \cup RecoveryCases :
         Result(c).classification = "idle" => Result(c).unpriced_reason = UnpricedReason

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result("cache-idle")
    /\ history[2] = Result("redshift-idle")
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<Published(history[1]), Published(history[2])>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result("cache-idle")
    /\ history[2] = Result("cache-wrong-unit")
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = "none"
    /\ history[3] = Result("cache-recovered")
    /\ history[3].classification = "idle"
    /\ history[3].check = CacheCheck
    /\ history[3].unpriced_reason = UnpricedReason
    /\ history[1].subject = history[2].subject
    /\ history[2].subject = history[3].subject
    /\ history[1].subject = "cache-1"
    /\ \A i \in 1..Len(publication) :
         publication[i].check # CacheCheck \/ publication[i].subject # "cache-1"
    /\ publication = <<Published(history[3])>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1] = Result("redshift-scope-mismatch")
    /\ history[1].classification = "not-assessed"
    /\ history[1].check = RedshiftCheck
    /\ history[1].input.cluster_id = "redshift-1"
    /\ history[1].input.connections.owner_cluster_id = "redshift-1"
    /\ history[1].input.connections.scope_id = "another-cluster"
    /\ publication = <<>>

CombinedWitness ==
    /\ Scenario = "combined"
    /\ phase = "done"
    /\ Len(history) = 5
    /\ history[1] = Result("cache-idle")
    /\ history[1].classification = "idle"
    /\ history[2] = Result("redshift-idle")
    /\ history[2].classification = "idle"
    /\ history[3] = Result("cache-active")
    /\ history[3].classification = "no-finding"
    /\ history[4] = Result("redshift-cpu-active")
    /\ history[4].classification = "no-finding"
    /\ history[5] = Result("redshift-connection-active")
    /\ history[5].classification = "no-finding"
    /\ publication = <<Published(history[3]), Published(history[5])>>
    /\ publication[1].check = CacheCheck
    /\ publication[1].state = "unknown"
    /\ publication[1].savings = "none"
    /\ publication[1].evidence.coverage = "partial"
    /\ publication[1].evidence.reason = "partial-coverage"
    /\ publication[1].unpriced_reason = "partial-coverage"
    /\ publication[2].check = RedshiftCheck
    /\ publication[2].state = "unknown"
    /\ publication[2].savings = "none"
    /\ publication[2].evidence.coverage = "partial"
    /\ publication[2].evidence.reason = "partial-coverage"
    /\ publication[2].unpriced_reason = "partial-coverage"

ActiveWitness ==
    /\ Scenario = "active"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result("cache-active")
    /\ history[1].classification = "no-finding"
    /\ history[2] = Result("redshift-cpu-active")
    /\ history[2].classification = "no-finding"
    /\ history[3] = Result("redshift-connection-active")
    /\ history[3].classification = "no-finding"
    /\ publication = <<Published(history[1]), Published(history[3])>>
    /\ publication[1].state = "unknown"
    /\ publication[1].evidence.coverage = "partial"
    /\ publication[1].evidence.reason = "partial-coverage"
    /\ publication[1].unpriced_reason = "partial-coverage"
    /\ publication[2].state = "unknown"
    /\ publication[2].evidence.coverage = "partial"
    /\ publication[2].evidence.reason = "partial-coverage"
    /\ publication[2].unpriced_reason = "partial-coverage"

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedActive == ~ActiveWitness
NotReachedCombined == ~CombinedWitness

====
