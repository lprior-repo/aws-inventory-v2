---- MODULE AssessmentWother01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "active", "combined", "missing-window",
              "partial-first", "partial-last", "periodless-first", "periodless-last"}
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
    "cache-gap", "cache-duplicate-time", "cache-out-of-window", "cache-missing-window",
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
                 "cache-gap", "cache-duplicate-time", "cache-out-of-window", "cache-missing-window"}
    THEN CacheCheck ELSE RedshiftCheck

IdleCases == {"cache-idle", "redshift-idle"}
CacheCases == {"cache-idle", "cache-active", "cache-partial", "cache-duplicate",
               "cache-wrong-unit", "cache-protected", "cache-retained", "cache-recovered",
               "cache-bad-lookback", "cache-unsupported", "cache-missing-node",
               "cache-gap", "cache-duplicate-time", "cache-out-of-window", "cache-missing-window"}
SubjectOf(case) == IF case \in CacheCases THEN "cache-1" ELSE "redshift-1"
ActiveCases == {"cache-active", "redshift-cpu-active", "redshift-connection-active"}
RecoveryCases == {"cache-recovered"}
ProtectedCases == {"cache-protected", "redshift-protected", "redshift-protected-missing"}
RetainedCases == {"cache-retained", "redshift-retained"}
InvalidCases == {"cache-partial", "cache-duplicate", "cache-wrong-unit",
                 "cache-bad-lookback", "cache-missing-node", "cache-missing-window", "redshift-partial-cpu",
                 "redshift-partial-connections", "redshift-node-scoped",
                 "redshift-wrong-metric", "redshift-wrong-unit", "redshift-scope-mismatch",
                 "redshift-bad-lookback", "redshift-missing-connections",
                 "cache-gap", "cache-duplicate-time", "cache-out-of-window", "cache-missing-window",
                 "redshift-gap", "redshift-duplicate-time", "redshift-out-of-window"}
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
     window_start_ms |-> IF case = "cache-missing-window" THEN -1 ELSE WindowStart,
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
    /\ input.window_start_ms >= 0
    /\ input.lookback = Lookback
    /\ Cardinality({node.id : node \in Range(input.nodes)}) = Len(input.nodes)
    /\ {node.id : node \in Range(input.nodes)} = input.expected_nodes
    /\ \A node \in Range(input.nodes) :
        /\ node.owner_cluster_id = input.cluster_id
        /\ node.region_id = input.region_id
        /\ SeriesValid(node, "AWS/ElastiCache", "ProcessedCommands", "Count", "Sum", "CacheNode",
                       node.id, input.cluster_id, input.region_id, input.window_start_ms)

RedshiftValid(input) ==
    /\ input.window_start_ms >= 0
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
        subject |-> input.cluster_id,
        input |-> input,
        classification |-> classification,
        evidence |-> IF classification = "idle" THEN evidence
                    ELSE IF classification = "no-finding"
                         THEN [coverage |-> "partial", reason |-> "partial-coverage"]
                         ELSE "none",
        savings |-> IF classification = "idle" THEN "unknown" ELSE "none",
        unpriced_reason |-> IF classification = "idle" THEN UnpricedReason
                              ELSE IF classification = "no-finding" THEN "partial-coverage"
                              ELSE "none",
        finding_count |-> IF classification = "idle" \/ classification = "no-finding" THEN 1 ELSE 0,
        unknown_resources |-> IF case = "cache-missing-window" THEN 1 ELSE 0,
        source_links |-> IF classification \in {"idle", "no-finding"} \/ case = "cache-missing-window" THEN 1 ELSE 0,
        resource_observed |-> classification \in {"idle", "no-finding"} \/ case = "cache-missing-window",
        resource_eligibility_unknown |-> classification = "no-finding" \/ case = "cache-missing-window",
        eligible_resources_unknown |-> classification = "no-finding" \/ case = "cache-missing-window",
        eligible_denominator |-> IF case = "cache-missing-window" THEN "unknown" ELSE "known",
        resource_id |-> input.cluster_id,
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
      [] Scenario = "missing-window" -> <<"cache-missing-window">>
      [] Scenario = "partial-first" -> <<"cache-active", "cache-idle">>
      [] Scenario = "partial-last" -> <<"cache-idle", "cache-active">>
      [] Scenario = "periodless-first" -> <<"cache-missing-window", "cache-idle">>
      [] Scenario = "periodless-last" -> <<"cache-idle", "cache-missing-window">>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(c) : c \in Cases}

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
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ LET current == SelectSeq(
                   publication,
                   LAMBDA item : item.check # result.check \/ item.subject # result.subject)
                 existing == SelectSeq(
                   publication,
                   LAMBDA item : item.check = result.check /\ item.subject = result.subject)
             IN LET publication_next ==
                  IF Scenario \in {"periodless-first", "periodless-last"}
                  THEN IF Scenario = "periodless-first"
                       THEN IF call = CallLimit
                            THEN Append(<<>>, PeriodlessAdversePublication)
                            ELSE current
                       ELSE IF call = CallLimit
                            THEN Append(current, PeriodlessAdversePublication)
                            ELSE Append(current, Published(result))
                  ELSE IF result.classification \in {"idle", "no-finding"}
                          \/ result.case = "cache-missing-window"
                       THEN Append(current,
                            IF Len(existing) > 0
                               /\ existing[1].state = "unknown"
                               /\ result.classification = "idle"
                            THEN existing[1]
                            ELSE Published(result))
                       ELSE current
          IN /\ publication' = publication_next
             /\ publication_history' = Append(publication_history, publication_next)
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
     resource_id |-> result.resource_id,
     state |-> IF result.classification = "idle" THEN "idle"
               ELSE IF result.case = "cache-missing-window" THEN "coverage-only" ELSE "unknown",
     evidence |-> result.evidence,
     savings |-> result.savings,
     unpriced_reason |-> result.unpriced_reason,
     finding_count |-> result.finding_count,
     unknown_resources |-> result.unknown_resources,
     source_links |-> result.source_links,
     resource_observed |-> result.resource_observed,
     resource_eligibility_unknown |-> result.resource_eligibility_unknown,
     eligible_resources_unknown |-> result.eligible_resources_unknown,
     eligible_denominator |-> result.eligible_denominator]

PublicationDomain ==
    {[check |-> c,
      subject |-> s,
      resource_id |-> rid,
      state |-> state,
      evidence |-> e,
      savings |-> savings,
      unpriced_reason |-> reason,
      finding_count |-> count,
      unknown_resources |-> unknown,
      source_links |-> sources,
      resource_observed |-> observed,
      resource_eligibility_unknown |-> resource_unknown,
      eligible_resources_unknown |-> eligible_unknown,
      eligible_denominator |-> denominator]
      : c \in {CacheCheck, RedshiftCheck}, s \in {"cache-1", "redshift-1"},
         e \in {"none", [covered_nodes |-> 2, days |-> Lookback],
               [cpu_days |-> Lookback, connection_days |-> Lookback],
               [coverage |-> "partial", reason |-> "partial-coverage"]},
         state \in {"idle", "unknown", "coverage-only"}, savings \in {"none", "unknown"},
         reason \in {"none", UnpricedReason, "partial-coverage"},
         count \in 0..1, unknown \in 0..1, sources \in 0..1,
        observed \in BOOLEAN, resource_unknown \in BOOLEAN,
        eligible_unknown \in BOOLEAN, denominator \in {"known", "unknown"},
        rid \in {"cache-1", "redshift-1"}}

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
    /\ publication_history \in Seq(Seq(PublicationDomain))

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
    /\ ClassifyInput(InputOf("cache-missing-window"), CacheCheck) = "not-assessed"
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

OrdinaryNoUnverifiedPublication ==
    /\ \A i \in 1..Len(publication) :
         \E j \in 1..Len(history) :
             /\ history[j].check = publication[i].check
             /\ history[j].subject = publication[i].subject
             /\ (history[j].classification \in {"idle", "no-finding"}
                 \/ history[j].case = "cache-missing-window")
             /\ publication[i] = Published(history[j])
             /\ \A k \in (j + 1)..Len(history) :
                  ~(history[k].check = publication[i].check
                    /\ history[k].subject = publication[i].subject
                    /\ (publication[i].state # "unknown"
                        \/ history[k].classification # "idle"))
             /\ (publication[i].state = "idle" => history[j].classification = "idle")
             /\ (publication[i].state = "unknown" => history[j].classification = "no-finding")
             /\ (publication[i].state = "coverage-only" => history[j].case = "cache-missing-window")
    /\ \A i \in 1..Len(history) :
         (history[i].classification \in {"idle", "no-finding"}
             \/ history[i].case = "cache-missing-window")
         /\ \A j \in (i + 1)..Len(history) :
              ~(history[j].check = history[i].check
                /\ history[j].subject = history[i].subject)
         /\ ~(history[i].classification = "idle"
              /\ \E j \in 1..(i - 1) :
                    history[j].check = history[i].check
                    /\ history[j].subject = history[i].subject
                    /\ history[j].classification = "no-finding")
         => \E k \in 1..Len(publication) :
                publication[k].check = history[i].check
                /\ publication[k].subject = history[i].subject
                /\ publication[k].state =
                     IF history[i].classification = "idle" THEN "idle"
                     ELSE IF history[i].case = "cache-missing-window" THEN "coverage-only" ELSE "unknown"
                 /\ publication[k].evidence = history[i].evidence
                 /\ publication[k].savings = history[i].savings
                 /\ publication[k].unpriced_reason = history[i].unpriced_reason
                 /\ publication[k].finding_count = history[i].finding_count
                 /\ publication[k].unknown_resources = history[i].unknown_resources
                 /\ publication[k].source_links = history[i].source_links
                 /\ publication[k].resource_observed = history[i].resource_observed
                 /\ publication[k].resource_eligibility_unknown = history[i].resource_eligibility_unknown
                 /\ publication[k].eligible_resources_unknown = history[i].eligible_resources_unknown
                 /\ publication[k].eligible_denominator = history[i].eligible_denominator
                 /\ publication[k].resource_id = history[i].resource_id
    /\ \A i, j \in 1..Len(publication) :
         i # j => publication[i].check # publication[j].check
                   \/ publication[i].subject # publication[j].subject
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

PartialReplacementInvariant ==
    /\ Scenario \in {"partial-first", "partial-last"}
    /\ phase = "done"
    /\ Len(history) = 2
    /\ IF Scenario = "partial-first"
       THEN /\ history[1] = Result("cache-active")
            /\ history[2] = Result("cache-idle")
       ELSE /\ history[1] = Result("cache-idle")
            /\ history[2] = Result("cache-active")
    /\ history[1].check = CacheCheck
    /\ history[2].check = CacheCheck
    /\ history[1].subject = "cache-1"
    /\ history[2].subject = history[1].subject
    /\ history[1].classification = "no-finding"
    /\ history[2].classification = "idle"
    /\ Len(publication) = 1
    /\ publication[1].check = CacheCheck
    /\ publication[1].subject = history[1].subject
    /\ publication[1].resource_id = publication[1].subject
    /\ publication[1].state = "unknown"
    /\ publication[1].finding_count = 1
    /\ publication[1].unknown_resources = 0
    /\ publication[1].resource_observed = TRUE
    /\ publication[1].resource_eligibility_unknown = TRUE
    /\ publication[1].eligible_resources_unknown = TRUE
    /\ publication[1].eligible_denominator = "known"
    /\ publication[1].evidence.coverage = "partial"
    /\ publication[1].evidence.reason = "partial-coverage"
    /\ publication[1].savings = "none"
    /\ publication[1].unpriced_reason = "partial-coverage"

PeriodlessAdversePublication ==
    [Published(Result("cache-missing-window")) EXCEPT
        !.state = "unknown",
        !.evidence = [coverage |-> "partial", reason |-> "partial-coverage"],
        !.savings = "none",
        !.unpriced_reason = "partial-coverage",
        !.finding_count = 1,
        !.unknown_resources = 0,
        !.source_links = 1,
        !.resource_observed = TRUE,
        !.resource_eligibility_unknown = TRUE,
        !.eligible_resources_unknown = TRUE,
        !.eligible_denominator = "known"]

PeriodlessReplacementInvariant ==
    /\ Scenario \in {"periodless-first", "periodless-last"}
    /\ phase = "done"
    /\ Len(history) = 2
    /\ IF Scenario = "periodless-first"
       THEN /\ history[1] = Result("cache-missing-window")
            /\ history[2] = Result("cache-idle")
       ELSE /\ history[1] = Result("cache-idle")
            /\ history[2] = Result("cache-missing-window")
    /\ history[1].check = CacheCheck
    /\ history[2].check = CacheCheck
    /\ history[1].subject = "cache-1"
    /\ history[2].subject = history[1].subject
    /\ history[1].classification = IF Scenario = "periodless-first" THEN "not-assessed" ELSE "idle"
    /\ history[2].classification = IF Scenario = "periodless-first" THEN "idle" ELSE "not-assessed"
    /\ Len(publication) = 1
    /\ publication[1].check = CacheCheck
    /\ publication[1].subject = "cache-1"
    /\ publication[1].resource_id = publication[1].subject
    /\ publication[1] = PeriodlessAdversePublication
    /\ publication[1].resource_observed = TRUE
    /\ publication[1].source_links = 1

NoUnverifiedPublication ==
    IF Scenario \in {"partial-first", "partial-last"} /\ phase = "done"
    THEN PartialReplacementInvariant
    ELSE IF Scenario \in {"periodless-first", "periodless-last"} /\ phase = "done"
    THEN PeriodlessReplacementInvariant
    ELSE OrdinaryNoUnverifiedPublication

HistoryMatchesCalls ==
    /\ Len(publication_history) = Len(history)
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
        ELSE IF history[i].case = "cache-missing-window"
        THEN /\ history[i].classification = "not-assessed"
             /\ history[i].finding_count = 0
             /\ history[i].unknown_resources = 1
             /\ history[i].source_links = 1
             /\ history[i].resource_observed = TRUE
             /\ history[i].resource_eligibility_unknown = TRUE
             /\ history[i].eligible_resources_unknown = TRUE
             /\ history[i].evidence = "none"
             /\ history[i].input.window_start_ms < 0
             /\ history[i].subject = history[i].input.cluster_id
             /\ history[i].resource_id = history[i].input.cluster_id
             /\ history[i].eligible_denominator = "unknown"
             /\ history[i].savings = "none"
             /\ history[i].unpriced_reason = "none"
        ELSE IF history[i].classification = "no-finding"
        THEN /\ history[i].savings = "none"
             /\ history[i].unpriced_reason = "partial-coverage"
             /\ history[i].evidence.coverage = "partial"
             /\ history[i].evidence.reason = "partial-coverage"
        ELSE /\ history[i].savings = "none"
             /\ history[i].unpriced_reason = "none"
             /\ history[i].evidence = "none"
    /\ \A i \in 1..Len(publication) :
       IF publication[i].state = "unknown"
       THEN /\ publication[i].finding_count = 1
            /\ publication[i].unknown_resources = 0
            /\ publication[i].savings = "none"
            /\ publication[i].unpriced_reason = "partial-coverage"
            /\ publication[i].evidence.coverage = "partial"
            /\ publication[i].evidence.reason = "partial-coverage"
       ELSE IF publication[i].state = "coverage-only"
       THEN /\ publication[i].finding_count = 0
            /\ publication[i].unknown_resources = 1
            /\ publication[i].source_links = 1
            /\ publication[i].resource_observed = TRUE
            /\ publication[i].resource_eligibility_unknown = TRUE
            /\ publication[i].eligible_resources_unknown = TRUE
            /\ publication[i].eligible_denominator = "unknown"
            /\ publication[i].resource_id = publication[i].subject
            /\ publication[i].savings = "none"
            /\ publication[i].unpriced_reason = "none"
            /\ publication[i].evidence = "none"
       ELSE /\ publication[i].finding_count = 1
            /\ publication[i].unknown_resources = 0
            /\ publication[i].savings = "unknown"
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
    /\ Len(publication_history) = 3
    /\ publication_history[1] = <<Published(history[1])>>
    /\ publication_history[2] = <<>>
    /\ publication_history[3] = publication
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
MissingWindowWitness ==
    /\ Scenario = "missing-window"
    /\ phase = "done"
    /\ Len(history) = 1
    /\ history[1] = Result("cache-missing-window")
    /\ history[1].classification = "not-assessed"
    /\ history[1].input.window_start_ms = -1
    /\ history[1].finding_count = 0
    /\ history[1].unknown_resources = 1
    /\ history[1].source_links = 1
    /\ history[1].resource_observed = TRUE
    /\ history[1].resource_eligibility_unknown = TRUE
    /\ history[1].eligible_resources_unknown = TRUE
    /\ history[1].subject = "cache-1"
    /\ history[1].eligible_denominator = "unknown"
    /\ history[1].resource_id = history[1].subject
    /\ public_result = history[1]
    /\ consumer_result = history[1]
    /\ public_result.case = "cache-missing-window"
    /\ history[1].evidence = "none"
    /\ publication = <<Published(history[1])>>
    /\ publication[1].state = "coverage-only"
    /\ publication[1].subject = "cache-1"
    /\ publication[1].resource_id = "cache-1"
    /\ publication[1].finding_count = 0
    /\ publication[1].unknown_resources = 1
    /\ publication[1].source_links = 1
    /\ publication[1].resource_observed = TRUE
    /\ publication[1].resource_eligibility_unknown = TRUE
    /\ publication[1].eligible_resources_unknown = TRUE
    /\ publication[1].eligible_denominator = "unknown"
    /\ publication[1].resource_id = publication[1].subject
    /\ publication[1].evidence = "none"
    /\ publication[1].unpriced_reason = "none"
    /\ publication[1].savings = "none"

NotReachedMissingWindow == ~MissingWindowWitness
NotReachedPartialReplacement == ~PartialReplacementInvariant
NotReachedPeriodlessReplacement == ~PeriodlessReplacementInvariant

====
