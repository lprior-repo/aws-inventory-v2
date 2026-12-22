---- MODULE AssessmentWbalancing02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwbalancing02"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"zero-requests", "zero-connections"}
Lookback == 604800000
ExpectedHoursTimesScale == 168
ExpectedRemainder == 0
MismatchedRemainder == 1
ExpectedScaledBilledHoursParts == <<ExpectedHoursTimesScale, ExpectedRemainder>>
MismatchedScaledBilledHoursParts == <<ExpectedHoursTimesScale, MismatchedRemainder>>
MissingValueField == -1
MissingIntervalField == <<>>
Subject == "net-prod"
WindowStart == 1000000
WindowEnd == WindowStart + Lookback

Input(id, kind, signal, value, interval, scopeKnown, sourceOK, unitOK,
      provenanceOK, completeness, conflicts, protection, retention,
      priceStatus, amount, evidence, observedAt) ==
    [id |-> id, subject |-> Subject, kind |-> kind, signal |-> signal,
      value |-> value, interval |-> interval, scopeKnown |-> scopeKnown,
      resourceAccount |-> "123456789012",
      scopeID |-> IF scopeKnown THEN "aws/123456789012" ELSE "unknown",
      sourceOK |-> sourceOK, unitOK |-> unitOK, provenanceOK |-> provenanceOK,
      completeness |-> completeness, conflicts |-> conflicts,
      protection |-> protection, retention |-> retention,
      priceStatus |-> priceStatus, priceReason |-> "none",
      priceComponent |-> "load-balancer", billedHoursScaledParts |-> ExpectedScaledBilledHoursParts,
      currency |-> "USD", amountPrecise |-> TRUE,
      amount |-> amount, evidence |-> evidence,
      observedAt |-> observedAt]

Requests == Input("zero-requests", "application", "requests", 0, <<WindowStart, WindowEnd>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-a", WindowEnd)
Connections == Input("zero-connections", "network", "new-flows", 0, <<WindowStart, WindowEnd>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-b", WindowEnd)
RequestsAsConnections == Input("zero-connections", "application", "requests", 0, <<WindowStart + 11, WindowEnd + 11>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-c", WindowEnd + 11)
ConnectionsAsRequests == Input("zero-requests", "network", "new-flows", 0, <<WindowStart, WindowEnd>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-d", WindowEnd)
MissingValue == Input("zero-requests", "application", "requests", MissingValueField, <<WindowStart + 1, WindowEnd + 1>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-e", WindowEnd + 1)
MissingInterval == Input("zero-requests", "application", "requests", 0, MissingIntervalField,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-f", WindowEnd + 4)
MissingScope == Input("zero-requests", "application", "requests", 0, <<WindowStart + 5, WindowEnd + 5>>,
    FALSE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-g", WindowEnd + 5)
MissingConnectionsValue == Input("zero-connections", "network", "new-flows", MissingValueField, <<WindowStart, WindowEnd>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-h", WindowEnd)
MissingConnectionsInterval == Input("zero-connections", "network", "new-flows", 0, MissingIntervalField,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-i", WindowEnd)
MissingConnectionsScope == Input("zero-connections", "network", "new-flows", 0, <<WindowStart, WindowEnd>>,
    FALSE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-j", WindowEnd)
ActiveRequests == Input("zero-requests", "application", "requests", 1, <<WindowStart + 1, WindowEnd + 1>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-k", WindowEnd + 1)
ActiveConnections == Input("zero-connections", "network", "new-flows", 1, <<WindowStart, WindowEnd>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-l", WindowEnd)
Protected == Input("zero-requests", "application", "requests", 0, <<WindowStart + 2, WindowEnd + 2>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, TRUE, FALSE, "priced", 4200000, "evidence-m", WindowEnd + 2)
Retained == Input("zero-requests", "application", "requests", 0, <<WindowStart + 3, WindowEnd + 3>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, TRUE, "priced", 4200000, "evidence-n", WindowEnd + 3)
GenericUnpriced == [Input("zero-requests", "application", "requests", 0, <<WindowStart + 4, WindowEnd + 4>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "unpriced", 0, "evidence-o", WindowEnd + 4)
    EXCEPT !.priceReason = "other-unpriced"]
Unpriced == [Input("zero-requests", "application", "requests", 0, <<WindowStart + 5, WindowEnd + 5>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "unpriced", 0, "evidence-s", WindowEnd + 5)
    EXCEPT !.priceReason = "sku-absent"]
CredibleZeroPrice == Input("zero-requests", "application", "requests", 0, <<WindowStart, WindowEnd>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 0, "evidence-p", WindowEnd)
Recovery == Input("zero-requests", "application", "requests", 0, <<WindowStart + 3, WindowEnd + 3>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-q", WindowEnd + 3)
FinalRecovery == Input("zero-requests", "application", "requests", 0, <<WindowStart + 10, WindowEnd + 10>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-r", WindowEnd + 10)
StaleRequests == Input("zero-requests", "application", "requests", 0, <<WindowStart, WindowEnd>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "stale-success", WindowEnd)
StaleActive == Input("zero-requests", "application", "requests", 1, <<WindowStart, WindowEnd>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "stale-active", WindowEnd)
BadTimestamp == Input("zero-requests", "application", "requests", 0, <<WindowStart + 6, WindowEnd + 6>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "bad-timestamp", WindowEnd + 7)
ShortInterval == Input("zero-requests", "application", "requests", 0, <<WindowStart + 7, WindowEnd + 6>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "short-interval", WindowEnd + 8)
MalformedScope == [Input("zero-requests", "application", "requests", 0, <<WindowStart + 9, WindowEnd + 9>>,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "malformed-scope", WindowEnd + 9)
    EXCEPT !.scopeID = "aws/123456789012/evil"]
MalformedConnectionsScope == [Input("zero-connections", "network", "new-flows", 0,
    <<WindowStart + 9, WindowEnd + 9>>, TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE,
    "priced", 4200000, "malformed-connections-scope", WindowEnd + 9)
    EXCEPT !.scopeID = "aws/123456789012/evil"]
MismatchedAccountScope == [Input("zero-requests", "application", "requests", 0,
    <<WindowStart + 12, WindowEnd + 12>>, TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE,
    "priced", 4200000, "mismatched-account-scope", WindowEnd + 12)
    EXCEPT !.resourceAccount = "999999999999"]
MismatchedCurrencyAndQuantity == [Input("zero-requests", "application", "requests", 0,
    <<WindowStart, WindowEnd>>, TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE,
    "priced", 4200000, "mismatched-currency-quantity", WindowEnd)
    EXCEPT !.billedHoursScaledParts = MismatchedScaledBilledHoursParts, !.currency = "EUR"]

MismatchedQuantity == [Input("zero-requests", "application", "requests", 0,
    <<WindowStart, WindowEnd>>, TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE,
    "priced", 4200000, "mismatched-quantity", WindowEnd)
    EXCEPT !.billedHoursScaledParts = MismatchedScaledBilledHoursParts]
MismatchedComponent == [Input("zero-requests", "application", "requests", 0,
    <<WindowStart, WindowEnd>>, TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE,
    "priced", 4200000, "mismatched-component", WindowEnd)
    EXCEPT !.priceComponent = "other"]
MismatchedCurrency == [Input("zero-requests", "application", "requests", 0,
    <<WindowStart, WindowEnd>>, TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE,
    "priced", 4200000, "mismatched-currency", WindowEnd)
    EXCEPT !.currency = "EUR"]
ImpreciseAmount == [Input("zero-requests", "application", "requests", 0,
    <<WindowStart, WindowEnd>>, TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE,
    "priced", 4200000, "imprecise-amount", WindowEnd)
    EXCEPT !.amountPrecise = FALSE]
InvalidAmount == Input("zero-requests", "application", "requests", 0,
    <<WindowStart, WindowEnd>>, TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE,
    "priced", -1, "invalid-amount", WindowEnd)

AllInputs == {Requests, Connections, RequestsAsConnections, ConnectionsAsRequests,
    MissingValue, MissingInterval, MissingScope, MissingConnectionsValue,
    MissingConnectionsInterval, MissingConnectionsScope, ActiveRequests, ActiveConnections,
    MalformedScope, MalformedConnectionsScope, MismatchedAccountScope,
    MismatchedCurrencyAndQuantity, MismatchedQuantity,
    MismatchedComponent, MismatchedCurrency, ImpreciseAmount, InvalidAmount,
    Protected, Retained, GenericUnpriced, Unpriced,
    CredibleZeroPrice, Recovery, FinalRecovery, StaleRequests, StaleActive, BadTimestamp, ShortInterval}

Eligible(input) ==
    \/ /\ input.id = "zero-requests"
       /\ input.kind = "application"
       /\ input.signal = "requests"
    \/ /\ input.id = "zero-connections"
       /\ input.kind = "network"
       /\ input.signal = "new-flows"

ValidKnownScope(input) ==
    IF ~input.scopeKnown
    THEN FALSE
    ELSE /\ Len(input.scopeID) = 16
         /\ input.scopeID = "aws/" \o input.resourceAccount

ValidInterval(interval, observedAt) ==
    IF interval = MissingIntervalField
    THEN FALSE
    ELSE IF Len(interval) # 2
    THEN FALSE
    ELSE /\ interval[2] > interval[1]
         /\ interval[2] - interval[1] = Lookback
         /\ observedAt = interval[2]

RequiredEvidence(input) ==
    /\ input.value # MissingValueField
    /\ input.value >= 0
    /\ ValidInterval(input.interval, input.observedAt)
    /\ ValidKnownScope(input)
    /\ input.sourceOK
    /\ input.unitOK
    /\ input.provenanceOK
    /\ input.completeness = "complete"
    /\ input.conflicts = 0

PriceValid(input) ==
    /\ input.priceComponent = "load-balancer"
    /\ input.billedHoursScaledParts = ExpectedScaledBilledHoursParts
    /\ input.currency = "USD"
    /\ input.amountPrecise
    /\ input.amount >= 0

PriceReason(input) ==
    IF input.priceReason # "none" THEN input.priceReason
    ELSE IF input.priceComponent # "load-balancer" THEN "component-mismatch"
    ELSE IF input.billedHoursScaledParts # ExpectedScaledBilledHoursParts THEN "quantity-mismatch"
    ELSE IF input.amount < 0 THEN "invalid-amount"
    ELSE IF ~input.amountPrecise THEN "amount-precision"
    ELSE IF input.currency # "USD" THEN "currency-mismatch"
    ELSE "none"

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-matched"
    ELSE IF ~RequiredEvidence(input)
         THEN "unknown"
         ELSE IF input.value # 0
              THEN "not-matched"
              ELSE IF input.protection \/ input.retention
                   THEN "excluded"
                   ELSE IF input.priceStatus # "priced" \/ ~PriceValid(input)
                        THEN "not-assessed"
                        ELSE "priced"

Savings(input) == IF Classify(input) = "priced" THEN input.amount ELSE 0
CreatesFinding(input) == Classify(input) # "not-matched" /\ Classify(input) # "excluded"
Result(input) ==
    [id |-> input.id, subject |-> input.subject, evidence |-> input.evidence,
     interval |-> input.interval, observedAt |-> input.observedAt,
     classification |-> Classify(input), savings |-> Savings(input),
     amountKnown |-> Classify(input) = "priced", unpricedReason |-> PriceReason(input),
     createsFinding |-> CreatesFinding(input)]

NoResult == [id |-> "", subject |-> "", evidence |-> "", interval |-> MissingIntervalField,
    observedAt |-> MissingValueField, classification |-> "none", savings |-> 0,
    amountKnown |-> FALSE, unpricedReason |-> "none", createsFinding |-> FALSE]

Calls ==
    CASE Scenario = "happy" -> <<Requests, Requests, Connections>>
      [] Scenario = "failure" -> <<Requests, MissingValue, StaleRequests, ActiveRequests,
                                   StaleRequests, Recovery, StaleActive, MissingInterval,
                                   MissingScope, FinalRecovery>>
      [] Scenario = "edge" -> <<Requests, ActiveRequests, Protected, Retained,
                                GenericUnpriced, Unpriced, BadTimestamp, ShortInterval,
                                MalformedScope, FinalRecovery, StaleRequests, RequestsAsConnections,
                                MismatchedAccountScope>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}
Publications == {<<>>} \cup {<<result>> : result \in ResultDomain}
KeySet == {<<input.subject, input.id>> : input \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, current, history,
          consumer_history, publication, publication_history, finding_keys
vars == <<phase, call, public_result, consumer_result, current, history,
          consumer_history, publication, publication_history, finding_keys>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ current = [key \in KeySet |-> NoResult]
    /\ history = <<>>
    /\ consumer_history = <<>>
    /\ publication = <<>>
    /\ publication_history = <<>>
    /\ finding_keys = {}

Accepted(input, prior) ==
    prior.id = "" \/ input.observedAt >= prior.observedAt

Visible(result) ==
    IF result.createsFinding THEN result ELSE NoResult

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET input == Calls[call]
           result == Result(input)
           key == <<input.subject, input.id>>
           prior == current[key]
           accepted == Accepted(result, prior)
           next_current == IF accepted THEN result ELSE prior
           next_consumer == Visible(next_current)
           next_publication == IF next_consumer.classification = "priced"
                               THEN <<next_consumer>> ELSE <<>>
       IN /\ public_result' = next_consumer
          /\ consumer_result' = next_consumer
          /\ current' = IF accepted
                         THEN [current EXCEPT ![key] = next_current]
                         ELSE current
          /\ history' = Append(history, result)
          /\ consumer_history' = Append(consumer_history, next_consumer)
          /\ publication' = next_publication
          /\ publication_history' = Append(publication_history, next_publication)
          /\ finding_keys' = IF next_consumer.id = ""
                             THEN finding_keys \ {key}
                             ELSE IF next_consumer.createsFinding
                                  THEN finding_keys \cup {key}
                                  ELSE finding_keys
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ current \in [KeySet -> ResultDomain]
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ consumer_history \in Seq(ResultDomain)
    /\ Len(consumer_history) = Len(history)
    /\ publication \in Publications
    /\ publication_history \in Seq(Publications)
    /\ Len(publication_history) = Len(history)
    /\ finding_keys \in SUBSET KeySet

EvidenceTypes ==
    \A input \in AllInputs :
        /\ input.id \in Checks
        /\ input.subject = Subject
        /\ input.scopeKnown \in BOOLEAN
        /\ input.resourceAccount \in {"123456789012", "999999999999"}
        /\ input.scopeID \in {"unknown", "aws/123456789012", "aws/123456789012/evil"}
        /\ input.value \in {MissingValueField, 0, 1}
        /\ input.interval \in {MissingIntervalField, <<WindowStart, WindowEnd>>,
            <<WindowStart + 1, WindowEnd + 1>>, <<WindowStart + 2, WindowEnd + 2>>,
            <<WindowStart + 3, WindowEnd + 3>>, <<WindowStart + 4, WindowEnd + 4>>,
            <<WindowStart + 5, WindowEnd + 5>>, <<WindowStart + 6, WindowEnd + 6>>,
            <<WindowStart + 7, WindowEnd + 7>>, <<WindowStart + 8, WindowEnd + 8>>,
            <<WindowStart + 9, WindowEnd + 9>>, <<WindowStart + 10, WindowEnd + 10>>,
            <<WindowStart + 11, WindowEnd + 11>>, <<WindowStart + 12, WindowEnd + 12>>,
            <<WindowStart + 7, WindowEnd + 6>>}
        /\ input.completeness \in {"complete"}
        /\ input.conflicts = 0
        /\ input.priceStatus \in {"priced", "unpriced"}
        /\ input.priceReason \in {"none", "other-unpriced", "sku-absent"}
        /\ (input.priceStatus = "priced" => input.priceReason = "none")
        /\ (input.priceReason \in {"other-unpriced", "sku-absent"} => input.priceStatus = "unpriced")
        /\ input.priceComponent \in {"load-balancer", "other"}
        /\ input.billedHoursScaledParts \in {ExpectedScaledBilledHoursParts, MismatchedScaledBilledHoursParts}
        /\ input.currency \in {"USD", "EUR"}
        /\ input.amountPrecise \in BOOLEAN
        /\ input.amount \in {-1, 0, 4200000}
        /\ input.observedAt \in {WindowEnd - 1, WindowEnd, WindowEnd + 1, WindowEnd + 2, WindowEnd + 3,
            WindowEnd + 4, WindowEnd + 5, WindowEnd + 6, WindowEnd + 7, WindowEnd + 8, WindowEnd + 9,
            WindowEnd + 10, WindowEnd + 11, WindowEnd + 12}

ScopeEvidenceSemantics ==
    /\ MalformedScope.scopeKnown
    /\ MalformedScope.scopeID = "aws/123456789012/evil"
    /\ ~ValidKnownScope(MalformedScope)
    /\ Classify(MalformedScope) = "unknown"
    /\ Savings(MalformedScope) = 0
    /\ ~Result(MalformedScope).amountKnown
    /\ MalformedConnectionsScope.scopeKnown
    /\ MalformedConnectionsScope.scopeID = "aws/123456789012/evil"
    /\ ~ValidKnownScope(MalformedConnectionsScope)
    /\ Classify(MalformedConnectionsScope) = "unknown"
    /\ MismatchedAccountScope.scopeKnown
    /\ MismatchedAccountScope.resourceAccount = "999999999999"
    /\ MismatchedAccountScope.scopeID = "aws/123456789012"
    /\ MismatchedAccountScope.value = 0
    /\ ValidInterval(MismatchedAccountScope.interval, MismatchedAccountScope.observedAt)
    /\ ~ValidKnownScope(MismatchedAccountScope)
    /\ Classify(MismatchedAccountScope) = "unknown"
    /\ Savings(MismatchedAccountScope) = 0
    /\ ~Result(MismatchedAccountScope).amountKnown
    /\ Savings(MalformedConnectionsScope) = 0
    /\ ~Result(MalformedConnectionsScope).amountKnown

IntervalEvidenceSemantics ==
    /\ ~ValidInterval(BadTimestamp.interval, BadTimestamp.observedAt)
    /\ ~ValidInterval(ShortInterval.interval, ShortInterval.observedAt)
    /\ Classify(BadTimestamp) = "unknown"
    /\ Classify(ShortInterval) = "unknown"
    /\ Savings(BadTimestamp) = 0
    /\ Savings(ShortInterval) = 0
    /\ ~Result(BadTimestamp).amountKnown
    /\ ~Result(ShortInterval).amountKnown

ResultTypes ==
    \A result \in ResultDomain :
        /\ result.unpricedReason \in {"none", "other-unpriced", "sku-absent",
            "component-mismatch", "quantity-mismatch", "invalid-amount",
            "amount-precision", "currency-mismatch"}
        /\ result.amountKnown = (result.classification = "priced")
        /\ (result.classification # "priced" => result.savings = 0)
        /\ (result.unpricedReason \in {"other-unpriced", "sku-absent"} =>
             /\ result.classification = "not-assessed"
             /\ result.savings = 0
             /\ ~result.amountKnown)
        /\ (result.classification = "priced" => result.unpricedReason = "none")

IdIsolation ==
    /\ Classify(Requests) = "priced"
    /\ Classify(Connections) = "priced"
    /\ Classify(RequestsAsConnections) = "not-matched"
    /\ Classify(ConnectionsAsRequests) = "not-matched"
    /\ Requests.id # Connections.id

RequiredEvidenceUnknown ==
    /\ \A input \in {MissingValue, MissingInterval, MissingScope,
                     MissingConnectionsValue, MissingConnectionsInterval,
                     MissingConnectionsScope} :
         /\ Classify(input) = "unknown"
         /\ Savings(input) = 0
         /\ ~Result(input).amountKnown

ActiveCounterexampleNoMatch ==
    /\ Classify(ActiveRequests) = "not-matched"
    /\ Classify(ActiveConnections) = "not-matched"
    /\ Savings(ActiveRequests) = 0
    /\ Savings(ActiveConnections) = 0

ThresholdEitherSide ==
    /\ Requests.value = 0
    /\ Classify(Requests) = "priced"
    /\ ActiveRequests.value = 1
    /\ Classify(ActiveRequests) = "not-matched"
    /\ Classify(ActiveConnections) = "not-matched"

InvalidPriceEvidenceSemantics ==
    /\ \A input \in {MismatchedQuantity, MismatchedComponent,
                       MismatchedCurrency, ImpreciseAmount,
                       MismatchedCurrencyAndQuantity} :
         /\ Classify(input) = "not-assessed"
         /\ Savings(input) = 0
         /\ ~Result(input).amountKnown
    /\ Classify(InvalidAmount) = "not-assessed"
    /\ Savings(InvalidAmount) = 0
    /\ ~Result(InvalidAmount).amountKnown
    /\ PriceReason(MismatchedComponent) = "component-mismatch"
    /\ PriceReason(MismatchedQuantity) = "quantity-mismatch"
    /\ PriceReason(MismatchedCurrency) = "currency-mismatch"
    /\ PriceReason(ImpreciseAmount) = "amount-precision"
    /\ PriceReason(InvalidAmount) = "invalid-amount"
    /\ MismatchedCurrencyAndQuantity.priceComponent = "load-balancer"
    /\ PriceReason(MismatchedCurrencyAndQuantity) = "quantity-mismatch"

PriceReasonSemantics ==
    /\ Classify(GenericUnpriced) = "not-assessed"
    /\ GenericUnpriced.priceStatus = "unpriced"
    /\ PriceReason(GenericUnpriced) = "other-unpriced"
    /\ Result(GenericUnpriced).unpricedReason = "other-unpriced"
    /\ Savings(GenericUnpriced) = 0
    /\ ~Result(GenericUnpriced).amountKnown
    /\ Classify(Unpriced) = "not-assessed"
    /\ Unpriced.priceStatus = "unpriced"
    /\ PriceReason(Unpriced) = "sku-absent"
    /\ Result(Unpriced).unpricedReason = "sku-absent"
    /\ Result(Unpriced).savings = 0
    /\ ~Result(Unpriced).amountKnown

PriceQuantityPrecedence ==
    PriceReason(MismatchedCurrencyAndQuantity) = "quantity-mismatch"

ExclusionsAndPriceEvidence ==
    /\ Classify(Protected) = "excluded"
    /\ Classify(Retained) = "excluded"
    /\ PriceReasonSemantics
    /\ InvalidPriceEvidenceSemantics
    /\ Classify(CredibleZeroPrice) = "priced"
    /\ Result(CredibleZeroPrice).amountKnown
    /\ Savings(CredibleZeroPrice) = 0

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)

ConsumerBoundaryMatchesCurrent ==
    /\ public_result = consumer_result
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 =>
         LET input == Calls[Len(history)]
             key == <<input.subject, input.id>>
         IN consumer_result = Visible(current[key]))
    /\ (Len(history) = 0 => consumer_history = <<>>)
    /\ (Len(history) > 0 => consumer_history[Len(history)] = consumer_result)

NoStaleOrUnverifiedPublication ==
    /\ (Len(history) = 0 => publication = <<>>)
    /\ (Len(history) > 0 =>
         LET input == Calls[Len(history)]
             key == <<input.subject, input.id>>
             saved == Visible(current[key])
         IN /\ consumer_result = saved
            /\ public_result = saved
            /\ (saved.classification = "priced" => publication = <<saved>>)
            /\ (saved.classification # "priced" => publication = <<>>))

OneFindingPerSubjectAndId ==
    /\ \A key \in finding_keys :
         LET saved == Visible(current[key])
         IN /\ saved.id # ""
            /\ saved.createsFinding
            /\ <<saved.subject, saved.id>> = key
    /\ \A key \in KeySet :
         Visible(current[key]).createsFinding => key \in finding_keys

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = history[2]
    /\ history[1].id = "zero-requests"
    /\ history[3].id = "zero-connections"
    /\ finding_keys = {<<Subject, "zero-requests">>, <<Subject, "zero-connections">>}
    /\ Cardinality(finding_keys) = 2
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ consumer_history[2] = history[2]
    /\ publication = <<history[3]>>
    /\ publication_history[2] = <<history[2]>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 10
    /\ history[1].classification = "priced"
    /\ history[2].classification = "unknown"
    /\ history[3].classification = "priced"
    /\ history[4].classification = "not-matched"
    /\ history[5].classification = "priced"
    /\ history[6].classification = "priced"
    /\ history[7].classification = "not-matched"
    /\ history[8].classification = "unknown"
    /\ history[9].classification = "unknown"
    /\ history[10].classification = "priced"
    /\ consumer_history[2].classification = "unknown"
    /\ consumer_history[3].classification = "unknown"
    /\ consumer_history[4] = NoResult
    /\ consumer_history[5] = NoResult
    /\ consumer_history[6] = history[6]
    /\ consumer_history[7] = history[6]
    /\ consumer_history[8].classification = "unknown"
    /\ consumer_history[10] = history[10]
    /\ publication_history[2] = <<>>
    /\ publication_history[3] = <<>>
    /\ publication_history[4] = <<>>
    /\ publication_history[5] = <<>>
    /\ publication_history[6] = <<history[6]>>
    /\ publication_history[7] = <<history[6]>>
    /\ publication_history[8] = <<>>
    /\ current[<<Subject, "zero-requests">>] = history[10]
    /\ finding_keys = {<<Subject, "zero-requests">>}
    /\ public_result = history[10]
    /\ consumer_result = history[10]
    /\ publication = <<history[10]>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 13
    /\ history[1].classification = "priced"
    /\ history[2].classification = "not-matched"
    /\ history[3].classification = "excluded"
    /\ history[4].classification = "excluded"
    /\ history[5].classification = "not-assessed"
    /\ history[5].unpricedReason = "other-unpriced"
    /\ history[5].savings = 0
    /\ ~history[5].amountKnown
    /\ history[6].classification = "not-assessed"
    /\ history[6].unpricedReason = "sku-absent"
    /\ history[6].savings = 0
    /\ ~history[6].amountKnown
    /\ history[7].classification = "unknown"
    /\ history[8].classification = "unknown"
    /\ history[9].classification = "unknown"
    /\ history[7].savings = 0
    /\ history[8].savings = 0
    /\ history[9].savings = 0
    /\ ~history[9].amountKnown
    /\ history[10].classification = "priced"
    /\ history[10].unpricedReason = "none"
    /\ history[10].savings = 4200000
    /\ history[10].amountKnown
    /\ history[11].classification = "priced"
    /\ history[11].savings = 4200000
    /\ history[12].classification = "not-matched"
    /\ history[12].id = "zero-connections"
    /\ history[13].classification = "unknown"
    /\ history[13].savings = 0
    /\ ~history[13].amountKnown
    /\ consumer_history[2] = NoResult
    /\ consumer_history[3] = NoResult
    /\ consumer_history[4] = NoResult
    /\ consumer_history[5].classification = "not-assessed"
    /\ consumer_history[5].unpricedReason = "other-unpriced"
    /\ consumer_history[6].classification = "not-assessed"
    /\ consumer_history[6].unpricedReason = "sku-absent"
    /\ consumer_history[7].classification = "unknown"
    /\ consumer_history[8].classification = "unknown"
    /\ consumer_history[9].classification = "unknown"
    /\ consumer_history[10] = history[10]
    /\ consumer_history[11] = history[10]
    /\ consumer_history[12] = NoResult
    /\ consumer_history[13] = history[13]
    /\ publication_history[5] = <<>>
    /\ publication_history[6] = <<>>
    /\ publication_history[7] = <<>>
    /\ publication_history[8] = <<>>
    /\ publication_history[9] = <<>>
    /\ publication_history[10] = <<history[10]>>
    /\ publication_history[11] = <<history[10]>>
    /\ publication_history[12] = <<>>
    /\ publication_history[13] = <<>>
    /\ current[<<Subject, "zero-requests">>] = history[13]
    /\ current[<<Subject, "zero-requests">>].classification = "unknown"
    /\ current[<<Subject, "zero-requests">>].savings = 0
    /\ ~current[<<Subject, "zero-requests">>].amountKnown
    /\ current[<<Subject, "zero-connections">>] = history[12]
    /\ finding_keys = {<<Subject, "zero-requests">>}
    /\ public_result = history[13]
    /\ consumer_result = history[13]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
