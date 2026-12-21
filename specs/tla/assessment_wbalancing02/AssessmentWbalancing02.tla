---- MODULE AssessmentWbalancing02 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwbalancing02"
ConsumerID == "aws-inventory-v2-aitsavings"
Checks == {"zero-requests", "zero-connections"}
Lookback == 604800000
Missing == -1
Subject == "net-prod"

Input(id, kind, signal, value, interval, scopeKnown, sourceOK, unitOK,
      provenanceOK, completeness, conflicts, protection, retention,
      priceStatus, amount, evidence, observedAt) ==
    [id |-> id, subject |-> Subject, kind |-> kind, signal |-> signal,
     value |-> value, interval |-> interval, scopeKnown |-> scopeKnown,
     sourceOK |-> sourceOK, unitOK |-> unitOK, provenanceOK |-> provenanceOK,
     completeness |-> completeness,      conflicts |-> conflicts,
     protection |-> protection, retention |-> retention,
     priceStatus |-> priceStatus, priceReason |-> "none",
     amount |-> amount, evidence |-> evidence,
     observedAt |-> observedAt]

Requests == Input("zero-requests", "application", "requests", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-a", 1)
Connections == Input("zero-connections", "network", "connections", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-b", 1)
RequestsAsConnections == Input("zero-connections", "application", "requests", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-c", 1)
ConnectionsAsRequests == Input("zero-requests", "network", "connections", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-d", 1)
MissingValue == Input("zero-requests", "application", "requests", Missing, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-e", 2)
MissingInterval == Input("zero-requests", "application", "requests", 0, Missing,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-f", 5)
MissingScope == Input("zero-requests", "application", "requests", 0, Lookback,
    FALSE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-g", 6)
MissingConnectionsValue == Input("zero-connections", "network", "connections", Missing, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-h", 2)
MissingConnectionsInterval == Input("zero-connections", "network", "connections", 0, Missing,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-i", 2)
MissingConnectionsScope == Input("zero-connections", "network", "connections", 0, Lookback,
    FALSE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-j", 2)
ActiveRequests == Input("zero-requests", "application", "requests", 1, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-k", 3)
ActiveConnections == Input("zero-connections", "network", "connections", 1, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-l", 3)
Protected == Input("zero-requests", "application", "requests", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, TRUE, FALSE, "priced", 4200000, "evidence-m", 3)
Retained == Input("zero-requests", "application", "requests", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, TRUE, "priced", 4200000, "evidence-n", 4)
GenericUnpriced == [Input("zero-requests", "application", "requests", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "unpriced", 0, "evidence-o", 5)
    EXCEPT !.priceReason = "other-unpriced"]
Unpriced == [Input("zero-requests", "application", "requests", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "unpriced", 0, "evidence-s", 6)
    EXCEPT !.priceReason = "sku-absent"]
CredibleZeroPrice == Input("zero-requests", "application", "requests", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 0, "evidence-p", 6)
Recovery == Input("zero-requests", "application", "requests", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-q", 4)
FinalRecovery == Input("zero-requests", "application", "requests", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "evidence-r", 8)
StaleRequests == Input("zero-requests", "application", "requests", 0, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "stale-success", 1)
StaleActive == Input("zero-requests", "application", "requests", 1, Lookback,
    TRUE, TRUE, TRUE, TRUE, "complete", 0, FALSE, FALSE, "priced", 4200000, "stale-active", 3)

AllInputs == {Requests, Connections, RequestsAsConnections, ConnectionsAsRequests,
    MissingValue, MissingInterval, MissingScope, MissingConnectionsValue,
    MissingConnectionsInterval, MissingConnectionsScope, ActiveRequests, ActiveConnections,
    Protected, Retained, GenericUnpriced, Unpriced, CredibleZeroPrice, Recovery, FinalRecovery,
    StaleRequests, StaleActive}

Eligible(input) ==
    \/ /\ input.id = "zero-requests"
       /\ input.kind = "application"
       /\ input.signal = "requests"
    \/ /\ input.id = "zero-connections"
       /\ input.kind = "network"
       /\ input.signal = "connections"

RequiredEvidence(input) ==
    /\ input.value >= 0
    /\ input.interval = Lookback
    /\ input.scopeKnown
    /\ input.sourceOK
    /\ input.unitOK
    /\ input.provenanceOK
    /\ input.completeness = "complete"
    /\ input.conflicts = 0

Classify(input) ==
    IF ~Eligible(input)
    THEN "not-matched"
    ELSE IF ~RequiredEvidence(input)
         THEN "unknown"
         ELSE IF input.value # 0
              THEN "not-matched"
              ELSE IF input.protection \/ input.retention
                   THEN "excluded"
                   ELSE IF input.priceStatus # "priced"
                        THEN "not-assessed"
                        ELSE "priced"

PriceReason(input) == input.priceReason

Savings(input) == IF Classify(input) = "priced" THEN input.amount ELSE 0
CreatesFinding(input) == Classify(input) # "not-matched" /\ Classify(input) # "excluded"
Result(input) ==
    [id |-> input.id, subject |-> input.subject, evidence |-> input.evidence,
     interval |-> input.interval, observedAt |-> input.observedAt,
     classification |-> Classify(input), savings |-> Savings(input),
     amountKnown |-> Classify(input) = "priced", unpricedReason |-> PriceReason(input),
     createsFinding |-> CreatesFinding(input)]

NoResult == [id |-> "", subject |-> "", evidence |-> "", interval |-> Missing,
    observedAt |-> Missing, classification |-> "none", savings |-> 0,
    amountKnown |-> FALSE, unpricedReason |-> "none", createsFinding |-> FALSE]

Calls ==
    CASE Scenario = "happy" -> <<Requests, Requests, Connections>>
      [] Scenario = "failure" -> <<Requests, MissingValue, StaleRequests, ActiveRequests,
                                   StaleRequests, Recovery, StaleActive, MissingInterval,
                                   MissingScope, FinalRecovery>>
      [] Scenario = "edge" -> <<Requests, ActiveRequests, Protected, Retained,
                                GenericUnpriced, Unpriced, FinalRecovery, RequestsAsConnections>>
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
        /\ input.value \in {Missing, 0, 1}
        /\ input.interval \in {Missing, Lookback}
        /\ input.completeness \in {"complete"}
        /\ input.conflicts = 0
        /\ input.priceStatus \in {"priced", "unpriced"}
        /\ input.priceReason \in {"none", "other-unpriced", "sku-absent"}
        /\ (input.priceStatus = "priced" => input.priceReason = "none")
        /\ (input.priceReason \in {"other-unpriced", "sku-absent"} => input.priceStatus = "unpriced")
        /\ input.amount \in {0, 4200000}
        /\ input.observedAt \in 0..8

ResultTypes ==
    \A result \in ResultDomain :
        /\ result.unpricedReason \in {"none", "other-unpriced", "sku-absent"}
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

ExclusionsAndPriceEvidence ==
    /\ Classify(Protected) = "excluded"
    /\ Classify(Retained) = "excluded"
    /\ PriceReasonSemantics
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
    /\ Len(history) = 8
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
    /\ history[7].classification = "priced"
    /\ history[7].unpricedReason = "none"
    /\ history[7].savings = 4200000
    /\ history[7].amountKnown
    /\ history[8].classification = "not-matched"
    /\ consumer_history[2] = NoResult
    /\ consumer_history[3] = NoResult
    /\ consumer_history[4] = NoResult
    /\ consumer_history[5].classification = "not-assessed"
    /\ consumer_history[5].unpricedReason = "other-unpriced"
    /\ consumer_history[6].classification = "not-assessed"
    /\ consumer_history[6].unpricedReason = "sku-absent"
    /\ consumer_history[7] = history[7]
    /\ consumer_history[8] = NoResult
    /\ publication_history[5] = <<>>
    /\ publication_history[6] = <<>>
    /\ publication_history[7] = <<history[7]>>
    /\ publication_history[8] = <<>>
    /\ current[<<Subject, "zero-requests">>] = history[7]
    /\ finding_keys = {<<Subject, "zero-requests">>}
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
