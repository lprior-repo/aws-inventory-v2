---- MODULE AssessmentAip03 ----
EXTENDS Integers, FiniteSets, Sequences

\* Bounded refinement of rate resolution and price_tiered_usage.  input.rates
\* and input.queries are the resolved-rate/query boundary; result, source and
\* charges are the published TieredPrice boundary.  Recover and RepeatAfterSuccess
\* are fresh calls, not reuse of a prior TieredPrice.  observedAmount is an
\* independent oracle and is never used to compute a price.

CONSTANT Mode
Modes == {"all", "happy", "euro", "failure", "edge", "recovery",
          "mixed-currency", "publication-mismatch", "unmatched-dimension",
          "unknown-unit", "rejection-after-success", "repeat-after-success",
          "repeat-after-recovery"}
ASSUME Mode \in Modes

Scale == 100
Boundary == 100
MaxAttempts == 2
QuantityCases == {0, Boundary, 150, Boundary + 1, Boundary + 11}
EarlyInstant == "2025-12-31T23:59:59Z"
CutoverInstant == "2026-01-01T00:00:00Z"
AtCases == {EarlyInstant, CutoverInstant}
Region == "us-east-1"
OtherRegion == "eu-west-1"
Service == "AIP03Service"
Sku == "AIP03-SKU"
RateIdentity == "AIP03-SKU.SharedRate"
GoodUnit == "Requests"
BadUnit == "Hours"
UnknownUnit == "Mystery"
KnownUnits == {GoodUnit, BadUnit}
UnitLabels == KnownUnits \cup {UnknownUnit, "none"}
Currencies == {"USD", "EUR"}
CurrencyLabels == Currencies \cup {"none"}
PublicationTimestamp == "2026-03-01T12:30:45Z"
LatePublicationTimestamp == "2026-04-01T12:30:45Z"
PublicationDate == "2026-03-01"
LatePublicationDate == "2026-04-01"
PublicationTimestamps == {PublicationTimestamp, LatePublicationTimestamp}
PublicationDates == {PublicationDate, LatePublicationDate}

FirstRate(at) == IF at = EarlyInstant THEN 1001 ELSE 2001
SecondRate(at) == IF at = EarlyInstant THEN 502 ELSE 602
RateInstant(effective) == IF effective = "early" THEN EarlyInstant ELSE CutoverInstant
EffectiveAt(at) == IF at = EarlyInstant THEN "early" ELSE "late"
OppositeEffective(effective) == IF effective = "early" THEN "late" ELSE "early"
RateDate(at) == IF at = EarlyInstant THEN "2025-01-01" ELSE "2026-01-01"
TierRate(effective, tier) ==
  IF tier = 1 THEN FirstRate(RateInstant(effective)) ELSE SecondRate(RateInstant(effective))

LowerUnits(quantity) == IF quantity < Boundary THEN quantity ELSE Boundary
UpperUnits(quantity) == IF quantity > Boundary THEN quantity - Boundary ELSE 0
PublishedCharges(quantity) ==
    IF quantity = 0 THEN <<>>
    ELSE IF quantity <= Boundary THEN <<quantity>>
    ELSE <<Boundary, quantity - Boundary>>
WeightedNumerator(quantity, at) ==
    FirstRate(at) * LowerUnits(quantity) + SecondRate(at) * UpperUnits(quantity)
TotalExact(quantity, at) == WeightedNumerator(quantity, at) \div Scale
AmountIsExact(quantity, at) == WeightedNumerator(quantity, at) % Scale = 0

NoPublication == [kind |-> "none", units |-> 0, currency |-> "none"]
AmountResult(units, currency) == [kind |-> "amount", units |-> units, currency |-> currency]
AmountValues == {0, 1001, 1252, 2001, 2302}
ResultType == [kind: {"none", "amount"}, units: 0..3000, currency: CurrencyLabels]
ObservedAmount == [kind |-> "observed", units |-> 777, currency |-> "EUR",
                   publicationDate |-> "2026-02-01"]

NoSource == [partition |-> "none", region |-> "none", sku |-> "none",
             service |-> "none", effectiveDate |-> "none",
             publicationDate |-> "none", publicationTimestamp |-> "none",
             currency |-> "none", unit |-> "none"]
SourceType == [partition: {"aws", "none"}, region: {Region, OtherRegion, "none"},
               sku: {Sku, "none"}, service: {Service, "none"},
               effectiveDate: {"none", "2025-01-01", "2026-01-01"},
               publicationDate: PublicationDates \cup {"none"},
               publicationTimestamp: PublicationTimestamps \cup {"none"},
               currency: CurrencyLabels, unit: UnitLabels]

Scenarios == {"happy", "euro", "mixed-effective", "mixed-currency",
              "publication-mismatch", "unmatched-dimension", "unit-mismatch",
              "unknown-unit"}
RecoveryModes == {"all", "recovery", "repeat-after-recovery"}
RepeatModes == {"all", "rejection-after-success", "repeat-after-success",
                "repeat-after-recovery"}
InitialScenario ==
  IF Mode = "all" THEN "happy"
  ELSE IF Mode \in {"recovery", "repeat-after-recovery"} THEN "unit-mismatch"
  ELSE IF Mode \in {"rejection-after-success", "repeat-after-success"} THEN "happy"
  ELSE IF Mode = "failure" THEN "mixed-effective"
  ELSE IF Mode = "edge" THEN "happy"
  ELSE Mode
InitialScenarios == IF Mode = "all" THEN Scenarios ELSE {InitialScenario}
ScenarioFor(mode, number) ==
  IF mode \in {"recovery", "repeat-after-recovery"}
    THEN IF number = 0 THEN "unit-mismatch" ELSE "happy"
  ELSE IF mode = "rejection-after-success"
    THEN IF number = 0 THEN "happy" ELSE "mixed-currency"
  ELSE IF mode = "repeat-after-success" THEN "happy"
  ELSE IF mode = "failure" THEN "mixed-effective"
  ELSE mode
PermittedQuantities ==
  IF Mode = "edge" THEN {Boundary, Boundary + 11}
  ELSE IF Mode = "all" THEN QuantityCases ELSE {150}
PermittedInstants ==
  IF Mode \in {"happy", "euro", "edge"} THEN {CutoverInstant}
  ELSE IF Mode = "all" THEN AtCases ELSE {EarlyInstant}

\* Each rate is a typed resolved rate.  Publication and currency remain input
\* data, rather than constants of the pricing policy.
Rate(scenario, tier, at) ==
  [source |-> IF scenario = "publication-mismatch" /\ tier = 2
               THEN "source-b" ELSE "source-a",
   publicationTimestamp |-> IF scenario = "publication-mismatch" /\ tier = 2
                            THEN LatePublicationTimestamp ELSE PublicationTimestamp,
   publicationDate |-> IF scenario = "publication-mismatch" /\ tier = 2
                       THEN LatePublicationDate ELSE PublicationDate,
   partition |-> "aws", region |-> IF scenario = "unmatched-dimension" THEN OtherRegion ELSE Region,
   sku |-> Sku, service |-> Service,
   effective |-> IF scenario = "mixed-effective" /\ tier = 2
                 THEN OppositeEffective(EffectiveAt(at)) ELSE EffectiveAt(at),
   currency |-> IF scenario = "euro" THEN "EUR"
                ELSE IF scenario = "mixed-currency" /\ tier = 2 THEN "EUR" ELSE "USD",
   unit |-> IF scenario = "unknown-unit" THEN UnknownUnit ELSE GoodUnit,
   identity |-> RateIdentity, termType |-> "OnDemand", tier |-> tier,
   amount |-> TierRate(IF scenario = "mixed-effective" /\ tier = 2
                       THEN OppositeEffective(EffectiveAt(at)) ELSE EffectiveAt(at), tier)]

\* Independent resolution queries permit the same mixed-source/mixed-currency
\* inputs as the consumer tests; unmatched dimensions fail before selection.
QueryFor(rate, scenario, at) ==
  [currency |-> rate.currency, unit |-> rate.unit,
   at |-> IF scenario = "mixed-effective" THEN RateInstant(rate.effective) ELSE at,
   region |-> Region, service |-> Service, tier |-> rate.tier]
Input(scenario, at) ==
  [rates |-> <<Rate(scenario, 1, at), Rate(scenario, 2, at)>>,
   queries |-> <<QueryFor(Rate(scenario, 1, at), scenario, at),
                 QueryFor(Rate(scenario, 2, at), scenario, at)>>]
InputValues == {Input(s, at) : s \in Scenarios, at \in AtCases}
CurrencyOf(input) == input.rates[1].currency
SourceView(input) ==
  LET rate == input.rates[1]
  IN [partition |-> rate.partition, region |-> rate.region, sku |-> rate.sku,
      service |-> rate.service, effectiveDate |-> RateDate(RateInstant(rate.effective)),
      publicationDate |-> rate.publicationDate,
      publicationTimestamp |-> rate.publicationTimestamp,
      currency |-> rate.currency, unit |-> rate.unit]

RateMatchesQuery(rate, query) ==
  /\ rate.currency = query.currency
  /\ rate.unit = query.unit
  /\ rate.effective = EffectiveAt(query.at)
  /\ rate.tier = query.tier
  /\ rate.amount = TierRate(rate.effective, rate.tier)
  /\ rate.region = query.region
  /\ rate.service = query.service
  /\ rate.partition = "aws"
  /\ rate.sku = Sku

\* The only selection classifier used by both actions and invariants.
SelectionError(input) ==
  LET rates == input.rates
      queries == input.queries
  IN IF Len(rates) # 2 \/ Len(queries) # 2 THEN "Unpriced"
     ELSE IF \E i \in {1, 2}:
            (rates[i].region # queries[i].region \/ rates[i].service # queries[i].service)
          THEN "UnmatchedDimension"
     ELSE IF \A i \in {1, 2}: RateMatchesQuery(rates[i], queries[i]) THEN "none"
     ELSE "NoMatch"

\* The only tier-consumer classifier used by publication and invariants.
ScheduleError(input, usageUnit, quantity, at) ==
  LET first == input.rates[1]
      second == input.rates[2]
  IN IF Len(input.rates) # 2 \/ Len(input.queries) # 2 THEN "Unpriced"
     ELSE IF first.unit \notin KnownUnits \/ second.unit \notin KnownUnits THEN "UnknownUnit"
     ELSE IF first.unit # usageUnit \/ second.unit # usageUnit \/ first.unit # second.unit
          THEN "UnitMismatch"
     ELSE IF first.source # second.source THEN "MixedSources"
     ELSE IF (first.publicationDate # second.publicationDate
              \/ first.publicationTimestamp # second.publicationTimestamp)
          THEN "MixedSources"
     ELSE IF (first.region # second.region \/ first.service # second.service)
          THEN "MixedOffers"
     ELSE IF first.identity # second.identity THEN "MixedRateIdentities"
     ELSE IF first.termType # second.termType THEN "MixedTermTypes"
     ELSE IF first.effective # second.effective THEN "MixedEffectiveIntervals"
     ELSE IF first.currency # second.currency THEN "MixedCurrencies"
     ELSE IF ~AmountIsExact(quantity, at) THEN "InexactAmount"
     ELSE "none"

VARIABLES phase, quantity, at, requestedUnit, status, result, source,
          charges, attempt, observedAmount, derivedAmount, input, scenario,
          reached, lastError
vars == <<phase, quantity, at, requestedUnit, status, result, source, charges,
          attempt, observedAmount, derivedAmount, input, scenario, reached, lastError>>
Phases == {"ready", "selected", "published", "reject", "done"}
Statuses == {"pending", "priced", "rejected", "unknown"}
Errors == {"none", "Unpriced", "NoMatch", "UnmatchedDimension", "UnknownUnit",
           "UnitMismatch", "MixedSources", "MixedOffers", "MixedRateIdentities",
           "MixedTermTypes", "MixedEffectiveIntervals", "MixedCurrencies", "InexactAmount"}
Events == Scenarios \cup {"priced", "rejected", "recovered"}

\* NextScenarios depends on the declared attempt variable.
NextScenarios ==
  IF Mode = "all" THEN Scenarios
  ELSE IF Mode \in (RecoveryModes \cup RepeatModes)
    THEN {ScenarioFor(Mode, attempt + 1)}
  ELSE {}

Init ==
  /\ scenario \in InitialScenarios
  /\ quantity \in PermittedQuantities
  /\ at \in PermittedInstants
  /\ input = Input(scenario, at)
  /\ requestedUnit = IF scenario = "unit-mismatch" THEN BadUnit ELSE GoodUnit
  /\ phase = "ready"
  /\ status = "pending"
  /\ result = NoPublication
  /\ source = NoSource
  /\ charges = <<>>
  /\ attempt = 0
  /\ observedAmount = ObservedAmount
  /\ derivedAmount = NoPublication
  /\ reached = {}
  /\ lastError = "none"

SelectRates ==
  /\ phase = "ready"
  /\ SelectionError(input) = "none"
  /\ phase' = "selected"
  /\ status' = "pending"
  /\ lastError' = "none"
  /\ UNCHANGED <<quantity, at, requestedUnit, result, source, charges, attempt,
                 observedAmount, derivedAmount, input, scenario, reached>>

RejectSelection ==
  LET error == SelectionError(input)
  IN /\ phase = "ready"
     /\ error # "none"
     /\ phase' = "reject"
     /\ status' = "unknown"
     /\ result' = NoPublication
     /\ source' = NoSource
     /\ charges' = <<>>
     /\ derivedAmount' = NoPublication
     /\ lastError' = error
     /\ reached' = reached \cup {scenario, "rejected"}
     /\ UNCHANGED <<quantity, at, requestedUnit, attempt, observedAmount, input, scenario>>

PriceSelected ==
  LET error == ScheduleError(input, requestedUnit, quantity, at)
  IN /\ phase = "selected"
     /\ phase' = IF error = "none" THEN "published" ELSE "reject"
     /\ status' = IF error = "none" THEN "priced" ELSE "rejected"
     /\ result' = IF error = "none"
                  THEN AmountResult(TotalExact(quantity, at), CurrencyOf(input))
                  ELSE NoPublication
     /\ source' = IF error = "none" THEN SourceView(input) ELSE NoSource
     /\ charges' = IF error = "none" THEN PublishedCharges(quantity) ELSE <<>>
     /\ derivedAmount' = IF error = "none"
                         THEN AmountResult(TotalExact(quantity, at), CurrencyOf(input))
                         ELSE NoPublication
     /\ lastError' = error
     /\ reached' = reached \cup {scenario}
                   \cup (IF error = "none" THEN {"priced"} ELSE {"rejected"})
                   \cup (IF error = "none" /\ "rejected" \in reached
                         THEN {"recovered"} ELSE {})
     /\ UNCHANGED <<quantity, at, requestedUnit, attempt, observedAmount, input, scenario>>

\* A fresh attempt clears every published field before resolution.
StartAttempt(next) ==
  /\ input' = Input(next, at)
  /\ scenario' = next
  /\ requestedUnit' = IF next = "unit-mismatch" THEN BadUnit ELSE GoodUnit
  /\ phase' = "ready"
  /\ status' = "pending"
  /\ result' = NoPublication
  /\ source' = NoSource
  /\ charges' = <<>>
  /\ derivedAmount' = NoPublication
  /\ attempt' = attempt + 1
  /\ lastError' = "none"
  /\ UNCHANGED <<quantity, at, observedAmount, reached>>

Recover ==
  /\ phase \in {"reject", "done"}
  /\ status \in {"rejected", "unknown"}
  /\ Mode \in RecoveryModes
  /\ attempt < MaxAttempts
  /\ \E next \in NextScenarios: StartAttempt(next)

RepeatAfterSuccess ==
  /\ phase \in {"published", "done"}
  /\ status = "priced"
  /\ Mode \in RepeatModes
  /\ attempt < MaxAttempts
  /\ \E next \in NextScenarios: StartAttempt(next)

Finish ==
  /\ phase = "published"
  /\ phase' = "done"
  /\ UNCHANGED <<quantity, at, requestedUnit, status, result, source, charges,
                 attempt, observedAmount, derivedAmount, input, scenario, reached, lastError>>
FinishRejected ==
  /\ phase = "reject"
  /\ phase' = "done"
  /\ UNCHANGED <<quantity, at, requestedUnit, status, result, source, charges,
                 attempt, observedAmount, derivedAmount, input, scenario, reached, lastError>>
Done == /\ phase = "done" /\ UNCHANGED vars
Next == SelectRates \/ RejectSelection \/ PriceSelected \/ Recover
        \/ RepeatAfterSuccess \/ Finish \/ FinishRejected \/ Done
Spec == Init /\ [][Next]_vars

ResultWellFormed(value) ==
  /\ (value.kind = "none" => value = NoPublication)
  /\ (value.kind = "amount" =>
        /\ value.units \in AmountValues
        /\ value.currency \in Currencies)
NoPublishedEvidence ==
  /\ result = NoPublication
  /\ source = NoSource
  /\ charges = <<>>
  /\ derivedAmount = NoPublication

TypeOK ==
  /\ phase \in Phases
  /\ quantity \in QuantityCases
  /\ at \in AtCases
  /\ requestedUnit \in UnitLabels
  /\ status \in Statuses
  /\ attempt \in 0..MaxAttempts
  /\ result \in ResultType
  /\ derivedAmount \in ResultType
  /\ source \in SourceType
  /\ charges \in {<<>>, <<Boundary>>, <<Boundary, 50>>, <<Boundary, 1>>, <<Boundary, 11>>}
  /\ observedAmount = ObservedAmount
  /\ input \in InputValues
  /\ scenario \in Scenarios
  /\ reached \subseteq Events
  /\ lastError \in Errors

InputMatchesScenario == input = Input(scenario, at)
ResultCoherent == ResultWellFormed(result) /\ ResultWellFormed(derivedAmount)
HonestNegativeEvidence ==
  /\ status \in {"pending", "unknown", "rejected"} => NoPublishedEvidence
  /\ status \in {"unknown", "rejected"} => lastError # "none"
  /\ status = "pending" => lastError = "none"
FailClosed ==
  status = "priced" =>
    /\ SelectionError(input) = "none"
    /\ ScheduleError(input, requestedUnit, quantity, at) = "none"
    /\ lastError = "none"
RejectedAttemptClearsPublication == phase = "reject" => NoPublishedEvidence /\ lastError # "none"
ReplayAfterRejectClearsStale ==
  "priced" \in reached /\ status # "priced" => NoPublishedEvidence

TierSelectionIsContiguous ==
  /\ 0 < Boundary
  /\ Boundary % Scale = 0
  /\ FirstRate(EarlyInstant) > 0
  /\ SecondRate(EarlyInstant) > 0
  /\ FirstRate(CutoverInstant) > 0
  /\ SecondRate(CutoverInstant) > 0
TierQuantitiesPartitionInput == status = "priced" =>
  IF quantity = 0 THEN charges = <<>>
  ELSE IF quantity <= Boundary THEN charges = <<quantity>>
  ELSE charges = <<Boundary, quantity - Boundary>>
WeightedSumIsExact == status = "priced" =>
  result = AmountResult(TotalExact(quantity, at), CurrencyOf(input))
PublicationHasSource == status = "priced" =>
  /\ source = SourceView(input)
  /\ source.publicationDate # "none"
  /\ source.publicationTimestamp # "none"
UnknownUnitsNeverPrice ==
  (requestedUnit \notin KnownUnits
   \/ \E i \in {1, 2}: input.rates[i].unit \notin KnownUnits) =>
    status # "priced" /\ NoPublishedEvidence
KnownZeroIsPriced == quantity = 0 /\ status = "priced" =>
  /\ result = AmountResult(0, CurrencyOf(input))
  /\ charges = <<>>
ExactBoundaryUsesLowerTierOnly == quantity = Boundary /\ status = "priced" =>
  /\ charges = <<Boundary>>
  /\ result = AmountResult(TotalExact(quantity, at), CurrencyOf(input))
InexactAmountIsNeverRounded == ~AmountIsExact(quantity, at) =>
  status # "priced" /\ NoPublishedEvidence
MixedCurrencyNeverPrices == input.rates[1].currency # input.rates[2].currency =>
  status # "priced" /\ NoPublishedEvidence
PublicationMismatchNeverPrices ==
  (input.rates[1].publicationDate # input.rates[2].publicationDate
   \/ input.rates[1].publicationTimestamp # input.rates[2].publicationTimestamp) =>
    status # "priced" /\ NoPublishedEvidence
UnmatchedDimensionNeverPrices == SelectionError(input) = "UnmatchedDimension" =>
  status # "priced" /\ NoPublishedEvidence
CutoverSelectsLateSource == status = "priced" /\ at = CutoverInstant =>
  /\ source.effectiveDate = "2026-01-01"
  /\ \A i \in {1, 2}: input.rates[i].effective = "late"
ObservedAmountIsIndependent ==
  /\ observedAmount = ObservedAmount
  /\ status = "priced" => derivedAmount = result /\ result # ObservedAmount
RecoveryPublishesFreshTotal == phase = "published" /\ attempt > 0 =>
  /\ status = "priced"
  /\ result = AmountResult(TotalExact(quantity, at), CurrencyOf(input))
  /\ source = SourceView(input)
  /\ derivedAmount = result
  /\ observedAmount = ObservedAmount

Safety ==
  /\ InputMatchesScenario
  /\ ResultCoherent
  /\ HonestNegativeEvidence
  /\ FailClosed
  /\ RejectedAttemptClearsPublication
  /\ ReplayAfterRejectClearsStale
  /\ TierSelectionIsContiguous
  /\ TierQuantitiesPartitionInput
  /\ WeightedSumIsExact
  /\ PublicationHasSource
  /\ UnknownUnitsNeverPrice
  /\ KnownZeroIsPriced
  /\ ExactBoundaryUsesLowerTierOnly
  /\ InexactAmountIsNeverRounded
  /\ MixedCurrencyNeverPrices
  /\ PublicationMismatchNeverPrices
  /\ UnmatchedDimensionNeverPrices
  /\ CutoverSelectsLateSource
  /\ ObservedAmountIsIndependent
  /\ RecoveryPublishesFreshTotal

ReachedHappy == Mode = "happy" /\ phase = "published" /\ scenario = "happy" /\ status = "priced"
ReachedEuro == Mode = "euro" /\ phase = "published" /\ result.currency = "EUR"
ReachedFailure == Mode = "failure" /\ phase = "reject" /\ lastError = "MixedEffectiveIntervals"
ReachedEdge == Mode = "edge" /\ phase = "published" /\ quantity = Boundary
               /\ at = CutoverInstant /\ charges = <<Boundary>>
ReachedRecovery == Mode = "recovery" /\ phase = "published" /\ attempt = 1
                   /\ "unit-mismatch" \in reached /\ "recovered" \in reached
ReachedMixedCurrency == Mode = "mixed-currency" /\ phase = "reject"
                        /\ lastError = "MixedCurrencies"
ReachedPublicationMismatch == Mode = "publication-mismatch" /\ phase = "reject"
                              /\ lastError = "MixedSources"
                              /\ input.rates[1].publicationDate # input.rates[2].publicationDate
ReachedUnmatchedDimension == Mode = "unmatched-dimension" /\ phase = "reject"
                             /\ status = "unknown" /\ lastError = "UnmatchedDimension"
ReachedUnknownUnit == Mode = "unknown-unit" /\ phase = "reject"
                      /\ status = "rejected" /\ lastError = "UnknownUnit"
ReachedRejectionAfterSuccess == Mode = "rejection-after-success" /\ phase = "reject"
                                /\ attempt = 1 /\ "happy" \in reached
                                /\ lastError = "MixedCurrencies"
ReachedRepeatAfterSuccess == Mode = "repeat-after-success" /\ phase = "published"
                             /\ attempt = 1 /\ "recovered" \notin reached
ReachedRepeatAfterRecovery == Mode = "repeat-after-recovery" /\ phase = "published"
                              /\ attempt = 2 /\ "recovered" \in reached

NotReachedHappy == ~ReachedHappy
NotReachedEuro == ~ReachedEuro
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
NotReachedMixedCurrency == ~ReachedMixedCurrency
NotReachedPublicationMismatch == ~ReachedPublicationMismatch
NotReachedUnmatchedDimension == ~ReachedUnmatchedDimension
NotReachedUnknownUnit == ~ReachedUnknownUnit
NotReachedRejectionAfterSuccess == ~ReachedRejectionAfterSuccess
NotReachedRepeatAfterSuccess == ~ReachedRepeatAfterSuccess
NotReachedRepeatAfterRecovery == ~ReachedRepeatAfterRecovery
====
