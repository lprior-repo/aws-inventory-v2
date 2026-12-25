---- MODULE AssessmentWother01 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "active", "combined"}
ASSUME Scenario \in Scenarios

CacheCheck == "wother01.idle_elasticache_cluster"
RedshiftCheck == "wother01.idle_redshift_cluster"
UnpricedReason == "no-proven-billable-quantity"
Days == 30

\* Mirrors crates/assessment/src/waste/wother01.rs: cache ProcessedCommands Count Sum
\* per CacheNode, Redshift QueriesCompleted Count Sum and DatabaseConnections Count
\* Maximum per Cluster, each classified independently with no publication state.

Series(metric, unit, statistic, scope, scope_id, cluster, region, value) ==
    [metric |-> metric,
     unit |-> unit,
     statistic |-> statistic,
     scope |-> scope,
     scope_id |-> scope_id,
     owner_cluster_id |-> cluster,
     region_id |-> region,
     samples |-> [i \in 1..Days |-> value],
     timestamps |-> [i \in 1..Days |-> i - 1]]

Shortened(s, count, value) ==
    [s EXCEPT !.samples = [i \in 1..count |-> value],
              !.timestamps = [i \in 1..count |-> i - 1]]

Emptied(s) == [s EXCEPT !.samples = <<>>, !.timestamps = <<>>]

SeriesReason(s, metric, unit, statistic, scope, scope_id, cluster, region) ==
    IF s.metric # metric THEN "wrong-metric"
    ELSE IF s.unit # unit THEN "wrong-unit"
    ELSE IF s.statistic # statistic THEN "wrong-statistic"
    ELSE IF s.scope # scope THEN "wrong-scope"
    ELSE IF s.owner_cluster_id # cluster THEN "cluster-identity-mismatch"
    ELSE IF s.region_id # region THEN "region-identity-mismatch"
    ELSE IF s.scope_id # scope_id THEN "scope-identity-mismatch"
    ELSE IF Len(s.samples) = 0 THEN "empty-series"
    ELSE IF Len(s.samples) # Days THEN "partial-window"
    ELSE IF s.timestamps # [i \in 1..Days |-> i - 1] THEN "partial-window"
    ELSE IF \E i \in 1..Days : s.samples[i] < 0 THEN "value-out-of-range"
    ELSE "ok"

AllZero(s) ==
    Len(s.samples) > 0 /\ \A i \in 1..Len(s.samples) : s.samples[i] = 0

CacheNode(id, value) ==
    [id |-> id,
     series |-> Series("ProcessedCommands", "Count", "Sum", "CacheNode", id,
                       "cache-1", "us-east-1", value)]

ExpectedNodes == <<"node-a", "node-b">>

CacheInput(nodes, standby) ==
    [check |-> CacheCheck,
     engine_supported |-> TRUE,
     protected |-> FALSE,
     retained |-> FALSE,
     cluster_id |-> "cache-1",
     region_id |-> "us-east-1",
     window_start_ms |-> 0,
     lookback |-> Days,
     expected_nodes |-> ExpectedNodes,
     nodes |-> nodes,
     standby |-> standby]

MalformedNodeB ==
    [CacheNode("node-b", 0) EXCEPT !.series = [CacheNode("node-b", 0).series EXCEPT !.unit = "Percent"]]

CacheIdle == CacheInput(<<CacheNode("node-a", 0), CacheNode("node-b", 0)>>, "false")
CacheOneCommand == CacheInput(<<CacheNode("node-a", 1), CacheNode("node-b", 0)>>, "false")
CacheWrongUnit == CacheInput(<<CacheNode("node-a", 0), MalformedNodeB>>, "false")
CacheActiveBeforeMalformed == CacheInput(<<CacheNode("node-a", 1), MalformedNodeB>>, "false")
CacheMalformedBeforeActive == CacheInput(<<MalformedNodeB, CacheNode("node-a", 1)>>, "false")
CacheEmptySeries ==
    CacheInput(<<CacheNode("node-a", 0),
                 [CacheNode("node-b", 0) EXCEPT !.series = Emptied(CacheNode("node-b", 0).series)]>>,
               "false")
CacheProtected == [CacheIdle EXCEPT !.protected = TRUE]
CacheStandby == [CacheIdle EXCEPT !.standby = "true"]
CacheUnknownStandby == [CacheIdle EXCEPT !.standby = "unknown"]
CacheUnsupported == [CacheIdle EXCEPT !.engine_supported = FALSE]

QueriesSeries(value) ==
    Series("QueriesCompleted", "Count", "Sum", "Cluster", "redshift-1", "redshift-1", "us-east-1", value)

ConnectionsSeries(value) ==
    Series("DatabaseConnections", "Count", "Maximum", "Cluster", "redshift-1", "redshift-1",
           "us-east-1", value)

RedshiftInput(queries, connections, reserved_or_dr) ==
    [check |-> RedshiftCheck,
     protected |-> FALSE,
     retained |-> FALSE,
     cluster_id |-> "redshift-1",
     region_id |-> "us-east-1",
     window_start_ms |-> 0,
     lookback |-> Days,
     queries |-> queries,
     connections |-> connections,
     reserved_or_dr |-> reserved_or_dr]

RedshiftIdle == RedshiftInput(QueriesSeries(0), ConnectionsSeries(0), "false")
RedshiftOneQuery == RedshiftInput(QueriesSeries(1), ConnectionsSeries(0), "false")
RedshiftConnectionsActive == RedshiftInput(QueriesSeries(0), ConnectionsSeries(1), "false")
RedshiftProtected == [RedshiftIdle EXCEPT !.protected = TRUE]
RedshiftReserved == [RedshiftIdle EXCEPT !.reserved_or_dr = "true"]
RedshiftUnknownDesignation == [RedshiftIdle EXCEPT !.reserved_or_dr = "unknown"]
RedshiftPartialConnections ==
    [RedshiftIdle EXCEPT !.connections = Shortened(ConnectionsSeries(0), 29, 0)]
RedshiftWrongMetric ==
    [RedshiftIdle EXCEPT !.queries = [QueriesSeries(0) EXCEPT !.metric = "CPUUtilization",
                                                           !.unit = "Percent",
                                                           !.statistic = "Maximum"]]

CacheCoverageOk(input) ==
    /\ Len(input.nodes) > 0
    /\ Len(input.nodes) = Len(input.expected_nodes)
    /\ Cardinality({input.nodes[i].id : i \in 1..Len(input.nodes)}) = Len(input.nodes)
    /\ {input.nodes[i].id : i \in 1..Len(input.nodes)} =
       {input.expected_nodes[i] : i \in 1..Len(input.expected_nodes)}
    /\ \A i \in 1..Len(input.nodes) : input.nodes[i].series.scope_id = input.nodes[i].id

CacheNodeReason(input, i) ==
    SeriesReason(input.nodes[i].series, "ProcessedCommands", "Count", "Sum", "CacheNode",
                 input.nodes[i].id, input.cluster_id, input.region_id)

ClassifyCache(input) ==
    IF ~input.engine_supported THEN "not-eligible"
    ELSE IF input.protected \/ input.retained THEN "not-eligible"
    ELSE IF input.lookback # Days \/ input.window_start_ms # 0 THEN "not-assessed"
    ELSE IF input.standby = "unknown" THEN "not-assessed"
    ELSE IF input.standby = "true" THEN "not-eligible"
    ELSE IF ~CacheCoverageOk(input) THEN "not-assessed"
    ELSE IF \E i \in 1..Len(input.nodes) : CacheNodeReason(input, i) # "ok"
         THEN "not-assessed"
    ELSE IF \A i \in 1..Len(input.nodes) : AllZero(input.nodes[i].series)
         THEN "idle"
    ELSE "no-finding"

ClassifyRedshift(input) ==
    IF input.protected \/ input.retained THEN "not-eligible"
    ELSE IF input.lookback # Days \/ input.window_start_ms # 0 THEN "not-assessed"
    ELSE IF input.reserved_or_dr = "unknown" THEN "not-assessed"
    ELSE IF input.reserved_or_dr = "true" THEN "not-eligible"
    ELSE IF SeriesReason(input.queries, "QueriesCompleted", "Count", "Sum", "Cluster",
                         input.cluster_id, input.cluster_id, input.region_id) # "ok"
         THEN "not-assessed"
    ELSE IF SeriesReason(input.connections, "DatabaseConnections", "Count", "Maximum", "Cluster",
                         input.cluster_id, input.cluster_id, input.region_id) # "ok"
         THEN "not-assessed"
    ELSE IF AllZero(input.queries) /\ AllZero(input.connections) THEN "idle"
    ELSE "no-finding"

Result(input) ==
    LET classification ==
            IF input.check = CacheCheck THEN ClassifyCache(input) ELSE ClassifyRedshift(input)
    IN [check |-> input.check,
        subject |-> input.cluster_id,
        classification |-> classification,
        evidence_kind |-> IF classification = "idle"
                          THEN IF input.check = CacheCheck THEN "cache" ELSE "redshift"
                          ELSE "none",
        covered_nodes |-> IF classification = "idle" /\ input.check = CacheCheck
                          THEN Len(input.nodes) ELSE 0,
        days |-> IF classification = "idle" THEN Days ELSE 0,
        savings |-> IF classification = "idle" THEN "unknown" ELSE "none",
        unpriced_reason |-> IF classification = "idle" THEN UnpricedReason ELSE "none",
        finding_count |-> IF classification = "idle" THEN 1 ELSE 0]

Calls ==
    CASE Scenario = "happy" -> <<CacheIdle, RedshiftIdle>>
      [] Scenario = "failure" -> <<CacheIdle, CacheWrongUnit, CacheIdle>>
      [] Scenario = "edge" -> <<CacheOneCommand, RedshiftOneQuery, RedshiftConnectionsActive>>
      [] Scenario = "active" -> <<CacheActiveBeforeMalformed, CacheMalformedBeforeActive,
                                  CacheStandby, RedshiftReserved,
                                  CacheUnknownStandby, RedshiftUnknownDesignation>>
      [] Scenario = "combined" -> <<CacheIdle, RedshiftIdle,
                                   CacheActiveBeforeMalformed, CacheMalformedBeforeActive,
                                   CacheProtected, RedshiftProtected,
                                   CacheEmptySeries, RedshiftPartialConnections,
                                   RedshiftWrongMetric>>
CallLimit == Len(Calls)

VARIABLES phase, call, public_result, history
vars == <<phase, call, public_result, history>>

NoResult == [check |-> "none", subject |-> "none", classification |-> "none",
             evidence_kind |-> "none", covered_nodes |-> 0, days |-> 0,
             savings |-> "none", unpriced_reason |-> "none", finding_count |-> 0]

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ history' = Append(history, result)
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
    /\ Len(history) <= CallLimit
    /\ (public_result = NoResult
        \/ \E i \in 1..CallLimit : public_result = Result(Calls[i]))
    /\ \A i \in 1..Len(history) :
          history[i].savings \in {"none", "unknown"}
          /\ history[i].classification \in {"idle", "no-finding", "not-assessed", "not-eligible"}

PolicyEvidence ==
    /\ ClassifyCache(CacheIdle) = "idle"
    /\ ClassifyRedshift(RedshiftIdle) = "idle"
    /\ ClassifyCache(CacheOneCommand) = "no-finding"
    /\ ClassifyRedshift(RedshiftOneQuery) = "no-finding"
    /\ ClassifyRedshift(RedshiftConnectionsActive) = "no-finding"
    /\ ClassifyCache(CacheUnsupported) = "not-eligible"
    /\ ClassifyCache(CacheWrongUnit) = "not-assessed"
    /\ ClassifyCache(CacheEmptySeries) = "not-assessed"
    /\ ClassifyCache(CacheProtected) = "not-eligible"
    /\ ClassifyCache(CacheStandby) = "not-eligible"
    /\ ClassifyCache(CacheUnknownStandby) = "not-assessed"
    /\ ClassifyRedshift(RedshiftProtected) = "not-eligible"
    /\ ClassifyRedshift(RedshiftReserved) = "not-eligible"
    /\ ClassifyRedshift(RedshiftUnknownDesignation) = "not-assessed"
    /\ ClassifyRedshift(RedshiftPartialConnections) = "not-assessed"
    /\ ClassifyRedshift(RedshiftWrongMetric) = "not-assessed"
    /\ ClassifyCache(CacheActiveBeforeMalformed) = "not-assessed"
    /\ ClassifyCache(CacheMalformedBeforeActive) = "not-assessed"
    /\ Result(CacheIdle).evidence_kind = "cache"
    /\ Result(CacheIdle).covered_nodes = Len(ExpectedNodes)
    /\ Result(RedshiftIdle).evidence_kind = "redshift"
    /\ Result(RedshiftIdle).days = Days

FindingIsolation ==
    /\ Result(CacheIdle).check = CacheCheck
    /\ Result(RedshiftIdle).check = RedshiftCheck
    /\ Result(CacheOneCommand).check = CacheCheck
    /\ Result(RedshiftOneQuery).check = RedshiftCheck
    /\ CacheCheck # RedshiftCheck
    /\ \A i \in 1..Len(history) :
         (history[i].classification = "idle" => history[i].check = Calls[i].check)

NotAssessedResults ==
    <<Result(CacheWrongUnit), Result(CacheUnknownStandby), Result(CacheEmptySeries),
      Result(CacheActiveBeforeMalformed), Result(CacheMalformedBeforeActive),
      Result(RedshiftUnknownDesignation), Result(RedshiftPartialConnections),
      Result(RedshiftWrongMetric)>>

NotAssessedHasNoSavings ==
    /\ Len(NotAssessedResults) = 8
    /\ \A i \in 1..Len(NotAssessedResults) :
         NotAssessedResults[i].classification = "not-assessed"
         => NotAssessedResults[i].savings = "none"
    /\ \A i \in 1..Len(history) :
         history[i].classification = "not-assessed" => history[i].savings = "none"

ActiveBlocksIdle ==
    /\ ClassifyCache(CacheOneCommand) = "no-finding"
    /\ ClassifyRedshift(RedshiftOneQuery) = "no-finding"
    /\ ClassifyRedshift(RedshiftConnectionsActive) = "no-finding"

EvidenceGates ==
    /\ \A i \in 1..Len(history) :
         history[i].classification # "idle"
         => /\ history[i].savings = "none"
            /\ history[i].unpriced_reason = "none"
            /\ history[i].evidence_kind = "none"
            /\ history[i].finding_count = 0
            /\ history[i].days = 0
            /\ history[i].covered_nodes = 0
    /\ \A i \in 1..Len(history) :
         history[i].classification = "idle"
         => /\ history[i].savings = "unknown"
            /\ history[i].unpriced_reason = UnpricedReason
            /\ history[i].evidence_kind # "none"
            /\ history[i].finding_count = 1
            /\ history[i].days = Days

ProtectionAndRetentionGate ==
    /\ ClassifyCache(CacheProtected) = "not-eligible"
    /\ ClassifyRedshift(RedshiftProtected) = "not-eligible"
    /\ ClassifyCache(CacheStandby) = "not-eligible"
    /\ ClassifyRedshift(RedshiftReserved) = "not-eligible"

NoUnverifiedPublication == EvidenceGates

HistoryMatchesCalls ==
    /\ Len(history) = IF phase = "done" THEN call ELSE call - 1
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

NoSavingsClaim ==
    /\ \A i \in 1..Len(history) :
         history[i].savings = "none" \/ history[i].savings = "unknown"
    /\ \A i \in 1..Len(history) :
         history[i].classification = "idle" => history[i].unpriced_reason = UnpricedReason

InputShape ==
    /\ \A i \in 1..Len(history) :
         (history[i].check = CacheCheck => history[i].subject = "cache-1")
         /\ (history[i].check = RedshiftCheck => history[i].subject = "redshift-1")

IntegratedOutputInvariant ==
    /\ HistoryMatchesCalls
    /\ EvidenceGates
    /\ (phase = "done" => Len(history) = CallLimit)
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(CacheIdle)
    /\ history[2] = Result(RedshiftIdle)
    /\ history[1].classification = "idle"
    /\ history[2].classification = "idle"
    /\ public_result = history[2]

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result(CacheIdle)
    /\ history[2] = Result(CacheWrongUnit)
    /\ history[3] = Result(CacheIdle)
    /\ history[1].classification = "idle"
    /\ history[2].classification = "not-assessed"
    /\ history[3].classification = "idle"
    /\ history[2].savings = "none"

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result(CacheOneCommand)
    /\ history[2] = Result(RedshiftOneQuery)
    /\ history[3] = Result(RedshiftConnectionsActive)
    /\ history[1].classification = "no-finding"
    /\ history[2].classification = "no-finding"
    /\ history[3].classification = "no-finding"

ActiveWitness ==
    /\ Scenario = "active"
    /\ phase = "done"
    /\ Len(history) = 6
    /\ history[1] = Result(CacheActiveBeforeMalformed)
    /\ history[2] = Result(CacheMalformedBeforeActive)
    /\ history[1].classification = "not-assessed"
    /\ history[2].classification = "not-assessed"
    /\ history[3] = Result(CacheStandby)
    /\ history[4] = Result(RedshiftReserved)
    /\ history[3].classification = "not-eligible"
    /\ history[4].classification = "not-eligible"
    /\ history[5] = Result(CacheUnknownStandby)
    /\ history[6] = Result(RedshiftUnknownDesignation)
    /\ history[5].classification = "not-assessed"
    /\ history[6].classification = "not-assessed"

CombinedWitness ==
    /\ Scenario = "combined"
    /\ phase = "done"
    /\ Len(history) = 9
    /\ history[1].classification = "idle"
    /\ history[2].classification = "idle"
    /\ history[3].classification = "not-assessed"
    /\ history[4].classification = "not-assessed"
    /\ history[5].classification = "not-eligible"
    /\ history[6].classification = "not-eligible"
    /\ history[7].classification = "not-assessed"
    /\ history[8].classification = "not-assessed"
    /\ history[9].classification = "not-assessed"

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedActive == ~ActiveWitness
NotReachedCombined == ~CombinedWitness

====
