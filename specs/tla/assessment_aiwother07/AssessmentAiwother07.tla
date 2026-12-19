---- MODULE AssessmentAiwother07 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwother07"
CurInputID == "aws-inventory-v2-aiwother06"
ConsumerID == "aws-inventory-v2-aitcsvsavings"

Checks == {"wother07.idle_memorydb_cluster", "wother07.unused_route53_health_check"}

\* Signal domain: the proven observation ceiling (Count/associations); -1 means
\* the meter did not report the signal.
MissingSignal == -1
SignalDomain == {MissingSignal, 0, 1, 3}

\* Proven observation interval in days; -1 means not proven.
MissingDays == -1
DaysDomain == {MissingDays, 6, 7, 13, 14}

\* Resolved monthly cost in cents; -1 means the price list did not resolve it.
MissingCost == -1
CostDomain == {MissingCost, 0, 49, 50, 99, 100, 4000}

Scopes == {"none", "partial", "complete"}
Exclusions == {"none", "protection", "retention"}
Kinds == {"memorydb-cluster", "route53-health-check"}

MemoryDbGate == 14
Route53Gate == 7
MemoryDbThreshold == 100
Route53Threshold == 50

CheckKind(check) ==
    IF check = "wother07.idle_memorydb_cluster"
    THEN "memorydb-cluster"
    ELSE "route53-health-check"

CheckDays(check) ==
    IF check = "wother07.idle_memorydb_cluster" THEN MemoryDbGate ELSE Route53Gate

CheckThreshold(check) ==
    IF check = "wother07.idle_memorydb_cluster" THEN MemoryDbThreshold ELSE Route53Threshold

\* One subject evidence observation for one check.
Evidence(check, subject, kind, signal, days, scope, cost, exclusion) ==
    [check |-> check, subject |-> subject, kind |-> kind,
     signal |-> signal, days |-> days, scope |-> scope,
     cost |-> cost, exclusion |-> exclusion]

IdleMemoryDb ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "complete", 4000, "none")
ShortLookback ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 13, "complete", 4000, "none")
NoScope ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "none", 4000, "none")
PartialScope ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "partial", 4000, "none")
MissingCostEv ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "complete", MissingCost, "none")
BelowThresholdCost ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "complete", 99, "none")
ProtectedMemoryDb ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             0, 14, "complete", 4000, "protection")
ActiveMemoryDb ==
    Evidence("wother07.idle_memorydb_cluster", 7001, "memorydb-cluster",
             3, 14, "complete", 4000, "none")
UnusedHealthCheck ==
    Evidence("wother07.unused_route53_health_check", 9002, "route53-health-check",
             0, 7, "complete", 50, "none")

BelowGateHealthCheck ==
    Evidence("wother07.unused_route53_health_check", 9002, "route53-health-check",
             0, 7, "complete", 49, "none")
WrongKind ==
    Evidence("wother07.unused_route53_health_check", 7001, "memorydb-cluster",
             0, 7, "complete", 50, "none")
AllEvidence == {IdleMemoryDb, ShortLookback, NoScope, PartialScope, MissingCostEv,
                BelowThresholdCost, ProtectedMemoryDb, ActiveMemoryDb, UnusedHealthCheck,
                BelowGateHealthCheck, WrongKind}

Eligible(ev) == ev.kind = CheckKind(ev.check)
Excluded(ev) == ev.exclusion # "none"
SignalProven(ev) == ev.signal # MissingSignal
DaysProven(ev) == ev.days # MissingDays
ScopeComplete(ev) == ev.scope = "complete"
CostProven(ev) == ev.cost # MissingCost

\* Mirrors cargo `classify` ordering exactly.
Classify(ev) ==
    IF ~Eligible(ev) THEN "not-eligible"
    ELSE IF Excluded(ev) THEN "excluded"
    ELSE IF ~DaysProven(ev) THEN "not-assessed"
    ELSE IF ev.days < CheckDays(ev.check) THEN "not-assessed"
    ELSE IF ~ScopeComplete(ev) THEN "not-assessed"
    ELSE IF ~SignalProven(ev) THEN "not-assessed"
    ELSE IF ev.signal > 0 THEN "not-idle"
    ELSE IF ~CostProven(ev) THEN "not-assessed"
    ELSE IF ev.cost > 0 /\ ev.cost >= CheckThreshold(ev.check) THEN "priced"
    ELSE "below-threshold"

PricedSavings(ev) == IF Classify(ev) = "priced" THEN ev.cost ELSE 0

\* The currency is a consumer request, not provider evidence. In the edge
\* scenario, the consumer requests EUR for a priced subject, then recovers with
\* a USD request for that same subject. Other scenarios request USD.
RequestedCurrencyAt(index) ==
    IF Scenario = "edge" /\ index = 2 THEN "EUR" ELSE "USD"

RecommendationAllowed(classification, currency) ==
    classification = "priced" /\ currency = "USD"

RecommendationStatus(ev, currency) ==
    IF RecommendationAllowed(Classify(ev), currency) THEN "accepted"
    ELSE IF Classify(ev) # "priced" THEN "not-priced"
    ELSE "currency-mismatch"

PublicResult(ev) ==
    [classification |-> Classify(ev),
     savings |-> PricedSavings(ev),
     evidence |-> ev]

\* The public consumer result retains the core outcome while applying its
\* currency argument independently; rejected recommendations carry no savings.
ResultFor(ev, currency) ==
    [classification |-> Classify(ev),
     savings |-> IF RecommendationStatus(ev, currency) = "accepted" THEN ev.cost ELSE 0,
     currency |-> currency,
     recommendation |-> RecommendationStatus(ev, currency),
     evidence |-> ev]

Result(ev) == ResultFor(ev, "USD")

NoResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     evidence |-> Evidence("", 0, "memorydb-cluster", MissingSignal,
                           MissingDays, "none", MissingCost, "none")]

NoConsumerResult ==
    [classification |-> "not-eligible",
     savings |-> 0,
     currency |-> "USD",
     recommendation |-> "not-priced",
     evidence |-> NoResult.evidence]

Calls ==
    CASE Scenario = "happy" -> <<IdleMemoryDb, UnusedHealthCheck>>
      [] Scenario = "failure" -> <<IdleMemoryDb, NoScope>>
      [] Scenario = "edge" -> <<BelowGateHealthCheck, UnusedHealthCheck, UnusedHealthCheck>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {PublicResult(ev) : ev \in AllEvidence}
ConsumerResultDomain == {NoConsumerResult}
    \cup {ResultFor(ev, "USD") : ev \in AllEvidence}
    \cup {ResultFor(ev, "EUR") : ev \in AllEvidence}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoConsumerResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == ResultFor(Calls[call], RequestedCurrencyAt(call))
       IN /\ public_result' = PublicResult(Calls[call])
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.recommendation = "accepted"
                                THEN <<result.savings>>
                                ELSE <<>>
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

USDOnlyPricedRecommendation ==
    \A result \in ConsumerResultDomain :
        (result.recommendation = "accepted" <=>
            RecommendationAllowed(result.classification, result.currency))
        /\ (result.recommendation = "currency-mismatch" =>
            result.classification = "priced" /\ result.currency # "USD")
        /\ (result.recommendation = "not-priced" =>
            result.classification # "priced")
        /\ (result.recommendation # "accepted" => result.savings = 0)

ResultHistoryMatchesPublic ==
    \A i \in 1..Len(history) :
        /\ history[i].classification = PublicResult(history[i].evidence).classification
        /\ history[i].evidence = Calls[i]
        /\ (history[i].recommendation = "accepted" =>
              history[i].savings = PublicResult(history[i].evidence).savings)
        /\ (history[i].recommendation # "accepted" => history[i].savings = 0)

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllEvidence)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ConsumerResultDomain
    /\ history \in Seq(ConsumerResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..5000} \cup {<<>>}
    /\ \A index \in 1..CallLimit : RequestedCurrencyAt(index) \in {"USD", "EUR"}

EvidenceTypes ==
    /\ \A ev \in AllEvidence :
         /\ ev.check \in Checks
         /\ ev.kind \in Kinds
         /\ ev.signal \in SignalDomain
         /\ ev.days \in DaysDomain
         /\ ev.scope \in Scopes
         /\ ev.cost \in CostDomain
         /\ ev.exclusion \in Exclusions
         /\ ev.subject \in 0..10000

EligibilityIsolatesCheck ==
    \A ev \in AllEvidence :
        (Eligible(ev) <=> Classify(ev) # "not-eligible")
    /\ Classify(WrongKind) = "not-eligible"
    /\ Classify(IdleMemoryDb) = "priced"
    /\ Classify(UnusedHealthCheck) = "priced"

NotAssessedHasNoSavings ==
    \A ev \in AllEvidence :
        Classify(ev) \in {"not-assessed", "excluded", "not-eligible", "not-idle"}
            => PricedSavings(ev) = 0
    /\ Classify(NoScope) = "not-assessed"
    /\ Classify(PartialScope) = "not-assessed"
    /\ Classify(MissingCostEv) = "not-assessed"
    /\ Classify(ShortLookback) = "not-assessed"
    /\ PricedSavings(NoScope) = 0

\* Protection and retention exclusions never price and never publish guidance.
ExcludedHasNoSavings ==
    \A ev \in AllEvidence :
        (Excluded(ev) => Classify(ev) = "excluded" /\ PricedSavings(ev) = 0)
    /\ Classify(ProtectedMemoryDb) = "excluded"
    /\ (publication # <<>> => public_result.classification = "priced")

AnActiveSubjectIsNotIdle ==
    \A ev \in AllEvidence :
        (Eligible(ev) /\ SignalProven(ev) /\ ev.signal > 0
            => Classify(ev) = "not-idle" /\ PricedSavings(ev) = 0)
    /\ Classify(ActiveMemoryDb) = "not-idle"

\* Mirrors production: only evidence that passes every gate, including the
\* observation window, reaches the threshold decision. A short lookback is
\* not-assessed (ShortObservationWindow), never below-threshold.
BelowThresholdCostHasNoSavings ==
    /\ Classify(BelowThresholdCost) = "below-threshold"
    /\ PricedSavings(BelowThresholdCost) = 0

ThresholdEitherSide ==
    \A ev \in AllEvidence :
        (Eligible(ev) /\ ~Excluded(ev) /\ DaysProven(ev) /\ ScopeComplete(ev)
            /\ ev.days >= CheckDays(ev.check)
            /\ SignalProven(ev) /\ ev.signal <= 0 /\ CostProven(ev) =>
            (Classify(ev) = "priced" <=>
                ev.cost > 0 /\ ev.cost >= CheckThreshold(ev.check))
            /\ (Classify(ev) = "below-threshold" <=>
                ev.cost <= 0 \/ ev.cost < CheckThreshold(ev.check)))
    /\ Classify(UnusedHealthCheck) = "priced"
    /\ Classify(BelowGateHealthCheck) = "below-threshold"
    /\ Classify(BelowThresholdCost) = "below-threshold"
    /\ IdleMemoryDb.cost = 4000
    /\ BelowThresholdCost.cost = MemoryDbThreshold - 1

PricedSavingsEqualsCost ==
    \A ev \in AllEvidence :
        Classify(ev) = "priced" => PricedSavings(ev) = ev.cost

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = ResultFor(Calls[i], RequestedCurrencyAt(i))
    /\ ResultHistoryMatchesPublic
    /\ (Scenario = "edge" /\ Len(history) >= 2 =>
          history[2] = ResultFor(UnusedHealthCheck, "EUR")
          /\ history[2].classification = "priced"
          /\ history[2].recommendation = "currency-mismatch"
          /\ history[2].savings = 0)
    /\ (Scenario = "edge" /\ Len(history) = 3 =>
          history[3] = ResultFor(UnusedHealthCheck, "USD")
          /\ history[3].recommendation = "accepted"
          /\ history[3].savings = 50)
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = PublicResult(Calls[Len(history)]))

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result.classification = public_result.classification
    /\ consumer_result.evidence = public_result.evidence
    /\ (consumer_result.recommendation = "accepted" =>
          /\ public_result.classification = "priced"
          /\ consumer_result.savings = public_result.savings)
    /\ (consumer_result.recommendation # "accepted" => consumer_result.savings = 0)
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (consumer_result.recommendation # "accepted" => publication = <<>>)
    /\ (consumer_result.recommendation = "accepted" =>
          /\ consumer_result.classification = "priced"
          /\ consumer_result.currency = "USD"
          /\ consumer_result.savings = public_result.savings
          /\ consumer_result.savings = consumer_result.evidence.cost
          /\ publication = <<consumer_result.savings>>)
    /\ (consumer_result.recommendation = "currency-mismatch" =>
          /\ consumer_result.classification = "priced"
          /\ consumer_result.currency # "USD"
          /\ consumer_result.savings = 0)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

CurrencyMismatchPreservesPublicValue ==
    /\ (Scenario = "edge" /\ Len(history) >= 2 =>
          /\ history[2] = ResultFor(UnusedHealthCheck, "EUR")
          /\ history[2].classification = "priced"
          /\ history[2].recommendation = "currency-mismatch"
          /\ history[2].savings = 0)
    /\ (Scenario = "edge" /\ Len(history) = 2 =>
          /\ public_result = PublicResult(UnusedHealthCheck)
          /\ public_result.classification = "priced"
          /\ public_result.savings = 50
          /\ consumer_result = history[2])
HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(IdleMemoryDb)
    /\ history[1].classification = "priced"
    /\ history[1].currency = "USD"
    /\ history[1].recommendation = "accepted"
    /\ history[1].savings = 4000
    /\ history[2] = Result(UnusedHealthCheck)
    /\ history[2].classification = "priced"
    /\ history[2].currency = "USD"
    /\ history[2].recommendation = "accepted"
    /\ history[2].savings = 50
    /\ public_result = PublicResult(UnusedHealthCheck)
    /\ consumer_result = ResultFor(UnusedHealthCheck, "USD")
    /\ publication = <<50>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(IdleMemoryDb)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 4000
    /\ history[2] = Result(NoScope)
    /\ history[2].classification = "not-assessed"
    /\ history[2].recommendation = "not-priced"
    /\ history[2].savings = 0
    /\ public_result = PublicResult(NoScope)
    /\ consumer_result = ResultFor(NoScope, "USD")
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(BelowGateHealthCheck)
    /\ history[1].classification = "below-threshold"
    /\ history[1].recommendation = "not-priced"
    /\ history[1].savings = 0
    /\ BelowGateHealthCheck.cost = Route53Threshold - 1
    /\ history[2] = ResultFor(UnusedHealthCheck, "EUR")
    /\ history[2].classification = "priced"
    /\ history[2].currency = "EUR"
    /\ history[2].recommendation = "currency-mismatch"
    /\ history[2].savings = 0
    /\ history[3] = ResultFor(UnusedHealthCheck, "USD")
    /\ history[3].classification = "priced"
    /\ history[3].currency = "USD"
    /\ history[3].recommendation = "accepted"
    /\ history[3].savings = 50
    /\ public_result = PublicResult(UnusedHealthCheck)
    /\ consumer_result = ResultFor(UnusedHealthCheck, "USD")
    /\ publication = <<50>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

=============================================================================
