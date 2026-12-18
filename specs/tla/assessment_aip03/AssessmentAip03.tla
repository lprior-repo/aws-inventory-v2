---- MODULE AssessmentAip03 ----
EXTENDS Integers, FiniteSets, Sequences

CONSTANT Mode
Modes == {"all", "happy", "failure", "edge", "recovery"}
ASSUME Mode \in Modes

Scale == 100
Boundary == 100
QuantityCases == {0, Boundary, 150, Boundary + 1, Boundary + 11}
EarlyInstant == "2025-12-31T23:59:59Z"
CutoverInstant == "2026-01-01T00:00:00Z"
AtCases == {EarlyInstant, CutoverInstant}
FirstRate(at) == IF at = EarlyInstant THEN 1001 ELSE 2001
SecondRate(at) == IF at = EarlyInstant THEN 502 ELSE 602
NoPublication == [kind |-> "none", units |-> 0]
NoSource == [partition |-> "none", region |-> "none", sku |-> "none",
             effectiveDate |-> "none", publicationDate |-> "none", currency |-> "none"]
AmountResult(units) == [kind |-> "amount", units |-> units]
ObservedAmount == "independent CUR observation"
Currency == "USD"
GoodUnit == "Requests"
BadUnit == "Hours"
Statuses == {"pending", "priced", "rejected"}
Phases == {"ready", "published", "reject", "recovered", "done"}
PermittedQuantities ==
    IF Mode = "edge" THEN {Boundary, Boundary + 11}
    ELSE IF Mode \in {"happy", "failure", "recovery"} THEN {150}
    ELSE QuantityCases
PermittedInstants ==
    IF Mode = "edge" THEN {CutoverInstant}
    ELSE IF Mode = "happy" THEN {CutoverInstant}
    ELSE IF Mode \in {"failure", "recovery"} THEN {EarlyInstant}
    ELSE AtCases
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
RateDate(at) == IF at = EarlyInstant THEN "2025-01-01" ELSE "2026-01-01"
Source(at) == [partition |-> "aws", region |-> "us-east-1", sku |-> "AIP03-SKU",
                effectiveDate |-> RateDate(at), publicationDate |-> "2026-03-01",
                currency |-> Currency]

VARIABLES phase, quantity, at, requestedUnit, status, result, source,
          charges, attempt, observedAmount, derivedAmount
vars == <<phase, quantity, at, requestedUnit, status, result, source,
          charges, attempt, observedAmount, derivedAmount>>

Init ==
    /\ phase = "ready"
    /\ quantity \in PermittedQuantities
    /\ at \in PermittedInstants
    /\ requestedUnit = GoodUnit
    /\ status = "pending"
    /\ result = NoPublication
    /\ source = NoSource
    /\ charges = <<>>
    /\ attempt = 0
    /\ observedAmount = ObservedAmount
    /\ derivedAmount = NoPublication

Publish ==
    /\ phase = "ready"
    /\ Mode # "recovery"
    /\ requestedUnit = GoodUnit
    /\ AmountIsExact(quantity, at)
    /\ phase' = "published"
    /\ status' = "priced"
    /\ result' = AmountResult(TotalExact(quantity, at))
    /\ source' = Source(at)
    /\ charges' = PublishedCharges(quantity)
    /\ derivedAmount' = AmountResult(TotalExact(quantity, at))
    /\ UNCHANGED <<quantity, at, requestedUnit, attempt, observedAmount>>

RejectInexact ==
    /\ phase = "ready"
    /\ requestedUnit = GoodUnit
    /\ ~AmountIsExact(quantity, at)
    /\ phase' = "reject"
    /\ status' = "rejected"
    /\ result' = NoPublication
    /\ source' = NoSource
    /\ charges' = <<>>
    /\ derivedAmount' = NoPublication
    /\ attempt' = 1
    /\ UNCHANGED <<quantity, at, requestedUnit, observedAmount>>

RejectUnit ==
    /\ phase = "ready"
    /\ Mode \in {"all", "failure", "recovery"}
    /\ AmountIsExact(quantity, at)
    /\ phase' = "reject"
    /\ requestedUnit' = BadUnit
    /\ status' = "rejected"
    /\ result' = NoPublication
    /\ source' = NoSource
    /\ charges' = <<>>
    /\ derivedAmount' = NoPublication
    /\ attempt' = 1
    /\ UNCHANGED <<quantity, at, observedAmount>>

Recover ==
    /\ phase = "reject"
    /\ requestedUnit = BadUnit
    /\ phase' = "recovered"
    /\ requestedUnit' = GoodUnit
    /\ status' = "pending"
    /\ result' = NoPublication
    /\ source' = NoSource
    /\ charges' = <<>>
    /\ derivedAmount' = NoPublication
    /\ UNCHANGED <<quantity, at, attempt, observedAmount>>

PublishRecovered ==
    /\ phase = "recovered"
    /\ requestedUnit = GoodUnit
    /\ AmountIsExact(quantity, at)
    /\ phase' = "published"
    /\ status' = "priced"
    /\ result' = AmountResult(TotalExact(quantity, at))
    /\ source' = Source(at)
    /\ charges' = PublishedCharges(quantity)
    /\ derivedAmount' = AmountResult(TotalExact(quantity, at))
    /\ UNCHANGED <<quantity, at, requestedUnit, attempt, observedAmount>>

Finish ==
    /\ phase = "published"
    /\ Mode \in {"all", "happy", "failure", "edge", "recovery"}
    /\ phase' = "done"
    /\ UNCHANGED <<quantity, at, requestedUnit, status, result, source,
                   charges, attempt, observedAmount, derivedAmount>>
FinishRejected ==
    /\ phase = "reject"
    /\ requestedUnit = GoodUnit
    /\ Mode \in {"all", "edge", "recovery"}
    /\ phase' = "done"
    /\ UNCHANGED <<quantity, at, requestedUnit, status, result, source,
                   charges, attempt, observedAmount, derivedAmount>>
Done == /\ phase = "done" /\ UNCHANGED vars
Next == Publish \/ RejectInexact \/ RejectUnit \/ Recover \/ PublishRecovered \/ Finish \/ FinishRejected \/ Done
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ quantity \in QuantityCases
    /\ at \in AtCases
    /\ requestedUnit \in {GoodUnit, BadUnit}
    /\ status \in Statuses
    /\ attempt \in 0..1
    /\ result \in {NoPublication, AmountResult(0), AmountResult(1001), AmountResult(1252),
                    AmountResult(2001), AmountResult(2302)}
    /\ source \in {NoSource, Source(EarlyInstant), Source(CutoverInstant)}
    /\ charges \in {<<>>, <<Boundary>>, <<Boundary, 50>>, <<Boundary, 1>>, <<Boundary, 11>>}
    /\ observedAmount = ObservedAmount
    /\ derivedAmount \in {NoPublication, AmountResult(0), AmountResult(1001),
                           AmountResult(1252), AmountResult(2001), AmountResult(2302)}

TierSelectionIsContiguous ==
    /\ 0 < Boundary
    /\ Boundary % Scale = 0
    /\ FirstRate(EarlyInstant) > 0
    /\ SecondRate(EarlyInstant) > 0
    /\ FirstRate(CutoverInstant) > 0
    /\ SecondRate(CutoverInstant) > 0
TierQuantitiesPartitionInput ==
    status = "priced" =>
        IF quantity = 0 THEN charges = <<>>
        ELSE IF quantity <= Boundary THEN charges = <<quantity>>
        ELSE charges = <<Boundary, quantity - Boundary>>
WeightedSumIsExact == status = "priced" => result = AmountResult(TotalExact(quantity, at))
PublicationHasSource == status = "priced" =>
    /\ source.currency = Currency
    /\ source.partition = "aws"
    /\ source.region = "us-east-1"
    /\ source.sku = "AIP03-SKU"
    /\ source.effectiveDate = RateDate(at)
UnknownUnitsNeverPrice == requestedUnit # GoodUnit =>
    /\ status # "priced"
    /\ result = NoPublication
    /\ charges = <<>>
KnownZeroIsPriced == quantity = 0 /\ status = "priced" =>
    /\ result = AmountResult(0)
    /\ charges = <<>>
ExactBoundaryUsesLowerTierOnly == quantity = Boundary /\ status = "priced" =>
    /\ charges = <<Boundary>>
    /\ result = AmountResult(TotalExact(quantity, at))
InexactAmountIsNeverRounded == ~AmountIsExact(quantity, at) =>
    /\ status # "priced"
    /\ result = NoPublication
    /\ derivedAmount = NoPublication
CutoverSelectsLateSource == status = "priced" /\ at = CutoverInstant
    => source = Source(CutoverInstant)
ObservedAmountIsIndependent ==
    /\ observedAmount = ObservedAmount
    /\ (status = "priced" => derivedAmount = result)
RejectedAttemptClearsPublication == phase = "reject" =>
    /\ result = NoPublication
    /\ source = NoSource
    /\ derivedAmount = NoPublication
    /\ charges = <<>>
RecoveryPublishesFreshTotal == phase = "published" /\ attempt = 1 =>
    /\ status = "priced"
    /\ result = AmountResult(TotalExact(quantity, at))
    /\ source = Source(at)
    /\ derivedAmount = result
    /\ observedAmount = ObservedAmount

NotReachedHappy == Mode = "happy" => phase # "published"
NotReachedFailure == Mode = "failure" => ~(phase = "published" /\ attempt = 1)
NotReachedEdge == Mode = "edge" =>
    ~(phase = "published" /\ quantity = Boundary /\ at = CutoverInstant)
RecoveryWasReached == Mode = "recovery" /\ phase = "published" => attempt = 1
NotReachedRecovery == Mode = "recovery" => ~(phase = "published" /\ attempt = 1)
====
