---- MODULE AssessmentWbalancing03 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"target", "capacity", "failure"}
ASSUME Scenario \in Scenarios

TargetID == "balancing.unattached_target_group"
CapacityID == "balancing.unused_capacity_reservation"

\* Model units are small so TLC integers never overflow. Scale stands for the
\* Rust SCALE (1e10 units per hour); LookbackHours stands for 720 hours.
Scale == 10
LookbackHours == 720
LookbackQuantity == LookbackHours * Scale
EvidenceReferences == {17, 18}

NoResult == [decision |-> "none", amount |-> 0, quantity |-> 0, check |-> "none",
    evidence |-> 0]
NoConsumer == [assessment |-> NoResult, publications |-> <<>>, status |-> "none"]

ExpectedKind(check) == IF check = TargetID THEN "target-group" ELSE "load-balancer"
ExpectedSource(check) == IF check = TargetID THEN "elbv2-tg" ELSE "elbv2-lb"
ExpectedUnit(check) == IF check = TargetID THEN "target-group-hours" ELSE "load-balancer-hours"

Base == [check |-> TargetID, subject |-> 1,
    kind |-> "target-group", source |-> "elbv2-tg", unit |-> "target-group-hours",
    provenance_valid |-> TRUE, fresh |-> TRUE, subject_present |-> TRUE,
    signal_present |-> TRUE, listeners |-> 0, rules |-> 0, asgs |-> 0, listing_complete |-> TRUE,
    reserved |-> 0, hours |-> 0, attached |-> 0, availability |-> 0,
    protection |-> "none", price_present |-> TRUE, price_valid |-> TRUE, rate |-> 0,
    evidence |-> 17]

TGBase == Base

LBBase == [Base EXCEPT !.check = CapacityID, !.kind = "load-balancer",
    !.source = "elbv2-lb", !.unit = "load-balancer-hours",
    !.reserved = 1, !.hours = 2 * Scale, !.rate = 3]

TGInputs == {TGBase,
    [TGBase EXCEPT !.fresh = FALSE],
    [TGBase EXCEPT !.provenance_valid = FALSE],
    [TGBase EXCEPT !.subject_present = FALSE],
    [TGBase EXCEPT !.kind = "load-balancer"],
    [TGBase EXCEPT !.signal_present = FALSE],
    [TGBase EXCEPT !.listing_complete = FALSE],
    [TGBase EXCEPT !.listeners = 1],
    [TGBase EXCEPT !.asgs = 1],
    [TGBase EXCEPT !.protection = "retention"]}

LBInputs == {LBBase,
    [LBBase EXCEPT !.hours = 0],
    [LBBase EXCEPT !.reserved = 0],
    [LBBase EXCEPT !.reserved = 0, !.hours = 0],
    [LBBase EXCEPT !.reserved = 2, !.hours = LookbackQuantity + Scale],
    [LBBase EXCEPT !.hours = LookbackQuantity + Scale],
    [LBBase EXCEPT !.hours = -1],
    \* 3 * 7 = 21 is not a multiple of Scale: production rejects the price as inexact.
    [LBBase EXCEPT !.hours = 7],
    \* A second priced rate; with rate 3 it prices the same finding at a different amount.
    [LBBase EXCEPT !.rate = 4],
    [LBBase EXCEPT !.attached = 1],
    \* Every reserved unit is held for availability: not eligible.
    [LBBase EXCEPT !.availability = 1],
    \* Two units, one held for availability: a partial split is unknown.
    [LBBase EXCEPT !.reserved = 2, !.availability = 1],
    \* One unit, no billed hours, one unit held for availability: units and hours disagree.
    [LBBase EXCEPT !.hours = 0, !.availability = 1],
    [LBBase EXCEPT !.protection = "delete"],
    [LBBase EXCEPT !.price_present = FALSE],
    [LBBase EXCEPT !.price_valid = FALSE],
    [LBBase EXCEPT !.rate = 0],
    [LBBase EXCEPT !.signal_present = FALSE],
    [LBBase EXCEPT !.fresh = FALSE],
    [LBBase EXCEPT !.provenance_valid = FALSE],
    [LBBase EXCEPT !.kind = "target-group"],
    [LBBase EXCEPT !.subject = 2, !.evidence = 18]}

FailureInputs == {[TGBase EXCEPT !.provenance_valid = FALSE],
    [LBBase EXCEPT !.provenance_valid = FALSE]}

AllInputs == TGInputs \cup LBInputs
Inputs == CASE Scenario = "target" -> TGInputs
             [] Scenario = "capacity" -> LBInputs
             [] Scenario = "failure" -> FailureInputs

\* Kind, source and unit must all name the check's own signal.
Admitted(i) ==
    /\ i.kind = ExpectedKind(i.check)
    /\ i.source = ExpectedSource(i.check)
    /\ i.unit = ExpectedUnit(i.check)

\* Units reserved for availability are excluded from the unused-capacity check.
FullyHeldForAvailability(i) ==
    /\ i.check = CapacityID
    /\ i.reserved > 0
    /\ i.availability = i.reserved

\* Production rounds nothing: a non-exact product is rejected before pricing.
RawAmount(i) == (i.rate * i.hours) \div Scale
Exact(i) == i.rate * i.hours = Scale * RawAmount(i)

\* Signal and admission checks, in production order. Returns "ok" when the
\* evidence is admitted for the freshness and pricing stages.
TargetValidate(i) ==
    IF ~i.listing_complete THEN "unknown:incomplete-closure"
    ELSE IF i.listeners + i.rules + i.asgs > 0 THEN "nomatch:active"
    ELSE "ok"

LoadBalancerValidate(i) ==
    IF i.reserved = 0 \/ i.hours < 0 \/ i.hours > LookbackQuantity * i.reserved
        THEN "unknown:invalid-quantity"
    ELSE IF (i.reserved = 0) # (i.hours = 0) THEN "unknown:conflicting"
    ELSE IF FullyHeldForAvailability(i) THEN "nomatch:not-eligible"
    ELSE IF i.availability # 0 /\ i.availability # i.reserved THEN "unknown:conflicting"
    ELSE IF i.attached > 0 THEN "nomatch:active"
    ELSE "ok"

Validate(i) ==
    IF ~i.subject_present THEN "unknown:missing-subject"
    ELSE IF ~i.signal_present THEN "unknown:missing-signal"
    ELSE IF ~Admitted(i) THEN "nomatch:not-eligible"
    ELSE IF ~i.provenance_valid THEN "unknown:unverified"
    ELSE IF i.check = TargetID THEN TargetValidate(i)
    ELSE LoadBalancerValidate(i)

\* Pricing stage, reached only by fresh, admitted evidence.
Price(i) ==
    IF i.protection # "none" THEN "unpriced:protection"
    ELSE IF i.check = TargetID THEN "unpriced:free-resource"
    ELSE IF ~i.price_present THEN "unpriced:missing-rate"
    ELSE IF ~i.price_valid THEN "unpriced:price-mismatch"
    ELSE IF ~Exact(i) THEN "unpriced:price-rejected"
    ELSE IF RawAmount(i) = 0 THEN "unpriced:credible-zero"
    ELSE "priced"

Decide(i) ==
    IF Validate(i) # "ok" THEN Validate(i)
    ELSE IF ~i.fresh THEN "unknown:stale"
    ELSE Price(i)

Result(i) ==
    LET d == Decide(i) IN
    [decision |-> d,
     amount |-> IF d = "priced" THEN RawAmount(i) ELSE 0,
     quantity |-> IF i.check = CapacityID THEN i.hours ELSE 0,
     check |-> i.check,
     evidence |-> i.evidence]

PublicationFor(r) == IF r.decision = "priced" THEN <<[amount |-> r.amount]>> ELSE <<>>

ConsumerOutputOf(r) ==
    [assessment |-> r,
     publications |-> PublicationFor(r),
     status |-> IF r.decision = "priced" THEN "saving" ELSE "none"]

VARIABLES phase, input, other, public_result, consumer_result, history
vars == <<phase, input, other, public_result, consumer_result, history>>

Init ==
    /\ phase = "start"
    /\ input = TGBase
    /\ other = TGBase
    /\ public_result = NoResult
    /\ consumer_result = NoConsumer
    /\ history = <<>>

Evaluate ==
    /\ phase = "start"
    /\ \E i \in Inputs, j \in Inputs :
        /\ phase' = "done"
        /\ input' = i
        /\ other' = j
        /\ public_result' = Result(i)
        /\ consumer_result' = ConsumerOutputOf(Result(i))
        /\ history' = <<i, j>>

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

Done == phase = "done"

\* Decisions produced only after the freshness check.
PriceStage(d) ==
    d \in {"priced", "unpriced:free-resource", "unpriced:missing-rate",
           "unpriced:price-mismatch", "unpriced:price-rejected",
           "unpriced:protection", "unpriced:credible-zero"}

TypeOK ==
    /\ phase \in {"start", "done"}
    /\ input \in AllInputs
    /\ other \in AllInputs
    /\ public_result \in {NoResult} \cup {Result(i) : i \in AllInputs}
    /\ \A k \in DOMAIN consumer_result.publications :
        consumer_result.publications[k].amount \in Nat
    /\ Len(history) <= 2
    /\ \A k \in DOMAIN history : history[k] \in AllInputs

EvidenceTypes == Done => public_result.evidence \in EvidenceReferences

EligibilityIsolatesCheck ==
    Done => ((public_result.decision = "nomatch:not-eligible") =>
        (~Admitted(input) \/ FullyHeldForAvailability(input)))

ThresholdEitherSide ==
    Done => ((public_result.decision = "priced") <=> (public_result.amount > 0))

NotAssessedHasNoSavings ==
    Done => (public_result.decision # "priced" =>
        public_result.amount = 0 /\ consumer_result.publications = <<>>)

PricedSavingsEqualsQuote ==
    Done => (public_result.decision = "priced" =>
        /\ public_result.amount = (input.rate * input.hours) \div Scale
        /\ public_result.quantity = input.hours)

\* A floor-based amount for an inexact product would fail this equality.
PricedIsExact ==
    Done => (public_result.decision = "priced" =>
        input.rate * input.hours = Scale * public_result.amount)

ProtectionBlocksGuidance ==
    Done => (input.protection # "none" =>
        /\ public_result.decision # "priced"
        /\ consumer_result.publications = <<>>)

HistoryMatchesCalls ==
    Done => (history = <<input, other>>)

ConsumerBoundaryMatchesPublic ==
    Done => (consumer_result.assessment = public_result)

AvailableHoursBound ==
    Done => (public_result.decision = "priced" =>
        /\ public_result.quantity >= 0
        /\ public_result.quantity <= LookbackQuantity * input.reserved)

AvailabilityNeverPriced ==
    Done => (public_result.decision = "priced" => input.availability = 0)

PriceIdentityBound ==
    Done => (public_result.decision = "priced" =>
        /\ input.price_present
        /\ input.price_valid
        /\ input.check = CapacityID)

NoUnverifiedPublication ==
    Done => (consumer_result.publications # <<>> =>
        /\ input.provenance_valid
        /\ public_result.decision = "priced")

MonthlyBillingPeriod ==
    Done => (public_result.decision = "priced" =>
        /\ public_result.quantity > 0
        /\ public_result.quantity <= LookbackQuantity * input.reserved)

NoStaleSuccessfulResult ==
    Done => (PriceStage(public_result.decision) => input.fresh /\ input.provenance_valid)

TargetWitness == Done /\ public_result.check = TargetID /\ public_result.decision = "unpriced:free-resource"
CapacityWitness == Done /\ public_result.check = CapacityID /\ public_result.decision = "priced"
FailureWitness == Done /\ public_result.decision = "unknown:unverified"
FullAvailabilityWitness ==
    Done /\ public_result.decision = "nomatch:not-eligible"
        /\ Admitted(input)
        /\ FullyHeldForAvailability(input)
PartialAvailabilityWitness ==
    Done /\ public_result.decision = "unknown:conflicting"
        /\ input.check = CapacityID
        /\ input.availability # 0
        /\ input.availability # input.reserved
PriceRejectedWitness == Done /\ public_result.decision = "unpriced:price-rejected" /\ ~Exact(input)

NotReachedTarget == ~TargetWitness
NotReachedCapacity == ~CapacityWitness
NotReachedFailure == ~FailureWitness
NotReachedFullAvailability == ~FullAvailabilityWitness
NotReachedPartialAvailability == ~PartialAvailabilityWitness
NotReachedPriceRejected == ~PriceRejectedWitness

=====
