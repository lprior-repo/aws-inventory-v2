---- MODULE AssessmentAib12 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANTS Scenario, CommittedAmount, UtilizedAmount
Scenarios == {"happy", "failure", "edge", "zero", "identity", "unavailable", "charge-mismatch", "partial-undercharge", "partial-overcharge", "partial-undercharge-boundary", "partial-equalcharge-boundary", "boundary-recovery"}
UnknownValue == [tag |-> "unknown", amount |-> 0]
NoValue == [tag |-> "none", amount |-> 0]
KnownAmount(value) == [tag |-> "known", amount |-> value]
UnknownRatio == [tag |-> "unknown", numerator |-> 0, denominator |-> 0]
NoRatio == [tag |-> "none", numerator |-> 0, denominator |-> 0]
KnownRatio(numerator, denominator) ==
    [tag |-> "known", numerator |-> numerator, denominator |-> denominator]
IsKnownAmount(value) == value \in [tag : {"known"}, amount : Int]
IsUnknownValue(value) == value \in [tag : {"unknown"}, amount : {0}]
IsNoValue(value) == value \in [tag : {"none"}, amount : {0}]
IsAmountValue(value) ==
    IsKnownAmount(value) \/ IsUnknownValue(value) \/ IsNoValue(value)
IsAmountOption(value) == IsAmountValue(value)
IsKnownRatio(value) == value \in [tag : {"known"}, numerator : Int, denominator : Int]
IsUnknownRatio(value) == value \in [tag : {"unknown"}, numerator : {0}, denominator : {0}]
IsNoRatio(value) == value \in [tag : {"none"}, numerator : {0}, denominator : {0}]
IsRatioRecord(value) == IsKnownRatio(value) \/ IsUnknownRatio(value) \/ IsNoRatio(value)
IsRatioOption(value) == IsRatioRecord(value)
AmountEquals(left, right) ==
    IF IsKnownAmount(left) /\ IsKnownAmount(right)
    THEN left.amount = right.amount
    ELSE IF IsUnknownValue(left) /\ IsUnknownValue(right)
         THEN TRUE
         ELSE IF IsNoValue(left) /\ IsNoValue(right) THEN TRUE ELSE FALSE
WindowAmountOptionsValid(window) ==
    IF window.coverage = "missing"
    THEN IsUnknownValue(window.committed_amount) /\ IsUnknownValue(window.utilized_amount)
    ELSE IF window.coverage = "partial"
         THEN IsKnownAmount(window.committed_amount) /\ IsKnownAmount(window.utilized_amount)
         ELSE IF window.coverage = "complete"
              THEN IsKnownAmount(window.committed_amount)
                   /\ (IsKnownAmount(window.utilized_amount)
                       \/ IsUnknownValue(window.utilized_amount))
              ELSE FALSE
ResultAmountOptionsValid(result) ==
    /\ IsAmountOption(result.committed_amount)
    /\ IsAmountOption(result.utilized_amount)
    /\ IsAmountOption(result.unused_amount)
    /\ IsAmountOption(result.coverage_qualified_amount)
    /\ IsRatioOption(result.utilization_ratio)
ResultStateOptionsValid(result) ==
    /\ ResultAmountOptionsValid(result)
    /\ IF result.status = "complete"
       THEN /\ result.coverage = "complete"
            /\ IsKnownAmount(result.committed_amount)
            /\ IsKnownAmount(result.utilized_amount)
            /\ IsKnownAmount(result.unused_amount)
            /\ IsKnownRatio(result.utilization_ratio)
            /\ IsKnownAmount(result.coverage_qualified_amount)
       ELSE IF result.status = "partial"
            THEN /\ result.coverage = "partial"
                 /\ IsKnownAmount(result.committed_amount)
                 /\ IsKnownAmount(result.utilized_amount)
                 /\ IsUnknownValue(result.unused_amount)
                 /\ IsUnknownRatio(result.utilization_ratio)
                 /\ IsKnownAmount(result.coverage_qualified_amount)
            ELSE IF result.status = "unknown"
                 THEN /\ result.coverage = "missing"
                      /\ result.reason \in {"missing-window", "currency-mismatch", "invalid-amounts",
                                             "duplicate-windows", "mismatched-interval", "charge-does-not-reconcile"}
                      /\ IsUnknownValue(result.committed_amount)
                      /\ IsUnknownValue(result.utilized_amount)
                      /\ IsUnknownValue(result.unused_amount)
                      /\ IsUnknownRatio(result.utilization_ratio)
                      /\ IsUnknownValue(result.coverage_qualified_amount)
                 ELSE IF result.status = "pending"
                      THEN /\ result.coverage = "pending"
                           /\ IsUnknownValue(result.committed_amount)
                           /\ IsUnknownValue(result.utilized_amount)
                           /\ IsUnknownValue(result.unused_amount)
                           /\ IsUnknownRatio(result.utilization_ratio)
                           /\ IsUnknownValue(result.coverage_qualified_amount)
                      ELSE IF result.status = "none"
                           THEN /\ result.coverage = "none"
                                /\ IsNoValue(result.committed_amount)
                                /\ IsNoValue(result.utilized_amount)
                                /\ IsNoValue(result.unused_amount)
                                /\ IsNoRatio(result.utilization_ratio)
                                /\ IsNoValue(result.coverage_qualified_amount)
                           ELSE FALSE
ASSUME Scenario \in Scenarios
ASSUME CommittedAmount \in 5..100
ASSUME UtilizedAmount \in 0..CommittedAmount

RiIdentity ==
    [region |-> "us-east-1", account |-> "123456789012",
     service |-> "ec2", resource_id |-> "ri-123"]
Commitment ==
     [ri_identity |-> RiIdentity,
     currency |-> "USD",
     window_start |-> 0,
     window_end |-> 60,
     committed_amount |-> KnownAmount(CommittedAmount)]

NoWindow ==
    [identity |-> RiIdentity, currency |-> Commitment.currency,
     window_start |-> Commitment.window_start, window_end |-> Commitment.window_end,
     coverage |-> "missing", committed_amount |-> UnknownValue, utilized_amount |-> UnknownValue]
CompleteWindow ==
    [identity |-> Commitment.ri_identity,
     currency |-> Commitment.currency,
     window_start |-> Commitment.window_start,
     window_end |-> Commitment.window_end,
     coverage |-> "complete",      committed_amount |-> Commitment.committed_amount,
     utilized_amount |-> KnownAmount(UtilizedAmount)]
ZeroUtilizationWindow == [CompleteWindow EXCEPT !.utilized_amount = KnownAmount(0)]
PartialWindow ==
    [CompleteWindow EXCEPT !.coverage = "partial", !.utilized_amount = KnownAmount(3)]
PartialUnderchargeWindow ==
    [PartialWindow EXCEPT
        !.committed_amount = KnownAmount(Commitment.committed_amount.amount + 5),
        !.utilized_amount = KnownAmount(Commitment.committed_amount.amount - 2)]
PartialOverchargeWindow ==
    [PartialWindow EXCEPT
        !.committed_amount = KnownAmount(Commitment.committed_amount.amount + 5),
        !.utilized_amount = KnownAmount(Commitment.committed_amount.amount + 2)]
PartialOverCommittedAtChargeWindow ==
    [PartialWindow EXCEPT
        !.committed_amount = KnownAmount(Commitment.committed_amount.amount + 5),
        !.utilized_amount = Commitment.committed_amount]
PartialOverchargeUnderChargeWindow ==
    [PartialWindow EXCEPT
        !.committed_amount = KnownAmount(Commitment.committed_amount.amount + 5),
        !.utilized_amount = KnownAmount(Commitment.committed_amount.amount - 1)]
ChargeMismatchedWindow ==
    [CompleteWindow EXCEPT
        !.committed_amount = KnownAmount(Commitment.committed_amount.amount - 1),
        !.utilized_amount =
            KnownAmount(IF UtilizedAmount < Commitment.committed_amount.amount
                        THEN UtilizedAmount
                        ELSE Commitment.committed_amount.amount - 1)]
LeadingPartialWindow ==
    [PartialWindow EXCEPT !.window_end = 30, !.utilized_amount = KnownAmount(2)]
MismatchedWindow ==
    [CompleteWindow EXCEPT !.identity = [RiIdentity EXCEPT !.resource_id = "ri-124"]]
CurrencyMismatchedWindow == [CompleteWindow EXCEPT !.currency = "EUR"]
ResourceMismatchedWindow ==
    [CompleteWindow EXCEPT !.identity = [RiIdentity EXCEPT !.resource_id = "ri-999"]]
RegionMismatchedWindow ==
    [CompleteWindow EXCEPT !.identity = [RiIdentity EXCEPT !.region = "us-west-2"]]
AccountMismatchedWindow ==
    [CompleteWindow EXCEPT !.identity = [RiIdentity EXCEPT !.account = "999999999999"]]
ServiceMismatchedWindow ==
    [CompleteWindow EXCEPT !.identity = [RiIdentity EXCEPT !.service = "rds"]]
OvercommittedWindow ==
    [CompleteWindow EXCEPT !.utilized_amount = KnownAmount(Commitment.committed_amount.amount + 1)]

WindowIdentityMatches(window) ==
    window.identity = Commitment.ri_identity
MatchingWindowAtRequestedInterval(window) ==
    /\ WindowIdentityMatches(window)
    /\ window.window_start = Commitment.window_start
    /\ window.window_end = Commitment.window_end
MatchingCompleteWindow(window) ==
    /\ window.coverage = "complete"
    /\ MatchingWindowAtRequestedInterval(window)
    /\ window.currency = Commitment.currency
    /\ IF IsKnownAmount(window.committed_amount) /\ IsKnownAmount(window.utilized_amount)
       THEN window.utilized_amount.amount \in 0..window.committed_amount.amount
       ELSE FALSE
CompleteMatchingWindow(window) ==
    /\ MatchingCompleteWindow(window)
    /\ IF IsKnownAmount(window.committed_amount) /\ IsKnownAmount(window.utilized_amount)
       THEN AmountEquals(window.committed_amount, Commitment.committed_amount)
       ELSE FALSE
ChargeMismatchEvidence(window) ==
    /\ MatchingCompleteWindow(window)
    /\ IF IsKnownAmount(window.committed_amount) /\ IsKnownAmount(window.utilized_amount)
       THEN /\ ~AmountEquals(window.committed_amount, Commitment.committed_amount)
            /\ window.committed_amount.amount > 0
            /\ window.utilized_amount.amount \in 0..window.committed_amount.amount
       ELSE FALSE
WrongIntervalEvidence(window) ==
    /\ window.coverage # "missing"
    /\ WindowIdentityMatches(window)
    /\ ~MatchingWindowAtRequestedInterval(window)
InvalidCompleteAmountsEvidence(window) ==
    /\ window.coverage = "complete"
    /\ MatchingWindowAtRequestedInterval(window)
    /\ window.currency = Commitment.currency
    /\ IF IsKnownAmount(window.committed_amount) /\ IsKnownAmount(window.utilized_amount)
       THEN \/ window.committed_amount.amount <= 0
            \/ window.utilized_amount.amount < 0
            \/ window.utilized_amount.amount > window.committed_amount.amount
       ELSE FALSE
ResourceMismatchEvidence(window) ==
    /\ window.identity # Commitment.ri_identity
    /\ window.window_start = Commitment.window_start
    /\ window.window_end = Commitment.window_end
    /\ window.coverage = "complete"
    /\ window.currency = Commitment.currency
    /\ AmountEquals(window.committed_amount, Commitment.committed_amount)
    /\ IF IsKnownAmount(window.utilized_amount)
       THEN window.utilized_amount.amount \in 0..Commitment.committed_amount.amount
       ELSE FALSE
IdentityMismatchEvidence(window) == ResourceMismatchEvidence(window)
ZeroUtilizationEvidence(window) ==
    /\ MatchingCompleteWindow(window)
    /\ AmountEquals(window.utilized_amount, KnownAmount(0))
UnavailableUsage(window) == window = NoWindow
PartialWindowIsProperSubwindow(window) ==
    IF window.coverage = "missing"
    THEN FALSE
    ELSE /\ window.window_start \in Commitment.window_start..(Commitment.window_end - 1)
         /\ window.window_end \in (Commitment.window_start + 1)..Commitment.window_end
         /\ window.window_start < window.window_end
         /\ (window.window_start # Commitment.window_start
             \/ window.window_end # Commitment.window_end)
 PartialMatchingWindow(window) ==
    /\ window.coverage = "partial"
    /\ MatchingWindowAtRequestedInterval(window)
    /\ window.currency = Commitment.currency
    /\ IF IsKnownAmount(window.committed_amount) /\ IsKnownAmount(window.utilized_amount)
         THEN /\ window.committed_amount.amount >= 0
            /\ window.utilized_amount.amount \in 0..window.committed_amount.amount
            /\ window.utilized_amount.amount <= Commitment.committed_amount.amount
       ELSE FALSE
PartialOverchargeEvidence(window) ==
    /\ window.coverage = "partial"
    /\ MatchingWindowAtRequestedInterval(window)
    /\ window.currency = Commitment.currency
    /\ IF IsKnownAmount(window.committed_amount) /\ IsKnownAmount(window.utilized_amount)
       THEN /\ window.utilized_amount.amount > Commitment.committed_amount.amount
            /\ window.utilized_amount.amount <= window.committed_amount.amount
       ELSE FALSE
PartialOverCommittedEvidence(window) ==
    /\ window.coverage = "partial"
    /\ MatchingWindowAtRequestedInterval(window)
    /\ window.currency = Commitment.currency
    /\ IF IsKnownAmount(window.committed_amount) /\ IsKnownAmount(window.utilized_amount)
       THEN /\ window.committed_amount.amount > Commitment.committed_amount.amount
            /\ window.utilized_amount.amount \in 0..Commitment.committed_amount.amount
       ELSE FALSE

 UnknownResult ==
    [status |-> "unknown", coverage |-> "missing", reason |-> "missing-window",
     committed_amount |-> UnknownValue, utilized_amount |-> UnknownValue, unused_amount |-> UnknownValue,
     utilization_ratio |-> UnknownRatio, coverage_qualified_amount |-> UnknownValue]
UnknownAmountsResult == [UnknownResult EXCEPT !.reason = "invalid-amounts"]
CurrencyMismatchResult == [UnknownResult EXCEPT !.reason = "currency-mismatch"]
DuplicateWindowsResult == [UnknownResult EXCEPT !.reason = "duplicate-windows"]
MismatchedIntervalResult == [UnknownResult EXCEPT !.reason = "mismatched-interval"]
ChargeDoesNotReconcileResult == [UnknownResult EXCEPT !.reason = "charge-does-not-reconcile"]
UnknownResults == {UnknownResult, UnknownAmountsResult, CurrencyMismatchResult,
                   DuplicateWindowsResult, MismatchedIntervalResult, ChargeDoesNotReconcileResult}
PendingResult ==
    [status |-> "pending", coverage |-> "pending",
     committed_amount |-> UnknownValue, utilized_amount |-> UnknownValue, unused_amount |-> UnknownValue,
     utilization_ratio |-> UnknownRatio, coverage_qualified_amount |-> UnknownValue]
Assess(window) ==
    IF CompleteMatchingWindow(window)
     THEN [status |-> "complete", coverage |-> "complete",
          committed_amount |-> window.committed_amount,
          utilized_amount |-> window.utilized_amount,
          unused_amount |-> KnownAmount(Commitment.committed_amount.amount - window.utilized_amount.amount),
          utilization_ratio |-> KnownRatio(window.utilized_amount.amount,
                                            Commitment.committed_amount.amount),
          coverage_qualified_amount |-> window.utilized_amount]
     ELSE IF PartialMatchingWindow(window)
    THEN [status |-> "partial", coverage |-> "partial",
          committed_amount |-> window.committed_amount,
          utilized_amount |-> window.utilized_amount,
          unused_amount |-> UnknownValue, utilization_ratio |-> UnknownRatio,
          coverage_qualified_amount |-> window.utilized_amount]
     ELSE IF window.identity # Commitment.ri_identity
          THEN UnknownResult
          ELSE IF WrongIntervalEvidence(window)
               THEN MismatchedIntervalResult
               ELSE IF window.currency # Commitment.currency
                    THEN CurrencyMismatchResult
                    ELSE IF PartialOverchargeEvidence(window) \/ InvalidCompleteAmountsEvidence(window)
                         THEN UnknownAmountsResult
                         ELSE IF ChargeMismatchEvidence(window)
                              THEN ChargeDoesNotReconcileResult
                              ELSE UnknownResult

Calls ==
    CASE Scenario = "happy" -> <<CompleteWindow>>
       [] Scenario = "zero" -> <<CompleteWindow, ZeroUtilizationWindow>>
       [] Scenario = "identity" -> <<ResourceMismatchedWindow, RegionMismatchedWindow,
                                      AccountMismatchedWindow, ServiceMismatchedWindow,
                                      CurrencyMismatchedWindow>>
       [] Scenario = "unavailable" -> <<CompleteWindow, NoWindow>>
       [] Scenario = "charge-mismatch" -> <<ChargeMismatchedWindow>>
       [] Scenario = "partial-undercharge" -> <<PartialUnderchargeWindow>>
       [] Scenario = "partial-overcharge" -> <<PartialOverchargeWindow>>
       [] Scenario = "partial-undercharge-boundary" -> <<PartialOverchargeUnderChargeWindow>>
       [] Scenario = "partial-equalcharge-boundary" -> <<PartialOverCommittedAtChargeWindow>>
       [] Scenario = "boundary-recovery" ->
          <<ResourceMismatchedWindow, RegionMismatchedWindow,
            AccountMismatchedWindow, ServiceMismatchedWindow,
            NoWindow, CompleteWindow>>
       [] Scenario = "failure" ->
          <<CompleteWindow, NoWindow, CompleteWindow, CompleteWindow, MismatchedWindow, OvercommittedWindow>>
       [] OTHER -> <<PartialWindow, LeadingPartialWindow>>
CallLimit == Len(Calls)
InputWindows(index) ==
    IF Calls[index] = NoWindow
    THEN <<>>
    ELSE IF Scenario = "failure" /\ index = 4
         THEN <<CompleteWindow, CompleteWindow>>
         ELSE <<Calls[index]>>
DuplicateMatchingWindows(index) ==
    \E left \in 1..Len(InputWindows(index)) :
        \E right \in (left + 1)..Len(InputWindows(index)) :
            /\ MatchingWindowAtRequestedInterval(InputWindows(index)[left])
            /\ MatchingWindowAtRequestedInterval(InputWindows(index)[right])
AssessCall(index) ==
     IF Len(InputWindows(index)) = 0
     THEN UnknownResult
     ELSE IF DuplicateMatchingWindows(index)
          THEN DuplicateWindowsResult
          ELSE Assess(Calls[index])
NoResult ==
     [status |-> "none", coverage |-> "none", committed_amount |-> NoValue, utilized_amount |-> NoValue,
     unused_amount |-> NoValue, utilization_ratio |-> NoRatio,
     coverage_qualified_amount |-> NoValue]
 ResultDomain ==
     UnknownResults \cup
     {NoResult, PendingResult, Assess(CompleteWindow),
     Assess(ZeroUtilizationWindow), Assess(LeadingPartialWindow), Assess(PartialWindow),
     Assess(PartialUnderchargeWindow), Assess(PartialOverchargeWindow),
     Assess(PartialOverchargeUnderChargeWindow), Assess(PartialOverCommittedAtChargeWindow),
     Assess(ChargeMismatchedWindow),
     Assess(CurrencyMismatchedWindow)}
 WindowDomain ==
    {NoWindow, CompleteWindow, ZeroUtilizationWindow, LeadingPartialWindow,
     PartialWindow, PartialUnderchargeWindow, PartialOverchargeWindow,
     PartialOverchargeUnderChargeWindow, PartialOverCommittedAtChargeWindow, ChargeMismatchedWindow,
     MismatchedWindow, CurrencyMismatchedWindow, ResourceMismatchedWindow,
     RegionMismatchedWindow, AccountMismatchedWindow, ServiceMismatchedWindow,
     OvercommittedWindow}

VARIABLES phase, call, public_call, public_result, consumer_call,
          consumer_result, history, consumer_history, publication_history
vars == <<phase, call, public_call, public_result, consumer_call,
          consumer_result, history, consumer_history, publication_history>>
Init ==
    /\ phase = "ready" /\ call = 1 /\ public_call = 0
    /\ public_result = NoResult /\ consumer_call = 0
    /\ consumer_result = PendingResult /\ history = <<>>
    /\ consumer_history = <<>> /\ publication_history = <<>>
ConsumerView == consumer_result
Evaluate ==
    /\ phase = "ready" /\ call \in 1..CallLimit
    /\ public_call' = call /\ public_result' = AssessCall(call)
    /\ consumer_result' = IF AssessCall(call).status = "unknown"
                           THEN AssessCall(call) ELSE PendingResult
    /\ history' = Append(history, AssessCall(call))
    /\ phase' = "evaluated"
    /\ UNCHANGED <<call, consumer_call, consumer_history, publication_history>>
PublishConsumer ==
    /\ phase = "evaluated" /\ ~(Scenario = "failure" /\ call = 2)
    /\ consumer_call' = call /\ consumer_result' = public_result
    /\ consumer_history' = Append(consumer_history, public_result)
    /\ publication_history' = Append(publication_history, "published")
    /\ phase' = "published"
    /\ UNCHANGED <<call, public_call, public_result, history>>
FailPublication ==
    /\ Scenario = "failure" /\ call = 2 /\ Calls[call] = NoWindow
    /\ phase = "evaluated" /\ consumer_call' = call
    /\ consumer_result' = UnknownResult
    /\ consumer_history' = Append(consumer_history, UnknownResult)
    /\ publication_history' = Append(publication_history, "failed")
    /\ phase' = "published"
    /\ UNCHANGED <<call, public_call, public_result, history>>
Consume ==
    /\ phase = "published"
    /\ IF call < CallLimit
       THEN /\ phase' = "ready" /\ call' = call + 1 /\ consumer_result' = PendingResult
       ELSE /\ phase' = "done" /\ call' = call /\ consumer_result' = consumer_result
    /\ UNCHANGED <<public_call, public_result, consumer_call,
                    history, consumer_history, publication_history>>
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ PublishConsumer \/ FailPublication \/ Consume \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "evaluated", "published", "done"}
    /\ call \in 1..CallLimit /\ public_call \in 0..CallLimit
    /\ public_result \in ResultDomain /\ ResultStateOptionsValid(public_result)
    /\ consumer_call \in 0..CallLimit
    /\ consumer_result \in ResultDomain /\ ResultStateOptionsValid(consumer_result)
    /\ history \in Seq(ResultDomain) /\ consumer_history \in Seq(ResultDomain)
    /\ publication_history \in Seq({"published", "failed"})
    /\ Len(history) <= CallLimit /\ Len(consumer_history) <= CallLimit
    /\ Len(publication_history) <= CallLimit
    /\ \A i \in 1..Len(history) : ResultStateOptionsValid(history[i])
    /\ \A i \in 1..Len(consumer_history) : ResultStateOptionsValid(consumer_history[i])
    /\ Calls \in Seq(WindowDomain) /\ Len(Calls) = CallLimit
    /\ \A window \in WindowDomain : WindowAmountOptionsValid(window)
    /\ \A result \in ResultDomain : ResultStateOptionsValid(result)
    /\ \A i \in 1..CallLimit : InputWindows(i) \in Seq(WindowDomain)
    /\ \A i \in 1..CallLimit : Len(InputWindows(i)) \in 0..2
    /\ Commitment.committed_amount.amount \in 5..100
 CompleteResultMatches(window, result) ==
    IF CompleteMatchingWindow(window) /\ result.status = "complete"
    THEN /\ ResultStateOptionsValid(result)
         /\ result.status = "complete"
         /\ AmountEquals(window.committed_amount, Commitment.committed_amount)
         /\ AmountEquals(result.committed_amount, window.committed_amount)
         /\ AmountEquals(result.utilized_amount, window.utilized_amount)
         /\ AmountEquals(result.unused_amount,
                        KnownAmount(Commitment.committed_amount.amount - window.utilized_amount.amount))
         /\ result.utilization_ratio = KnownRatio(window.utilized_amount.amount,
                                                   Commitment.committed_amount.amount)
         /\ AmountEquals(result.coverage_qualified_amount, window.utilized_amount)
    ELSE FALSE
PartialResultMatches(window, result) ==
    IF PartialMatchingWindow(window) /\ result.status = "partial"
    THEN /\ ResultStateOptionsValid(result)
         /\ result.status = "partial"
         /\ AmountEquals(result.committed_amount, window.committed_amount)
         /\ AmountEquals(result.utilized_amount, window.utilized_amount)
         /\ IsUnknownValue(result.unused_amount) /\ IsUnknownRatio(result.utilization_ratio)
         /\ AmountEquals(result.coverage_qualified_amount, window.utilized_amount)
    ELSE FALSE
 UnknownResultMatches(result) ==
    /\ result.status = "unknown" /\ result.coverage = "missing"
    /\ result.reason \in {"missing-window", "currency-mismatch", "invalid-amounts",
                            "duplicate-windows", "mismatched-interval", "charge-does-not-reconcile"}
    /\ IsUnknownValue(result.committed_amount)
    /\ IsUnknownValue(result.utilized_amount) /\ IsUnknownValue(result.unused_amount)
    /\ IsUnknownRatio(result.utilization_ratio)
    /\ IsUnknownValue(result.coverage_qualified_amount)
 NoUtilizationAmounts(result) ==
    /\ IsUnknownValue(result.committed_amount)
    /\ IsUnknownValue(result.utilized_amount) /\ IsUnknownValue(result.unused_amount)
    /\ IsUnknownRatio(result.utilization_ratio) /\ IsUnknownValue(result.coverage_qualified_amount)
ResultMatchesOracle(window, result) ==
    IF CompleteMatchingWindow(window) THEN CompleteResultMatches(window, result)
    ELSE IF PartialMatchingWindow(window) THEN PartialResultMatches(window, result)
          ELSE IF window.identity # Commitment.ri_identity
               THEN result = UnknownResult
               ELSE IF WrongIntervalEvidence(window)
                    THEN result = MismatchedIntervalResult
                    ELSE IF window.currency # Commitment.currency
                         THEN result = CurrencyMismatchResult
                         ELSE IF PartialOverchargeEvidence(window) \/ InvalidCompleteAmountsEvidence(window)
                              THEN result = UnknownAmountsResult
                              ELSE IF ChargeMismatchEvidence(window)
                                   THEN result = ChargeDoesNotReconcileResult
                                   ELSE result = UnknownResult
ResultMatchesCall(index, result) ==
    IF DuplicateMatchingWindows(index)
     THEN result = DuplicateWindowsResult
    ELSE ResultMatchesOracle(Calls[index], result)
PublicResultMatchesOracle ==
    /\ IF public_call = 0
       THEN public_result = NoResult
       ELSE ResultMatchesCall(public_call, public_result)
    /\ (Len(history) = 0 => public_call = 0)
    /\ (Len(history) > 0 => public_call = Len(history))
    /\ (Len(history) > 0 => public_result = history[Len(history)])
EvaluatedConsumerResultMatchesOracle ==
     IF (\E rejection \in UnknownResults : ResultMatchesCall(call, rejection))
    THEN ResultMatchesCall(call, ConsumerView)
    ELSE ConsumerView = PendingResult
EvaluationIsNotPublishedToConsumer ==
    phase = "evaluated" =>
        /\ public_call = call
        /\ consumer_call # call
        /\ EvaluatedConsumerResultMatchesOracle
ConsumerPublicationMatchesVersion ==
    /\ consumer_call = Len(consumer_history)
    /\ Len(publication_history) = Len(consumer_history)
    /\ (phase \in {"ready", "evaluated"} => consumer_call = call - 1)
    /\ (phase \in {"published", "done"} => consumer_call = call)
    /\ \A i \in 1..Len(consumer_history) :
          (publication_history[i] = "published" =>
              consumer_history[i] = history[i])
    /\ \A i \in 1..Len(consumer_history) :
          (publication_history[i] = "failed" =>
              consumer_history[i] = UnknownResult)
ConsumerVisibleResultMatchesPhase ==
    /\ (phase = "ready" => ConsumerView = PendingResult)
    /\ (phase = "evaluated" => EvaluatedConsumerResultMatchesOracle)
    /\ (phase \in {"published", "done"} => ConsumerView = consumer_result)
ConsumerResultMatchesOracle ==
    /\ \A i \in 1..Len(consumer_history) :
          (publication_history[i] = "published" => consumer_history[i] = history[i])
    /\ \A i \in 1..Len(consumer_history) :
          (publication_history[i] = "failed" => consumer_history[i] = UnknownResult)
    /\ (phase = "ready" => consumer_result = PendingResult)
    /\ (phase = "evaluated" => EvaluatedConsumerResultMatchesOracle)
    /\ (phase \in {"published", "done"} => consumer_result = consumer_history[call])
    /\ (consumer_call = call => ResultMatchesCall(call, ConsumerView))
HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "evaluated" => Len(history) = call)
    /\ (phase \in {"published", "done"} => Len(history) = call)
    /\ Len(consumer_history) = consumer_call
    /\ Len(publication_history) = Len(consumer_history)
    /\ \A i \in 1..Len(history) : history[i] = AssessCall(i)
    /\ \A i \in 1..Len(consumer_history) :
          (publication_history[i] = "published" => consumer_history[i] = history[i])
    /\ \A i \in 1..Len(consumer_history) :
          (publication_history[i] = "failed" => consumer_history[i] = UnknownResult)
    /\ (public_call = 0 => public_result = NoResult)
    /\ (public_call > 0 => public_result = history[public_call])

AccountingIsExact ==
    \A i \in 1..Len(history) :
        IF history[i].status = "complete"
        THEN IF /\ IsKnownAmount(history[i].committed_amount)
                /\ IsKnownAmount(history[i].utilized_amount)
                /\ IsKnownAmount(history[i].unused_amount)
                /\ IsKnownAmount(Calls[i].committed_amount)
                /\ IsKnownAmount(Calls[i].utilized_amount)
                /\ IsKnownRatio(history[i].utilization_ratio)
              THEN /\ history[i].coverage = "complete"
                   /\ AmountEquals(history[i].committed_amount, Calls[i].committed_amount)
                   /\ AmountEquals(Calls[i].committed_amount, Commitment.committed_amount)
                   /\ AmountEquals(history[i].utilized_amount, Calls[i].utilized_amount)
                   /\ AmountEquals(history[i].unused_amount,
                                  KnownAmount(Commitment.committed_amount.amount - Calls[i].utilized_amount.amount))
                   /\ history[i].utilized_amount.amount + history[i].unused_amount.amount = Commitment.committed_amount.amount
                   /\ history[i].utilization_ratio.numerator = history[i].utilized_amount.amount
                   /\ history[i].utilization_ratio.denominator = Commitment.committed_amount.amount
                   /\ AmountEquals(history[i].coverage_qualified_amount, Calls[i].utilized_amount)
             ELSE FALSE
        ELSE TRUE
PartialEvidenceIsNotCompletion ==
    \A i \in 1..Len(history) : (history[i].status = "partial" =>
        /\ history[i].coverage = "partial"
        /\ IsUnknownValue(history[i].unused_amount)
        /\ IsUnknownRatio(history[i].utilization_ratio)
        /\ AmountEquals(history[i].coverage_qualified_amount, history[i].utilized_amount)
        /\ history[i].status # "complete")
PartialResultsUseProperSubwindows ==
    \A i \in 1..Len(history) : (history[i].status = "partial" =>
        /\ WindowIdentityMatches(Calls[i])
        /\ Calls[i].coverage = "partial"
        /\ Calls[i].window_start = Commitment.window_start
        /\ Calls[i].window_end = Commitment.window_end)
PartialResultsPreserveEvidence ==
    \A i \in 1..Len(history) : (history[i].status = "partial" =>
         /\ history[i].coverage = Calls[i].coverage
        /\ AmountEquals(history[i].committed_amount, Calls[i].committed_amount)
        /\ AmountEquals(history[i].utilized_amount, Calls[i].utilized_amount)
        /\ AmountEquals(history[i].coverage_qualified_amount, Calls[i].utilized_amount)
        /\ IsUnknownValue(history[i].unused_amount)
        /\ IsUnknownRatio(history[i].utilization_ratio))
PartialUnderchargeIsAccepted ==
    /\ \A i \in 1..Len(history) :
        (Calls[i] = PartialUnderchargeWindow =>
            /\ PartialResultMatches(Calls[i], history[i])
            /\ AmountEquals(history[i].committed_amount, KnownAmount(CommittedAmount + 5))
            /\ AmountEquals(history[i].utilized_amount, KnownAmount(CommittedAmount - 2)))
    /\ \A i \in 1..Len(consumer_history) :
        (Calls[i] = PartialUnderchargeWindow =>
            /\ PartialResultMatches(Calls[i], consumer_history[i])
            /\ AmountEquals(consumer_history[i].committed_amount, KnownAmount(CommittedAmount + 5))
            /\ AmountEquals(consumer_history[i].utilized_amount, KnownAmount(CommittedAmount - 2)))
    /\ (phase \in {"evaluated", "published"} /\ Calls[call] = PartialUnderchargeWindow =>
        /\ PartialResultMatches(Calls[call], public_result)
        /\ AmountEquals(public_result.committed_amount, KnownAmount(CommittedAmount + 5))
        /\ AmountEquals(public_result.utilized_amount, KnownAmount(CommittedAmount - 2))
        /\ (phase = "published" => PartialResultMatches(Calls[call], ConsumerView)))
PartialOverCommittedUtilizationAccepted ==
    /\ \A i \in 1..Len(history) : (PartialOverCommittedEvidence(Calls[i]) =>
        /\ PartialResultMatches(Calls[i], history[i])
        /\ AmountEquals(history[i].committed_amount, Calls[i].committed_amount)
        /\ AmountEquals(history[i].utilized_amount, Calls[i].utilized_amount))
    /\ \A i \in 1..Len(consumer_history) : (PartialOverCommittedEvidence(Calls[i]) =>
        /\ PartialResultMatches(Calls[i], consumer_history[i])
        /\ AmountEquals(consumer_history[i].committed_amount, Calls[i].committed_amount)
        /\ AmountEquals(consumer_history[i].utilized_amount, Calls[i].utilized_amount))
    /\ (phase \in {"evaluated", "published"} /\ PartialOverCommittedEvidence(Calls[call]) =>
        /\ PartialResultMatches(Calls[call], public_result)
        /\ AmountEquals(public_result.committed_amount, Calls[call].committed_amount)
        /\ AmountEquals(public_result.utilized_amount, Calls[call].utilized_amount)
        /\ (phase = "published" => PartialResultMatches(Calls[call], ConsumerView)))
PartialOverchargeRejected ==
    /\ \A i \in 1..Len(history) : (PartialOverchargeEvidence(Calls[i]) =>
        /\ history[i] = UnknownAmountsResult /\ NoUtilizationAmounts(history[i]))
    /\ \A i \in 1..Len(consumer_history) : (PartialOverchargeEvidence(Calls[i]) =>
        /\ consumer_history[i] = UnknownAmountsResult /\ NoUtilizationAmounts(consumer_history[i]))
    /\ (phase \in {"evaluated", "published"} /\ PartialOverchargeEvidence(Calls[call]) =>
        /\ public_result = UnknownAmountsResult /\ ConsumerView = UnknownAmountsResult
        /\ NoUtilizationAmounts(public_result) /\ NoUtilizationAmounts(ConsumerView))
PartialWindowsAreClassifiedByExactInterval ==
    /\ \A i \in 1..Len(history) :
        (PartialMatchingWindow(Calls[i]) =>
            /\ PartialResultMatches(Calls[i], history[i])
            /\ history[i].status = "partial")
    /\ \A i \in 1..Len(history) :
        (Calls[i].coverage = "partial" /\ WindowIdentityMatches(Calls[i])
            /\ PartialWindowIsProperSubwindow(Calls[i]) =>
            /\ history[i] = MismatchedIntervalResult
            /\ NoUtilizationAmounts(history[i]))

ChargeMismatchIsUnknown ==
    /\ \A i \in 1..Len(history) : (ChargeMismatchEvidence(Calls[i]) =>
        /\ history[i] = ChargeDoesNotReconcileResult /\ NoUtilizationAmounts(history[i]))
    /\ \A i \in 1..Len(consumer_history) : (ChargeMismatchEvidence(Calls[i]) =>
        /\ consumer_history[i] = ChargeDoesNotReconcileResult /\ NoUtilizationAmounts(consumer_history[i]))
    /\ (phase \in {"evaluated", "published"} /\ ChargeMismatchEvidence(Calls[call]) =>
        /\ public_result = ChargeDoesNotReconcileResult /\ ConsumerView = ChargeDoesNotReconcileResult
        /\ NoUtilizationAmounts(public_result) /\ NoUtilizationAmounts(ConsumerView))
MissingEvidenceIsUnknown ==
    \A i \in 1..Len(history) : (Calls[i] = NoWindow =>
        /\ history[i] = UnknownResult /\ NoUtilizationAmounts(history[i]))
CurrencyMismatchIsUnknown ==
    /\ \A i \in 1..Len(history) : (Calls[i] = CurrencyMismatchedWindow =>
        /\ history[i] = CurrencyMismatchResult /\ NoUtilizationAmounts(history[i]))
    /\ \A i \in 1..Len(consumer_history) : (Calls[i] = CurrencyMismatchedWindow =>
        /\ consumer_history[i] = CurrencyMismatchResult /\ NoUtilizationAmounts(consumer_history[i]))
ResourceMismatchIsUnknown ==
    /\ \A i \in 1..Len(history) :
        (ResourceMismatchEvidence(Calls[i]) =>
            /\ history[i] = UnknownResult /\ history[i].reason = "missing-window"
            /\ NoUtilizationAmounts(history[i]))
    /\ \A i \in 1..Len(consumer_history) :
        (ResourceMismatchEvidence(Calls[i]) =>
            /\ consumer_history[i] = UnknownResult /\ consumer_history[i].reason = "missing-window"
            /\ NoUtilizationAmounts(consumer_history[i]))
    /\ (phase \in {"evaluated", "published"}
        /\ ResourceMismatchEvidence(Calls[call]) =>
        /\ public_result = UnknownResult /\ public_result.reason = "missing-window"
        /\ ConsumerView = UnknownResult /\ ConsumerView.reason = "missing-window"
        /\ NoUtilizationAmounts(public_result) /\ NoUtilizationAmounts(ConsumerView))
IdentityMismatchIsUnknown ==
    /\ \A i \in 1..Len(history) :
        (Calls[i].identity # Commitment.ri_identity =>
            /\ history[i] = UnknownResult /\ history[i].reason = "missing-window"
            /\ NoUtilizationAmounts(history[i]))
    /\ \A i \in 1..Len(consumer_history) :
        (Calls[i].identity # Commitment.ri_identity =>
            /\ consumer_history[i] = UnknownResult /\ consumer_history[i].reason = "missing-window"
            /\ NoUtilizationAmounts(consumer_history[i]))
    /\ (phase \in {"evaluated", "published"}
        /\ Calls[call].identity # Commitment.ri_identity =>
        /\ public_result = UnknownResult /\ public_result.reason = "missing-window"
        /\ ConsumerView = UnknownResult /\ ConsumerView.reason = "missing-window"
        /\ NoUtilizationAmounts(public_result) /\ NoUtilizationAmounts(ConsumerView))
ZeroUtilizationIsComplete ==
    /\ \A i \in 1..Len(history) : (ZeroUtilizationEvidence(Calls[i]) =>
        /\ CompleteResultMatches(Calls[i], history[i])
        /\ AmountEquals(history[i].utilized_amount, KnownAmount(0))
        /\ AmountEquals(history[i].unused_amount, Commitment.committed_amount)
        /\ history[i].utilization_ratio = KnownRatio(0, Commitment.committed_amount.amount)
        /\ AmountEquals(history[i].coverage_qualified_amount, KnownAmount(0)))
    /\ \A i \in 1..Len(consumer_history) : (ZeroUtilizationEvidence(Calls[i]) =>
        /\ CompleteResultMatches(Calls[i], consumer_history[i])
        /\ AmountEquals(consumer_history[i].utilized_amount, KnownAmount(0))
        /\ AmountEquals(consumer_history[i].unused_amount, Commitment.committed_amount)
        /\ consumer_history[i].utilization_ratio = KnownRatio(0, Commitment.committed_amount.amount)
        /\ AmountEquals(consumer_history[i].coverage_qualified_amount, KnownAmount(0)))
UnavailableUsageIsUnknown ==
    /\ \A i \in 1..Len(history) : (UnavailableUsage(Calls[i]) =>
        /\ history[i] = UnknownResult /\ UnknownResultMatches(history[i]) /\ NoUtilizationAmounts(history[i]))
    /\ \A i \in 1..Len(consumer_history) : (UnavailableUsage(Calls[i]) =>
        /\ consumer_history[i] = UnknownResult /\ UnknownResultMatches(consumer_history[i]) /\ NoUtilizationAmounts(consumer_history[i]))
    /\ (phase \in {"evaluated", "published"} /\ UnavailableUsage(Calls[call]) =>
        /\ public_result = UnknownResult /\ consumer_result = UnknownResult
        /\ UnknownResultMatches(consumer_result) /\ NoUtilizationAmounts(consumer_result))
OvercommittedEvidenceIsUnknown ==
    /\ \A i \in 1..Len(history) : (Calls[i] = OvercommittedWindow =>
        /\ history[i] = UnknownAmountsResult /\ NoUtilizationAmounts(history[i]))
    /\ \A i \in 1..Len(consumer_history) : (Calls[i] = OvercommittedWindow =>
        /\ consumer_history[i] = UnknownAmountsResult /\ NoUtilizationAmounts(consumer_history[i]))
    /\ (phase \in {"evaluated", "published"} /\ Calls[call] = OvercommittedWindow =>
        /\ public_result = UnknownAmountsResult /\ ConsumerView = UnknownAmountsResult
        /\ NoUtilizationAmounts(public_result) /\ NoUtilizationAmounts(ConsumerView))
NoStaleSuccessAfterUnavailableUsage ==
    /\ \A i \in 1..Len(consumer_history) : (UnavailableUsage(Calls[i]) =>
        /\ consumer_history[i] = UnknownResult /\ NoUtilizationAmounts(consumer_history[i]))
    /\ (phase \in {"evaluated", "published"} /\ UnavailableUsage(Calls[call]) =>
        /\ consumer_result = UnknownResult /\ NoUtilizationAmounts(consumer_result))
OnlyMatchingEvidenceProducesAmounts ==
    \A i \in 1..Len(history) :
        /\ (history[i].status = "complete" => CompleteMatchingWindow(Calls[i]))
        /\ (history[i].status = "partial" => PartialMatchingWindow(Calls[i]))
        /\ (history[i].status = "unknown" =>
            DuplicateMatchingWindows(i)
            \/ (~CompleteMatchingWindow(Calls[i]) /\ ~PartialMatchingWindow(Calls[i])))
PublicAndConsumerResultAgree ==
    /\ (public_call = consumer_call /\ phase \in {"published", "done"} => public_result = consumer_result)
    /\ (public_call = call /\ consumer_call # call /\ public_result.status = "unknown" => ConsumerView = public_result)
    /\ (public_call = call /\ consumer_call # call /\ public_result.status # "unknown" => ConsumerView = PendingResult)
PublishedConsumerMatchesAssessment ==
    phase = "published" => IF publication_history[call] = "published"
        THEN /\ consumer_call = call /\ consumer_result = AssessCall(call)
        ELSE /\ publication_history[call] = "failed" /\ consumer_call = call
             /\ consumer_result = UnknownResult /\ NoUtilizationAmounts(consumer_result)
RejectedPublicationIsUnknown ==
    (phase \in {"evaluated", "published"} /\ ~CompleteMatchingWindow(Calls[call]) /\ ~PartialMatchingWindow(Calls[call])) =>
        /\ public_result.status = "unknown" /\ UnknownResultMatches(ConsumerView)
RejectedEvidenceNeverExposesCompleteResult ==
    /\ \A i \in 1..Len(consumer_history) : (~CompleteMatchingWindow(Calls[i]) => consumer_history[i].status # "complete")
    /\ (phase \in {"evaluated", "published"} => (~CompleteMatchingWindow(Calls[call]) => ConsumerView.status # "complete"))
RejectedEvidenceHasNoAmounts ==
    /\ \A i \in 1..Len(history) : (~CompleteMatchingWindow(Calls[i]) /\ ~PartialMatchingWindow(Calls[i]) => NoUtilizationAmounts(history[i]))
    /\ \A i \in 1..Len(consumer_history) : (~CompleteMatchingWindow(Calls[i]) /\ ~PartialMatchingWindow(Calls[i]) => NoUtilizationAmounts(consumer_history[i]))
    /\ (phase \in {"evaluated", "published"} /\ ~CompleteMatchingWindow(Calls[call]) /\ ~PartialMatchingWindow(Calls[call]) =>
        /\ NoUtilizationAmounts(public_result) /\ NoUtilizationAmounts(ConsumerView))
RejectedEvidenceIsUnknown ==
    /\ \A i \in 1..Len(history) : (~CompleteMatchingWindow(Calls[i]) /\ ~PartialMatchingWindow(Calls[i]) /\ ~UnavailableUsage(Calls[i]) =>
        /\ history[i].status = "unknown" /\ history[i].coverage = "missing")
    /\ \A i \in 1..Len(consumer_history) : (~CompleteMatchingWindow(Calls[i]) /\ ~PartialMatchingWindow(Calls[i]) /\ ~UnavailableUsage(Calls[i]) =>
        /\ consumer_history[i].status = "unknown" /\ consumer_history[i].coverage = "missing")
    /\ (phase \in {"evaluated", "published"} /\ ~CompleteMatchingWindow(Calls[call]) /\ ~PartialMatchingWindow(Calls[call]) =>
        /\ public_result.coverage = "missing" /\ ConsumerView.coverage = "missing")
NoStaleSuccessAfterMissing ==
    /\ \A i \in 1..Len(consumer_history) : (Calls[i] = NoWindow =>
        /\ consumer_history[i] = UnknownResult /\ NoUtilizationAmounts(consumer_history[i]))
    /\ (phase = "evaluated" /\ Calls[call] = NoWindow =>
        /\ public_result = UnknownResult /\ consumer_result = UnknownResult
        /\ NoUtilizationAmounts(public_result) /\ NoUtilizationAmounts(consumer_result))
    /\ (phase \in {"published", "done"} /\ Calls[call] = NoWindow =>
        /\ consumer_call = call
        /\ consumer_history[call] = UnknownResult
        /\ public_result = UnknownResult /\ consumer_result = UnknownResult
        /\ NoUtilizationAmounts(public_result) /\ NoUtilizationAmounts(consumer_result)
        /\ IF Scenario = "failure"
           THEN publication_history[call] = "failed"
           ELSE publication_history[call] = "published")
FailureDoesNotPublishStaleResult ==
    (phase = "published" /\ publication_history[call] = "failed" /\ Calls[call] = NoWindow) =>
        /\ consumer_call = call /\ consumer_history[call] = UnknownResult
        /\ consumer_result = consumer_history[call] /\ UnknownResultMatches(consumer_result)
        /\ NoUtilizationAmounts(consumer_result)
        /\ (call > 1 => consumer_history[call - 1] = Assess(CompleteWindow))
FailureEvaluationInvalidatesVisibleResult ==
    (Scenario = "failure" /\ phase = "evaluated" /\ Calls[call] = NoWindow) =>
        /\ consumer_result = UnknownResult /\ NoUtilizationAmounts(consumer_result)
        /\ consumer_call = call - 1 /\ consumer_history[consumer_call] = Assess(CompleteWindow)
FailedPublicationHasNoUtilizationAmounts ==
    (phase = "published" /\ Calls[call] = NoWindow) =>
        /\ publication_history[call] = "failed" /\ consumer_call = call
        /\ consumer_result.status = "unknown" /\ consumer_result.coverage = "missing"
        /\ NoUtilizationAmounts(consumer_result)
AcceptedCompleteCall(index) ==
    /\ CompleteMatchingWindow(Calls[index])
    /\ ~DuplicateMatchingWindows(index)
RecoveryIsFreshAfterMissing ==
    \A i \in 1..Len(consumer_history) :
        ((AcceptedCompleteCall(i) /\ (\E j \in 1..(i - 1) : Calls[j] = NoWindow)) =>
         /\ CompleteResultMatches(Calls[i], consumer_history[i]) /\ publication_history[i] = "published")
ReachedAcceptedResult ==
    /\ public_result.status = "complete" /\ public_result.coverage = "complete"
BoundaryRecoveryWitness ==
    /\ Scenario = "boundary-recovery" /\ phase = "done" /\ call = CallLimit /\ call = 6
    /\ Calls[1] = ResourceMismatchedWindow /\ Calls[2] = RegionMismatchedWindow
    /\ Calls[3] = AccountMismatchedWindow /\ Calls[4] = ServiceMismatchedWindow
    /\ Calls[5] = NoWindow /\ Calls[6] = CompleteWindow
    /\ Calls[1].identity = [RiIdentity EXCEPT !.resource_id = "ri-999"]
    /\ Calls[2].identity = [RiIdentity EXCEPT !.region = "us-west-2"]
    /\ Calls[3].identity = [RiIdentity EXCEPT !.account = "999999999999"]
    /\ Calls[4].identity = [RiIdentity EXCEPT !.service = "rds"]
    /\ \A i \in 1..4 : IdentityMismatchEvidence(Calls[i])
    /\ \A i \in 1..5 : history[i] = UnknownResult
    /\ \A i \in 1..5 : consumer_history[i] = UnknownResult
    /\ \A i \in 1..5 : NoUtilizationAmounts(history[i])
    /\ \A i \in 1..5 : NoUtilizationAmounts(consumer_history[i])
    /\ \A i \in 1..6 : publication_history[i] = "published"
    /\ history[6] = consumer_history[6]
    /\ public_result = history[6] /\ consumer_result = consumer_history[6]
    /\ CompleteResultMatches(CompleteWindow, history[6])
    /\ CompleteResultMatches(CompleteWindow, consumer_history[6])
    /\ CompleteResultMatches(CompleteWindow, public_result)
    /\ CompleteResultMatches(CompleteWindow, consumer_result)
    /\ AmountEquals(public_result.committed_amount, KnownAmount(CommittedAmount))
    /\ AmountEquals(public_result.utilized_amount, KnownAmount(UtilizedAmount))
    /\ AmountEquals(public_result.unused_amount, KnownAmount(CommittedAmount - UtilizedAmount))
    /\ public_result.utilization_ratio = KnownRatio(UtilizedAmount, CommittedAmount)
    /\ AmountEquals(public_result.coverage_qualified_amount, KnownAmount(UtilizedAmount))
BoundaryRecoveryIsExact ==
    (Scenario = "boundary-recovery" /\ phase = "done") => BoundaryRecoveryWitness
ReachedMissingUnknown ==
    \E i \in 1..Len(consumer_history) : (Calls[i] = NoWindow /\ UnknownResultMatches(consumer_history[i]))
 ReachedPartialMarked ==
    \E i \in 1..Len(history) : PartialResultMatches(Calls[i], history[i])
DuplicateWindowsAreUnknown ==
    /\ \A i \in 1..Len(history) : (DuplicateMatchingWindows(i) =>
        /\ history[i] = DuplicateWindowsResult
        /\ NoUtilizationAmounts(history[i])
        /\ (i <= Len(consumer_history) =>
            /\ consumer_history[i] = DuplicateWindowsResult
            /\ NoUtilizationAmounts(consumer_history[i])))
    /\ (phase \in {"evaluated", "published"} /\ DuplicateMatchingWindows(call) =>
        /\ public_result = DuplicateWindowsResult
        /\ NoUtilizationAmounts(public_result)
        /\ (phase = "evaluated" => consumer_result = DuplicateWindowsResult)
        /\ (phase = "published" => consumer_result = DuplicateWindowsResult))
 HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = CallLimit /\ CallLimit = 1
    /\ ReachedAcceptedResult /\ Len(history) = 1 /\ Len(consumer_history) = 1
    /\ history[1] = Assess(CompleteWindow) /\ history[1].status = "complete"
    /\ AmountEquals(history[1].committed_amount, KnownAmount(CommittedAmount))
    /\ AmountEquals(history[1].utilized_amount, KnownAmount(UtilizedAmount))
    /\ AmountEquals(history[1].unused_amount, KnownAmount(CommittedAmount - UtilizedAmount))
    /\ history[1].utilization_ratio = KnownRatio(UtilizedAmount, CommittedAmount)
    /\ AmountEquals(history[1].coverage_qualified_amount, KnownAmount(UtilizedAmount))
    /\ consumer_history[1] = history[1] /\ publication_history[1] = "published"
    /\ consumer_result = history[1]
FailureEvaluationInvalidationWitness ==
    /\ Scenario = "failure" /\ phase = "evaluated" /\ call = 2 /\ Calls[1] = CompleteWindow /\ Calls[call] = NoWindow
    /\ Len(history) = 2 /\ Len(consumer_history) = 1 /\ Len(publication_history) = 1
    /\ history[1] = Assess(CompleteWindow) /\ history[2] = UnknownResult
    /\ consumer_history[1] = history[1] /\ publication_history[1] = "published"
    /\ consumer_call = 1 /\ consumer_result = UnknownResult /\ ConsumerView = UnknownResult
    /\ NoUtilizationAmounts(consumer_result) /\ public_result = UnknownResult
FailureInvalidationWitness ==
    /\ Scenario = "failure" /\ phase = "published" /\ call = 2 /\ Calls[call] = NoWindow
    /\ Len(history) = 2 /\ Len(consumer_history) = 2 /\ history[1] = Assess(CompleteWindow)
    /\ consumer_history[1] = history[1] /\ publication_history[1] = "published"
    /\ history[2] = UnknownResult /\ consumer_history[2] = UnknownResult /\ publication_history[2] = "failed"
    /\ consumer_call = call /\ consumer_result = UnknownResult /\ NoUtilizationAmounts(consumer_result) /\ ConsumerView = UnknownResult
FailureNoAmountsWitness ==
    /\ Scenario = "failure" /\ phase = "published" /\ call = 2 /\ Calls[call] = NoWindow
    /\ Len(consumer_history) = 2 /\ publication_history[2] = "failed" /\ consumer_call = call
    /\ consumer_result.status = "unknown" /\ consumer_result.coverage = "missing" /\ NoUtilizationAmounts(consumer_result)
DuplicateEvidenceWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit /\ CallLimit = 6
    /\ InputWindows(4) = <<CompleteWindow, CompleteWindow>>
    /\ DuplicateMatchingWindows(4)
    /\ history[4] = DuplicateWindowsResult /\ NoUtilizationAmounts(history[4])
    /\ consumer_history[4] = DuplicateWindowsResult /\ NoUtilizationAmounts(consumer_history[4])
    /\ publication_history[4] = "published"
OvercommittedResultWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit
    /\ Calls[call] = OvercommittedWindow
    /\ IsKnownAmount(Calls[call].utilized_amount)
    /\ AmountEquals(Calls[call].utilized_amount,
                    KnownAmount(Commitment.committed_amount.amount + 1))
    /\ ~CompleteMatchingWindow(Calls[call])
    /\ Assess(Calls[call]) = UnknownAmountsResult
    /\ AssessCall(call) = UnknownAmountsResult
    /\ Len(history) = call /\ history[call] = UnknownAmountsResult
    /\ NoUtilizationAmounts(history[call])
    /\ public_result = UnknownAmountsResult /\ consumer_result = UnknownAmountsResult
    /\ NoUtilizationAmounts(public_result) /\ NoUtilizationAmounts(consumer_result)
FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = CallLimit /\ Len(history) = 6 /\ Len(consumer_history) = 6
    /\ history[1] = Assess(CompleteWindow) /\ consumer_history[1] = history[1]
    /\ history[2] = UnknownResult /\ ReachedMissingUnknown /\ consumer_history[2] = UnknownResult /\ publication_history[2] = "failed"
    /\ history[3] = Assess(CompleteWindow) /\ CompleteResultMatches(CompleteWindow, consumer_history[3]) /\ publication_history[3] = "published"
    /\ RecoveryIsFreshAfterMissing /\ DuplicateEvidenceWitness /\ OvercommittedResultWitness
    /\ history[5] = UnknownResult /\ history[6] = UnknownAmountsResult
    /\ NoUtilizationAmounts(history[5]) /\ NoUtilizationAmounts(history[6])
    /\ public_result = history[6] /\ consumer_result = history[6] /\ consumer_call = 6
EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = CallLimit /\ CallLimit = 2
    /\ ReachedPartialMarked
    /\ history[1] = Assess(PartialWindow)
    /\ history[1].status = "partial" /\ history[1].coverage = "partial"
    /\ AmountEquals(history[1].committed_amount, Commitment.committed_amount)
    /\ AmountEquals(history[1].utilized_amount, KnownAmount(3))
    /\ IsUnknownValue(history[1].unused_amount)
    /\ IsUnknownRatio(history[1].utilization_ratio)
    /\ AmountEquals(history[1].coverage_qualified_amount, KnownAmount(3))
    /\ history[2] = MismatchedIntervalResult /\ NoUtilizationAmounts(history[2])
    /\ consumer_history[1] = history[1] /\ consumer_history[2] = history[2]
    /\ publication_history[1] = "published" /\ publication_history[2] = "published"
    /\ public_result = history[2] /\ consumer_result = consumer_history[2]
ChargeMismatchWitness ==
    /\ Scenario = "charge-mismatch" /\ phase = "done" /\ call = CallLimit /\ CallLimit = 1
    /\ ChargeMismatchEvidence(Calls[1])
    /\ history[1] = ChargeDoesNotReconcileResult /\ consumer_history[1] = ChargeDoesNotReconcileResult
    /\ Assess(Calls[1]) = ChargeDoesNotReconcileResult /\ NoUtilizationAmounts(history[1])
    /\ NoUtilizationAmounts(consumer_history[1])
    /\ public_result = ChargeDoesNotReconcileResult /\ consumer_result = ChargeDoesNotReconcileResult
PartialUnderchargeWitness ==
    /\ Scenario = "partial-undercharge" /\ phase = "done" /\ call = CallLimit /\ CallLimit = 1
    /\ Calls[1] = PartialUnderchargeWindow /\ PartialOverCommittedEvidence(Calls[1])
    /\ history[1] = Assess(Calls[1]) /\ PartialResultMatches(Calls[1], history[1])
    /\ AmountEquals(history[1].committed_amount, KnownAmount(CommittedAmount + 5))
    /\ AmountEquals(history[1].utilized_amount, KnownAmount(CommittedAmount - 2))
    /\ IsUnknownValue(history[1].unused_amount) /\ IsUnknownRatio(history[1].utilization_ratio)
    /\ AmountEquals(history[1].coverage_qualified_amount, KnownAmount(CommittedAmount - 2))
    /\ consumer_history[1] = history[1] /\ publication_history[1] = "published"
    /\ consumer_result = history[1] /\ public_result = history[1]
PartialOverchargeWitness ==
    /\ Scenario = "partial-overcharge" /\ phase = "done" /\ call = CallLimit /\ CallLimit = 1
    /\ Calls[1] = PartialOverchargeWindow /\ PartialOverchargeEvidence(Calls[1])
    /\ ~PartialMatchingWindow(Calls[1])
    /\ history[1] = UnknownAmountsResult /\ consumer_history[1] = UnknownAmountsResult
    /\ NoUtilizationAmounts(history[1]) /\ NoUtilizationAmounts(consumer_history[1])
    /\ public_result = UnknownAmountsResult /\ consumer_result = UnknownAmountsResult
    /\ publication_history[1] = "published"
    /\ Len(history) = 1 /\ Len(consumer_history) = 1
ZeroWitness ==
    /\ Scenario = "zero" /\ phase = "done" /\ call = CallLimit /\ CallLimit = 2
    /\ Calls[1] = CompleteWindow /\ Calls[2] = ZeroUtilizationWindow /\ Len(history) = 2 /\ Len(consumer_history) = 2
    /\ CompleteResultMatches(ZeroUtilizationWindow, history[2])
    /\ AmountEquals(history[2].utilized_amount, KnownAmount(0))
    /\ AmountEquals(history[2].unused_amount, Commitment.committed_amount)
    /\ history[2].utilization_ratio = KnownRatio(0, Commitment.committed_amount.amount)
    /\ AmountEquals(history[2].coverage_qualified_amount, KnownAmount(0))
    /\ consumer_history[1] = history[1] /\ consumer_history[2] = history[2]
    /\ publication_history[1] = "published" /\ publication_history[2] = "published" /\ consumer_result = history[2]
ZeroEvaluationWitness ==
    /\ Scenario = "zero" /\ phase = "evaluated" /\ call = 2 /\ Calls[1] = CompleteWindow /\ Calls[call] = ZeroUtilizationWindow
    /\ Len(history) = 2 /\ Len(consumer_history) = 1 /\ consumer_call = 1
    /\ consumer_history[1] = Assess(CompleteWindow) /\ publication_history[1] = "published"
    /\ consumer_result = PendingResult /\ public_result = Assess(ZeroUtilizationWindow)
    /\ CompleteResultMatches(ZeroUtilizationWindow, public_result)
ResourceMismatchWitness ==
    IF phase = "done"
    THEN /\ Scenario = "identity" /\ call = CallLimit /\ call = 5
         /\ Calls[1] = ResourceMismatchedWindow
         /\ Calls[2] = RegionMismatchedWindow
         /\ Calls[3] = AccountMismatchedWindow
         /\ Calls[4] = ServiceMismatchedWindow
         /\ Calls[5] = CurrencyMismatchedWindow
         /\ Calls[1].identity = [RiIdentity EXCEPT !.resource_id = "ri-999"]
         /\ Calls[2].identity = [RiIdentity EXCEPT !.region = "us-west-2"]
         /\ Calls[3].identity = [RiIdentity EXCEPT !.account = "999999999999"]
         /\ Calls[4].identity = [RiIdentity EXCEPT !.service = "rds"]
         /\ InputWindows(1) = <<Calls[1]>>
         /\ Len(history) = 5 /\ Len(consumer_history) = 5
         /\ ResourceMismatchEvidence(Calls[1])
         /\ ~WindowIdentityMatches(Calls[1])
         /\ ~CompleteMatchingWindow(Calls[1])
         /\ AssessCall(1) = UnknownResult
         /\ history[1].reason = "missing-window"
         /\ \A i \in 1..4 : history[i] = UnknownResult
         /\ \A j \in 1..4 : history[j].reason = "missing-window"
         /\ history[5] = CurrencyMismatchResult
         /\ history[5].reason = "currency-mismatch"
         /\ \A k \in 1..5 : NoUtilizationAmounts(history[k])
         /\ \A l \in 1..4 : consumer_history[l] = UnknownResult
         /\ \A m \in 1..4 : consumer_history[m].reason = "missing-window"
         /\ consumer_history[5] = CurrencyMismatchResult
         /\ consumer_history[5].reason = "currency-mismatch"
         /\ \A n \in 1..5 : NoUtilizationAmounts(consumer_history[n])
         /\ \A o \in 1..5 : publication_history[o] = "published"
         /\ public_result = history[5]
         /\ consumer_result = consumer_history[5]
         /\ public_result = CurrencyMismatchResult
         /\ consumer_result = CurrencyMismatchResult
    ELSE FALSE
IdentityMismatchWitness ==
    IF phase = "done"
    THEN /\ Scenario = "identity" /\ ResourceMismatchWitness
         /\ Calls[1].identity = [RiIdentity EXCEPT !.resource_id = "ri-999"]
         /\ Calls[2].identity = [RiIdentity EXCEPT !.region = "us-west-2"]
         /\ Calls[3].identity = [RiIdentity EXCEPT !.account = "999999999999"]
         /\ Calls[4].identity = [RiIdentity EXCEPT !.service = "rds"]
         /\ \A i \in 1..4 : IdentityMismatchEvidence(Calls[i])
         /\ IdentityMismatchIsUnknown
    ELSE FALSE
ResourceMismatchTerminalSafety == phase = "done" => ResourceMismatchWitness
IdentityMismatchTerminalSafety == phase = "done" => IdentityMismatchWitness
UnavailableEvaluationInvalidationWitness ==
    /\ Scenario = "unavailable" /\ phase = "evaluated" /\ call = 2
    /\ Calls[1] = CompleteWindow /\ Calls[call] = NoWindow /\ Len(InputWindows(call)) = 0
    /\ Len(history) = 2 /\ Len(consumer_history) = 1 /\ history[1] = Assess(CompleteWindow)
    /\ history[2] = UnknownResult /\ consumer_history[1] = history[1] /\ publication_history[1] = "published"
    /\ consumer_result = UnknownResult /\ public_result = UnknownResult /\ UnknownResultMatches(consumer_result) /\ NoUtilizationAmounts(consumer_result)
UnavailableWitness ==
    /\ Scenario = "unavailable" /\ phase = "done" /\ call = CallLimit /\ call = 2
    /\ history[1] = Assess(CompleteWindow) /\ history[2] = UnknownResult /\ UnknownResultMatches(history[2]) /\ NoUtilizationAmounts(history[2])
    /\ Calls[call] = NoWindow /\ Len(InputWindows(call)) = 0
    /\ consumer_history[1] = history[1] /\ consumer_history[2] = UnknownResult
    /\ publication_history[1] = "published" /\ publication_history[2] = "published"
    /\ consumer_result = UnknownResult /\ public_result = UnknownResult
NotReachedHappy == ~HappyWitness
NotReachedChargeMismatch == ~ChargeMismatchWitness
NotReachedPartialUndercharge == ~PartialUnderchargeWitness
NotReachedPartialOvercharge == ~PartialOverchargeWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedZero == ~ZeroWitness
NotReachedZeroEvaluation == ~ZeroEvaluationWitness
NotReachedIdentityMismatch == ~IdentityMismatchWitness
NotReachedResourceMismatchWitness == ~ResourceMismatchWitness


NotReachedUnavailableEvaluationInvalidation == ~UnavailableEvaluationInvalidationWitness

NotReachedUnavailable == ~UnavailableWitness
NotReachedFailureInvalidation == ~FailureInvalidationWitness
NotReachedFailureEvaluationInvalidation == ~FailureEvaluationInvalidationWitness
NotReachedFailureNoAmounts == ~FailureNoAmountsWitness
NotReachedOvercommittedResultWitness == ~OvercommittedResultWitness
====
