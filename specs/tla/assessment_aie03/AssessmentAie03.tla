---- MODULE AssessmentAie03 ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS MaxCalls, MaxPages, CostLimit, PageCost, ByteLimit, PageBytes, TimeLimit
Rules == {"rule-a", "rule-b"}
QueryOrder == <<"q1", "q2", "q3">>
QueryIds == {QueryOrder[i] : i \in 1..Len(QueryOrder)}
PartialFirstPage == <<"q1", "q2", "q3">>
DeniedFirstPage == <<"q3", "q2", "q1">>
PartialOnlyPage == <<"q2", "q1", "q3">>
FailurePages == {PartialFirstPage, DeniedFirstPage, PartialOnlyPage}
StoppingReasons == {"throttled", "denied"}
MixedStatuses == [query \in QueryIds |->
    IF query = "q1" THEN "partial" ELSE IF query = "q2" THEN "throttled" ELSE "denied"]
PartialStatuses == [query \in QueryIds |-> "partial"]
Arrival(page) ==
    [i \in 1..Len(page) |->
        <<page[i], IF page = PartialOnlyPage THEN "partial" ELSE MixedStatuses[page[i]]>>]
ReasonAt(arrival, query) ==
    LET entry == CHOOSE item \in {arrival[i] : i \in 1..Len(arrival)} : item[1] = query
    IN entry[2]
FirstReason(reasons, allowed) ==
    LET ranks == {i \in 1..Len(QueryOrder) : reasons[QueryOrder[i]] \in allowed}
    IN IF ranks = {} THEN "none"
       ELSE reasons[QueryOrder[CHOOSE i \in ranks : \A j \in ranks : i <= j]]
BatchReason(reasons) ==
    LET stopping == FirstReason(reasons, StoppingReasons)
    IN IF stopping # "none" THEN stopping ELSE FirstReason(reasons, {"partial"})
NoBatchReceipt ==
    [arrival |-> <<>>, reason |-> "none", stop |-> "none",
     nextDispatch |-> "none", callsAtFailure |-> 0]

QueryStatuses == {"none", "complete", "unavailable", "partial", "throttled", "denied"}
Phases == {"idle", "ready", "reading", "published", "unavailable", "returned"}
Statuses == {"none", "complete", "unavailable"}
VARIABLES phase, consent, calls, pages, cost, bytes, timeLeft, requestNo,
          published, status, observed, coveredRules, sawDenial, emptyResult,
          queryStatuses, hasNext, returnCalls, returnCost, returnBytes, batchReceipt
vars == <<phase, consent, calls, pages, cost, bytes, timeLeft, requestNo,
          published, status, observed, coveredRules, sawDenial, emptyResult,
          queryStatuses, hasNext, returnCalls, returnCost, returnBytes, batchReceipt>>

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
    /\ batchReceipt = NoBatchReceipt

GrantConsent ==
    /\ phase = "idle"
    /\ consent = FALSE
    /\ phase' = "ready"
    /\ consent' = TRUE
    /\ UNCHANGED <<calls, pages, cost, bytes, timeLeft, requestNo,
                    published, status, observed, coveredRules, sawDenial, emptyResult,
                    queryStatuses, hasNext, returnCalls, returnCost, returnBytes, batchReceipt>>

RefuseConsent ==
    /\ phase = "idle"
    /\ phase' = "unavailable"
    /\ status' = "unavailable"
    /\ published' = FALSE
    /\ observed' = FALSE
    /\ coveredRules' = {}
    /\ queryStatuses' = [query \in QueryIds |-> "unavailable"]
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    emptyResult, hasNext, sawDenial, returnCalls, returnCost, returnBytes, batchReceipt>>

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
                    coveredRules, emptyResult, sawDenial, queryStatuses, returnCalls, returnCost, returnBytes, batchReceipt>>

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
                    observed, coveredRules, emptyResult, queryStatuses, sawDenial, returnCalls, returnCost, returnBytes, batchReceipt>>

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
                    hasNext, sawDenial, returnCalls, returnCost, returnBytes, batchReceipt>>

MixedQueryFailures(page) ==
    /\ phase = "reading"
    /\ pages > 0
    /\ phase' = "unavailable"
    /\ published' = FALSE
    /\ status' = "unavailable"
    /\ observed' = FALSE
    /\ coveredRules' = {}
    /\ LET arrival == Arrival(page)
           reasons == [query \in QueryIds |-> ReasonAt(arrival, query)]
           selected == BatchReason(reasons)
       IN /\ queryStatuses' = reasons
          /\ batchReceipt' =
              [arrival |-> arrival, reason |-> selected,
               stop |-> IF selected \in StoppingReasons THEN selected ELSE "none",
               nextDispatch |-> "pending", callsAtFailure |-> calls]
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    emptyResult, hasNext, sawDenial, returnCalls, returnCost, returnBytes>>

TryFollowingDispatch ==
    /\ phase = "unavailable"
    /\ batchReceipt.nextDispatch = "pending"
    /\ CanCharge
    /\ IF batchReceipt.stop = "none" THEN
          /\ batchReceipt' = [batchReceipt EXCEPT !.nextDispatch = "allowed"]
          /\ calls' = calls + 1 /\ pages' = pages + 1
          /\ cost' = cost + PageCost /\ bytes' = bytes + PageBytes
       ELSE
          /\ batchReceipt' = [batchReceipt EXCEPT !.nextDispatch = "blocked"]
          /\ UNCHANGED <<calls, pages, cost, bytes>>
    /\ UNCHANGED <<phase, consent, timeLeft, requestNo, published, status, observed,
                    coveredRules, emptyResult, hasNext, sawDenial, queryStatuses,
                    returnCalls, returnCost, returnBytes>>

ReturnWithUnavailablePrefix ==
    /\ phase = "reading"
    /\ phase' = "unavailable"
    /\ published' = FALSE
    /\ status' = "unavailable"
    /\ observed' = FALSE
    /\ coveredRules' = {}
    /\ queryStatuses' = [query \in QueryIds |-> "unavailable"]
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    emptyResult, hasNext, sawDenial, returnCalls, returnCost, returnBytes, batchReceipt>>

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
                    hasNext, returnCalls, returnCost, returnBytes, batchReceipt>>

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
                    emptyResult, hasNext, sawDenial, returnCalls, returnCost, returnBytes, batchReceipt>>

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
                    hasNext, sawDenial, returnCalls, returnCost, returnBytes, batchReceipt>>

DeadlinePasses ==
    /\ phase \in {"idle", "ready", "reading"}
    /\ timeLeft > 0
    /\ timeLeft' = timeLeft - 1
    /\ UNCHANGED <<phase, consent, calls, pages, cost, bytes, requestNo,
                    published, status, observed, coveredRules, sawDenial, emptyResult,
                    queryStatuses, hasNext, returnCalls, returnCost, returnBytes, batchReceipt>>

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
    /\ batchReceipt' = NoBatchReceipt
    /\ UNCHANGED <<timeLeft, sawDenial, returnCalls, returnCost, returnBytes>>

Return ==
    /\ phase \in {"published", "unavailable"}
    /\ phase' = "returned"
    /\ returnCalls' = calls
    /\ returnCost' = cost
    /\ returnBytes' = bytes
    /\ UNCHANGED <<consent, calls, pages, cost, bytes, timeLeft, requestNo,
                    published, status, observed, coveredRules, sawDenial, emptyResult, queryStatuses, hasNext, batchReceipt>>

Terminal ==
    /\ phase = "returned"
    /\ UNCHANGED vars

Next == GrantConsent \/ RefuseConsent \/ StartRead \/ FollowCursor \/ CompleteRead
        \/ CompleteEmptyRead \/ SourceDenial \/ BudgetExhausted \/ DeadlinePasses
        \/ (\E page \in FailurePages : MixedQueryFailures(page)) \/ TryFollowingDispatch
        \/ ReturnWithUnavailablePrefix \/ BeginNextRequest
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
    /\ batchReceipt.arrival \in {<<>>} \cup {Arrival(page) : page \in FailurePages}
    /\ batchReceipt.reason \in {"none", "partial"} \cup StoppingReasons
    /\ batchReceipt.stop \in {"none"} \cup StoppingReasons
    /\ batchReceipt.nextDispatch \in {"none", "pending", "allowed", "blocked"}
    /\ batchReceipt.callsAtFailure \in 0..MaxCalls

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
    batchReceipt.arrival \in {Arrival(PartialFirstPage), Arrival(DeniedFirstPage)} =>
        queryStatuses = MixedStatuses
PageBatchReasonAndDispatchMatch ==
    /\ (batchReceipt.arrival \in {Arrival(PartialFirstPage), Arrival(DeniedFirstPage)} =>
        /\ batchReceipt.reason = "throttled" /\ batchReceipt.stop = "throttled"
        /\ batchReceipt.nextDispatch \in {"pending", "blocked"}
        /\ calls = batchReceipt.callsAtFailure)
    /\ (batchReceipt.arrival = Arrival(PartialOnlyPage) =>
        /\ queryStatuses = PartialStatuses
        /\ batchReceipt.reason = "partial" /\ batchReceipt.stop = "none"
        /\ batchReceipt.nextDispatch \in {"pending", "allowed"}
        /\ calls = batchReceipt.callsAtFailure +
            (IF batchReceipt.nextDispatch = "allowed" THEN 1 ELSE 0))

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
NotReachedMixedPartialFirstBlocked ==
    ~(batchReceipt.arrival = Arrival(PartialFirstPage)
      /\ batchReceipt.reason = "throttled" /\ batchReceipt.nextDispatch = "blocked")
NotReachedMixedDeniedFirstBlocked ==
    ~(batchReceipt.arrival = Arrival(DeniedFirstPage)
      /\ batchReceipt.reason = "throttled" /\ batchReceipt.nextDispatch = "blocked")
NotReachedPartialOnlyContinues ==
    ~(batchReceipt.arrival = Arrival(PartialOnlyPage)
      /\ batchReceipt.reason = "partial" /\ batchReceipt.nextDispatch = "allowed")
NoReadWithoutPositiveByteBudget == ByteLimit = 0 => calls = 0
====
