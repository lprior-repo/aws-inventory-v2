------------------------- MODULE AssessmentAie08 -------------------------
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Scenario, PageBudget

Metrics == {"metric-1", "metric-2"}
Statuses == {"unobserved", "complete", "partial"}
Phases == {"ready", "fetching", "succeeded", "partial", "rejected"}
PageStatuses == {"not-started", "complete", "throttled"}
Cursors == {"none", "next", "exhausted"}
UnobservedStatuses == [metric \in Metrics |-> "unobserved"]
FirstPageStatuses == [metric \in Metrics |-> IF metric = "metric-1" THEN "complete" ELSE "partial"]

AllComplete(statuses, missing) ==
    missing = {} /\ \A metric \in Metrics : statuses[metric] = "complete"

RunResult(runId, result, statuses, missing, pageCount, cost, lastPage, cursor,
          didPublish, batchMetrics, compatible) ==
    [run |-> runId,
     result |-> result,
     statuses |-> statuses,
     gaps |-> missing,
     pages |-> pageCount,
     cost |-> cost,
     lastPage |-> lastPage,
     cursor |-> cursor,
     published |-> didPublish,
     batch |-> batchMetrics,
     compatible |-> compatible]

VARIABLES run, phase, metricStatus, gaps, batchMetrics, batchCompatible,
          batchCount, pages, spent, cursor, pageStatus, published,
          visibleStatus, history

vars == <<run, phase, metricStatus, gaps, batchMetrics, batchCompatible,
          batchCount, pages, spent, cursor, pageStatus, published,
          visibleStatus, history>>

Init ==
    /\ Scenario \in {"happy", "failure", "edge"}
    /\ PageBudget = 2
    /\ run = 0
    /\ phase = "ready"
    /\ metricStatus = UnobservedStatuses
    /\ gaps = {}
    /\ batchMetrics = {}
    /\ batchCompatible = FALSE
    /\ batchCount = 0
    /\ pages = 0
    /\ spent = 0
    /\ cursor = "none"
    /\ pageStatus = "not-started"
    /\ published = FALSE
    /\ visibleStatus = UnobservedStatuses
    /\ history = <<>>

RunLimit == IF Scenario = "failure" THEN 2 ELSE 1

BeginBatch ==
    /\ phase = "ready"
    /\ run < RunLimit
    /\ batchCount = run
    /\ batchMetrics' = Metrics
    /\ batchCompatible' = TRUE
    /\ batchCount' = batchCount + 1
    /\ phase' = "fetching"
    /\ UNCHANGED <<run, metricStatus, gaps, pages, spent, cursor, pageStatus,
                    published, visibleStatus, history>>

ReadFirstPage ==
    /\ phase = "fetching"
    /\ pages = 0
    /\ spent < PageBudget
    /\ batchMetrics = Metrics
    /\ batchCompatible
    /\ metricStatus' = FirstPageStatuses
    /\ gaps' = {"metric-2"}
    /\ pages' = pages + 1
    /\ spent' = spent + 1
    /\ cursor' = "next"
    /\ pageStatus' = "complete"
    /\ UNCHANGED <<run, phase, batchMetrics, batchCompatible, batchCount,
                    published, visibleStatus, history>>

SecondPageStatuses ==
    IF Scenario = "edge"
    THEN [metricStatus EXCEPT !["metric-1"] = "complete", !["metric-2"] = "partial"]
    ELSE [metricStatus EXCEPT !["metric-1"] = "complete", !["metric-2"] = "complete"]

SecondPageGaps == IF Scenario = "edge" THEN {"metric-2"} ELSE {}

ReadSecondPage ==
    /\ phase = "fetching"
    /\ pages = 1
    /\ cursor = "next"
    /\ spent < PageBudget
    /\ ~(Scenario = "failure" /\ run = 1)
    /\ LET nextStatuses == SecondPageStatuses
           nextGaps == SecondPageGaps
           complete == AllComplete(nextStatuses, nextGaps)
       IN
           /\ metricStatus' = nextStatuses
           /\ gaps' = nextGaps
           /\ pages' = pages + 1
           /\ spent' = spent + 1
           /\ cursor' = "exhausted"
           /\ pageStatus' = "complete"
           /\ phase' = IF complete THEN "succeeded" ELSE "partial"
           /\ published' = complete
           /\ visibleStatus' = IF complete THEN nextStatuses ELSE UnobservedStatuses
           /\ history' = Append(history,
               RunResult(run, IF complete THEN "succeeded" ELSE "partial",
                         nextStatuses, nextGaps, pages + 1, spent + 1,
                         "complete", "exhausted", complete, batchMetrics,
                         batchCompatible))
    /\ UNCHANGED <<run, batchMetrics, batchCompatible, batchCount>>

StartNextRun ==
    /\ Scenario = "failure"
    /\ run = 0
    /\ phase = "succeeded"
    /\ Len(history) = 1
    /\ run' = run + 1
    /\ phase' = "ready"
    /\ metricStatus' = UnobservedStatuses
    /\ gaps' = {}
    /\ batchMetrics' = {}
    /\ batchCompatible' = FALSE
    /\ pages' = 0
    /\ spent' = 0
    /\ cursor' = "none"
    /\ pageStatus' = "not-started"
    /\ published' = FALSE
    /\ visibleStatus' = UnobservedStatuses
    /\ UNCHANGED <<batchCount, history>>

RejectThrottledPage ==
    /\ Scenario = "failure"
    /\ run = 1
    /\ phase = "fetching"
    /\ pages = 1
    /\ cursor = "next"
    /\ spent < PageBudget
    /\ metricStatus' = metricStatus
    /\ gaps' = gaps
    /\ pages' = pages + 1
    /\ spent' = spent + 1
    /\ pageStatus' = "throttled"
    /\ phase' = "rejected"
    /\ published' = FALSE
    /\ visibleStatus' = UnobservedStatuses
    /\ history' = Append(history,
        RunResult(run, "rejected", metricStatus, gaps, pages + 1, spent + 1,
                  "throttled", cursor, FALSE, batchMetrics, batchCompatible))
    /\ UNCHANGED <<run, batchMetrics, batchCompatible, batchCount, cursor>>

Stop ==
    /\ phase \in {"succeeded", "partial", "rejected"}
    /\ UNCHANGED vars

Next == BeginBatch \/ ReadFirstPage \/ ReadSecondPage \/ StartNextRun \/
        RejectThrottledPage \/ Stop

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ run \in 0..1
    /\ phase \in Phases
    /\ metricStatus \in [Metrics -> Statuses]
    /\ gaps \subseteq Metrics
    /\ batchMetrics \subseteq Metrics
    /\ batchCompatible \in BOOLEAN
    /\ batchCount \in 0..2
    /\ pages \in 0..2
    /\ spent \in 0..PageBudget
    /\ cursor \in Cursors
    /\ pageStatus \in PageStatuses
    /\ published \in BOOLEAN
    /\ visibleStatus \in [Metrics -> Statuses]
    /\ Len(history) \in 0..2

BatchIntegrity ==
    /\ batchCount = run + (IF phase = "ready" THEN 0 ELSE 1)
    /\ (phase = "ready" => batchMetrics = {} /\ ~batchCompatible)
    /\ (phase # "ready" => batchMetrics = Metrics /\ batchCompatible)

CostAndPaginationBound ==
    /\ PageBudget = 2
    /\ pages = spent
    /\ pages <= PageBudget
    /\ CASE phase = "ready" -> pages = 0 /\ spent = 0 /\ cursor = "none"
       [] phase = "fetching" -> pages \in 0..1
                                  /\ cursor = IF pages = 0 THEN "none" ELSE "next"
       [] phase \in {"succeeded", "partial"} -> pages = 2 /\ cursor = "exhausted"
       [] phase = "rejected" -> pages = 2 /\ cursor = "next" /\ pageStatus = "throttled"

StatusIntegrity ==
    /\ CASE phase = "ready" -> metricStatus = UnobservedStatuses /\ gaps = {}
       [] phase = "fetching" /\ pages = 0 -> metricStatus = UnobservedStatuses /\ gaps = {}
       [] phase = "fetching" /\ pages = 1 -> metricStatus = FirstPageStatuses /\ gaps = {"metric-2"}
       [] phase = "succeeded" -> AllComplete(metricStatus, gaps)
       [] phase = "partial" -> metricStatus["metric-1"] = "complete"
                                /\ metricStatus["metric-2"] = "partial"
                                /\ gaps = {"metric-2"}
       [] phase = "rejected" -> metricStatus = FirstPageStatuses
                                 /\ gaps = {"metric-2"}
    /\ (pageStatus = "not-started") <=> ((phase = "ready") \/ (phase = "fetching" /\ pages = 0))
    /\ (phase \in {"succeeded", "partial"} => pageStatus = "complete")

PublicationIntegrity ==
    /\ published <=> phase = "succeeded"
    /\ (published =>
         /\ cursor = "exhausted"
         /\ AllComplete(metricStatus, gaps)
         /\ visibleStatus = metricStatus)
    /\ (~published => visibleStatus = UnobservedStatuses)

HistoryIntegrity ==
    /\ Len(history) = run + (IF phase \in {"succeeded", "partial", "rejected"} THEN 1 ELSE 0)
    /\ \A index \in 1..Len(history) :
         LET entry == history[index] IN
             /\ entry.run = index - 1
             /\ entry.batch = Metrics
             /\ entry.compatible
             /\ entry.pages = 2
             /\ entry.cost = PageBudget
             /\ IF entry.result = "succeeded"
                THEN /\ entry.published
                     /\ entry.cursor = "exhausted"
                     /\ entry.lastPage = "complete"
                     /\ AllComplete(entry.statuses, entry.gaps)
                ELSE IF entry.result = "partial"
                     THEN /\ ~entry.published
                          /\ entry.cursor = "exhausted"
                          /\ entry.lastPage = "complete"
                          /\ entry.gaps # {}
                          /\ \E metric \in Metrics : entry.statuses[metric] = "partial"
                     ELSE /\ entry.result = "rejected"
                          /\ ~entry.published
                          /\ entry.cursor = "next"
                          /\ entry.lastPage = "throttled"
                          /\ entry.gaps # {}
                          /\ \E metric \in Metrics : entry.statuses[metric] = "partial"

WitnessHappy ==
    /\ Scenario = "happy"
    /\ phase = "succeeded"
    /\ run = 0
    /\ batchCount = 1
    /\ batchMetrics = Metrics
    /\ batchCompatible
    /\ Len(history) = 1
    /\ history[1].result = "succeeded"
    /\ history[1].batch = Metrics
    /\ history[1].compatible
    /\ history[1].pages = 2
    /\ history[1].cost = PageBudget
    /\ history[1].statuses["metric-1"] = "complete"
    /\ history[1].statuses["metric-2"] = "complete"
    /\ published

WitnessFailure ==
    /\ Scenario = "failure"
    /\ phase = "rejected"
    /\ run = 1
    /\ Len(history) = 2
    /\ history[1].result = "succeeded"
    /\ history[1].published
    /\ history[2].result = "rejected"
    /\ history[2].lastPage = "throttled"
    /\ history[2].cursor = "next"
    /\ history[2].pages = 2
    /\ history[2].cost = PageBudget
    /\ history[2].statuses["metric-1"] = "complete"
    /\ history[2].statuses["metric-2"] = "partial"
    /\ history[2].gaps = {"metric-2"}
    /\ ~published
    /\ visibleStatus = UnobservedStatuses

WitnessEdge ==
    /\ Scenario = "edge"
    /\ phase = "partial"
    /\ run = 0
    /\ Len(history) = 1
    /\ history[1].result = "partial"
    /\ history[1].cursor = "exhausted"
    /\ history[1].lastPage = "complete"
    /\ history[1].statuses["metric-1"] = "complete"
    /\ history[1].statuses["metric-2"] = "partial"
    /\ history[1].gaps = {"metric-2"}
    /\ ~history[1].published
    /\ ~published
    /\ visibleStatus = UnobservedStatuses

NotReachedHappy == ~WitnessHappy
NotReachedFailure == ~WitnessFailure
NotReachedEdge == ~WitnessEdge
=============================================================================
