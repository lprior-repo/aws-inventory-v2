---- MODULE AssessmentAie03 ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxCalls, MaxPages, CostLimit, PageCost, ByteLimit, PageBytes, TimeLimit
Rules == {"rule-a", "rule-b"}
QueryIds == {"q1", "q2", "q3"}
QueryStatuses == {"none", "complete", "unavailable", "partial", "throttled", "denied"}
Phases == {"idle", "ready", "reading", "published", "unavailable", "returned"}
Statuses == {"none", "complete", "unavailable"}
VARIABLES phase, consent, calls, pages, cost, bytes, timeLeft, requestNo,
          published, status, observed, coveredRules, sawDenial, emptyResult,
          queryStatuses, hasNext, returnCalls, returnCost, returnBytes
vars == <<phase, consent, calls, pages, cost, bytes, timeLeft, requestNo,
          published, status, observed, coveredRules, sawDenial, emptyResult,
          queryStatuses, hasNext, returnCalls, returnCost, returnBytes>>

Init ==
    /\ phase = "idle"
    /\ consent = FALSE
    /\ calls = 0
    /\ pages = 0
    /\ cost = 0
    /\ bytes = 0
    /\ timeLeft = TimeLimit
    /\ requestNo = 1
    /\ published = FALSE
    /\ status = "none"
    /\ observed = FALSE
    /\ coveredRules = {}
    /\ queryStatuses = [query \in QueryIds |-> "none"]
    /\ sawDenial = FALSE
    /\ emptyResult = FALSE
    /\ hasNext = FALSE
    /\ returnCalls = 0
    /\ returnCost = 0
    /\ returnBytes = 0

GrantConsent ==
    /\ phase = "idle"
    /\ consent = FALSE
    /\ phase' = "ready"
    /\ consent' = TRUE
    /\ UNCHANGED <<calls, pages, cost, bytes, timeLeft, requestNo,
                    published, status, observed, coveredRules, sawDenial, emptyResult,
                    queryStatuses, hasNext, returnCalls, returnCost, returnBytes>>

RefuseConsent ==
    /\ phase = "idle"
    /\ phase' = "unavailable"
    /\ status' = "unavailable"
    /\ published' = FALSE
    /\ observed' = FALSE
    /\ coveredRules' = {}
    /\ queryStatuses' = [query \in QueryIds |-> "unavailable"]
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    emptyResult, hasNext, sawDenial, returnCalls, returnCost, returnBytes>>

CanCharge ==
    /\ calls < MaxCalls
    /\ pages < MaxPages
    /\ PageCost <= CostLimit - cost
    /\ bytes < ByteLimit
    /\ PageBytes <= ByteLimit - bytes
    /\ timeLeft > 0

StartRead ==
    /\ phase = "ready"
    /\ consent
    /\ requestNo < 3
    /\ CanCharge
    /\ phase' = "reading"
    /\ calls' = calls + 1
    /\ pages' = pages + 1
    /\ cost' = cost + PageCost
    /\ bytes' = bytes + PageBytes
    /\ hasNext' \in BOOLEAN
    /\ UNCHANGED <<consent, timeLeft, requestNo, published, status, observed,
                    coveredRules, emptyResult, sawDenial, queryStatuses, returnCalls, returnCost, returnBytes>>

FollowCursor ==
    /\ phase = "reading"
    /\ hasNext
    /\ requestNo < 3
    /\ CanCharge
    /\ calls' = calls + 1
    /\ pages' = pages + 1
    /\ cost' = cost + PageCost
    /\ bytes' = bytes + PageBytes
    /\ hasNext' \in BOOLEAN
    /\ UNCHANGED <<phase, consent, timeLeft, requestNo, published, status,
                    observed, coveredRules, emptyResult, queryStatuses, sawDenial, returnCalls, returnCost, returnBytes>>

CompleteRead ==
    /\ phase = "reading"
    /\ ~hasNext
    /\ phase' = "published"
    /\ published' = TRUE
    /\ status' = "complete"
    /\ observed' = TRUE
    /\ coveredRules' = Rules
    /\ queryStatuses' = [query \in QueryIds |-> "complete"]
    /\ emptyResult' = FALSE
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    hasNext, sawDenial, returnCalls, returnCost, returnBytes>>

MixedQueryFailures ==
    /\ phase = "reading"
    /\ pages > 0
    /\ phase' = "unavailable"
    /\ published' = FALSE
    /\ status' = "unavailable"
    /\ observed' = FALSE
    /\ coveredRules' = {}
    /\ queryStatuses' = [query \in QueryIds |->
        IF query = "q1" THEN "partial" ELSE IF query = "q2" THEN "throttled" ELSE "denied"]
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    emptyResult, hasNext, sawDenial, returnCalls, returnCost, returnBytes>>

ReturnWithUnavailablePrefix ==
    /\ phase = "reading"
    /\ phase' = "unavailable"
    /\ published' = FALSE
    /\ status' = "unavailable"
    /\ observed' = FALSE
    /\ coveredRules' = {}
    /\ queryStatuses' = [query \in QueryIds |-> "unavailable"]
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    emptyResult, hasNext, sawDenial, returnCalls, returnCost, returnBytes>>

SourceDenial ==
    /\ phase = "reading"
    /\ phase' = "unavailable"
    /\ published' = FALSE
    /\ status' = "unavailable"
    /\ observed' = FALSE
    /\ coveredRules' = {}
    /\ queryStatuses' = [query \in QueryIds |-> "unavailable"]
    /\ emptyResult' = FALSE
    /\ sawDenial' = TRUE
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    hasNext, returnCalls, returnCost, returnBytes>>

BudgetExhausted ==
    /\ phase \in {"ready", "reading"}
    /\ ~CanCharge
    /\ phase' = "unavailable"
    /\ published' = FALSE
    /\ status' = "unavailable"
    /\ observed' = FALSE
    /\ coveredRules' = {}
    /\ queryStatuses' = [query \in QueryIds |-> "unavailable"]
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    emptyResult, hasNext, sawDenial, returnCalls, returnCost, returnBytes>>

CompleteEmptyRead ==
    /\ phase = "reading"
    /\ ~hasNext
    /\ phase' = "published"
    /\ published' = TRUE
    /\ status' = "complete"
    /\ observed' = TRUE
    /\ coveredRules' = {}
    /\ queryStatuses' = [query \in QueryIds |-> "complete"]
    /\ emptyResult' = TRUE
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    hasNext, sawDenial, returnCalls, returnCost, returnBytes>>

DeadlinePasses ==
    /\ phase \in {"idle", "ready", "reading"}
    /\ timeLeft > 0
    /\ timeLeft' = timeLeft - 1
    /\ UNCHANGED <<phase, consent, calls, pages, cost, bytes, requestNo,
                    published, status, observed, coveredRules, sawDenial, emptyResult,
                    queryStatuses, hasNext, returnCalls, returnCost, returnBytes>>

BeginNextRequest ==
    /\ phase \in {"published", "unavailable"}
    /\ requestNo < 3
    /\ phase' = "idle"
    /\ requestNo' = requestNo + 1
    /\ consent' = FALSE
    /\ calls' = 0
    /\ pages' = 0
    /\ cost' = 0
    /\ bytes' = 0
    /\ emptyResult' = FALSE
    /\ hasNext' = FALSE
    /\ published' = FALSE
    /\ status' = "none"
    /\ observed' = FALSE
    /\ coveredRules' = {}
    /\ queryStatuses' = [query \in QueryIds |-> "none"]
    /\ UNCHANGED <<timeLeft, sawDenial, returnCalls, returnCost, returnBytes>>

Return ==
    /\ phase \in {"published", "unavailable"}
    /\ phase' = "returned"
    /\ returnCalls' = calls
    /\ returnCost' = cost
    /\ returnBytes' = bytes
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    published, status, observed, coveredRules, sawDenial, emptyResult, queryStatuses, hasNext>>

Terminal ==
    /\ phase = "returned"
    /\ UNCHANGED vars

Next == GrantConsent \/ RefuseConsent \/ StartRead \/ FollowCursor \/ CompleteRead
        \/ CompleteEmptyRead \/ SourceDenial \/ MixedQueryFailures \/ BudgetExhausted \/ DeadlinePasses \/ ReturnWithUnavailablePrefix \/ BeginNextRequest
        \/ Return \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ consent \in BOOLEAN
    /\ calls \in 0..MaxCalls
    /\ pages \in 0..MaxPages
    /\ cost \in 0..CostLimit
    /\ bytes \in 0..ByteLimit
    /\ timeLeft \in 0..TimeLimit
    /\ requestNo \in 1..3
    /\ published \in BOOLEAN
    /\ status \in Statuses
    /\ observed \in BOOLEAN
    /\ coveredRules \subseteq Rules
    /\ sawDenial \in BOOLEAN
    /\ emptyResult \in BOOLEAN
    /\ queryStatuses \in [QueryIds -> QueryStatuses]
    /\ hasNext \in BOOLEAN
    /\ returnCalls \in 0..MaxCalls
    /\ returnCost \in 0..CostLimit
    /\ returnBytes \in 0..ByteLimit

BudgetRespected ==
    /\ calls <= MaxCalls
    /\ pages <= MaxPages
    /\ cost <= CostLimit
    /\ bytes <= ByteLimit
    /\ calls = pages
ConsentBeforeCharge == calls > 0 => consent
NoFabricatedAbsence == status = "unavailable" => ~published /\ ~observed /\ coveredRules = {}
TwoRuleReuse == coveredRules = Rules => published /\ observed /\ status = "complete"
EmptyReadIsObserved == emptyResult => published /\ observed /\ status = "complete"
NoStalePublication == phase = "unavailable" => ~published /\ status = "unavailable"
NoCompletionWithoutTerminalPage == published =>
    pages > 0 /\ ~hasNext /\ phase \in {"published", "returned"}
NoWorkAfterReturn == phase = "returned" =>
    /\ calls = returnCalls
    /\ cost = returnCost
    /\ bytes = returnBytes
RecoveryAfterDenialIsComplete == sawDenial /\ phase = "published" =>
    requestNo > 1 /\ published /\ observed /\ status = "complete"
QueryStatusesMatchBatch ==
    /\ status = "complete" => \A query \in QueryIds: queryStatuses[query] = "complete"
    /\ status = "unavailable" => \A query \in QueryIds: queryStatuses[query] # "complete"
PreservedMixedQueryFailures ==
    queryStatuses["q1"] = "partial" =>
        /\ queryStatuses["q2"] = "throttled"
        /\ queryStatuses["q3"] = "denied"

NotReachedHappy == ~(phase = "published" /\ requestNo = 1 /\ pages = 1
                    /\ published /\ coveredRules = Rules)
NotReachedPartial == ~(phase = "unavailable" /\ pages > 0 /\ ~published
                       /\ status = "unavailable")
NotReachedDenial == ~(phase = "unavailable" /\ requestNo = 2 /\ sawDenial
                      /\ calls = 1 /\ ~published /\ coveredRules = {})
NotReachedExactBudget == ~(phase = "published" /\ calls = MaxCalls
                           /\ cost = CostLimit /\ bytes = ByteLimit)
NotReachedOverBudget == ~(phase = "unavailable" /\ calls = MaxCalls
                           /\ cost = CostLimit /\ ~published)
NotReachedRecovery == ~(phase = "published" /\ requestNo = 2 /\ sawDenial
                        /\ published /\ coveredRules = Rules)
NotReachedReturnStop == ~(phase = "returned" /\ calls = returnCalls
                          /\ calls = 1 /\ ~published)
NotReachedEmptyResult == ~(phase = "published" /\ emptyResult /\ observed
                           /\ status = "complete" /\ coveredRules = {})
NotReachedMixedFailures == ~(phase = "unavailable" /\ requestNo = 1 /\ pages = 1
    /\ queryStatuses = [query \in QueryIds |->
        IF query = "q1" THEN "partial" ELSE IF query = "q2" THEN "throttled" ELSE "denied"])
NoReadWithoutPositiveByteBudget == ByteLimit = 0 => calls = 0
====
