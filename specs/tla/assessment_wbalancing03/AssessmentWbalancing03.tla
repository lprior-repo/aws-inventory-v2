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

NoResult == [decision |-> "none", amount |-> 0, quantity |-> 0, check |-> "none", evidence |-> 0]
NoConsumer == [assessment |-> NoResult, publications |-> {}, status |-> "none"]

ExpectedKind(check) == IF check = TargetID THEN "target-group" ELSE "load-balancer"
ExpectedSource(check) == IF check = TargetID THEN "elbv2-tg" ELSE "elbv2-lb"
ExpectedUnit(check) == IF check = TargetID THEN "target-group-hours" ELSE "load-balancer-hours"

Base == [check |-> TargetID, subject |-> 1,
    kind |-> "target-group", source |-> "elbv2-tg", unit |-> "target-group-hours",
    provenance_valid |-> TRUE, fresh |-> TRUE, subject_present |-> TRUE,
    signal_present |-> TRUE, listeners |-> 0, rules |-> 0, asgs |-> 0, listing_complete |-> TRUE,
    reserved |-> 0, hours |-> 0, attached |-> 0,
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
    [LBBase EXCEPT !.reserved = 2, !.hours = LookbackQuantity + Scale],
    [LBBase EXCEPT !.hours = LookbackQuantity + Scale],
    [LBBase EXCEPT !.hours = -1],
    [LBBase EXCEPT !.attached = 1],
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

Eligible(i) ==
    /\ i.kind = ExpectedKind(i.check)
    /\ i.source = ExpectedSource(i.check)
    /\ i.unit = ExpectedUnit(i.check)

RawAmount(i) == (i.rate * i.hours) \div Scale

TargetDecide(i) ==
    IF ~i.listing_complete THEN "unknown:incomplete-closure"
    ELSE IF i.listeners + i.rules + i.asgs > 0 THEN "nomatch:active"
    ELSE "unpriced:free-resource"

LoadBalancerDecide(i) ==
    IF i.hours < 0 \/ i.hours > LookbackQuantity * i.reserved THEN "unknown:invalid-quantity"
    ELSE IF (i.reserved = 0) # (i.hours = 0) THEN "unknown:conflicting"
    ELSE IF i.attached > 0 THEN "nomatch:active"
    ELSE IF i.protection # "none" THEN "unpriced:protection"
    ELSE IF ~i.price_present THEN "unpriced:missing-rate"
    ELSE IF ~i.price_valid THEN "unpriced:price-mismatch"
    ELSE IF RawAmount(i) = 0 THEN "unpriced:credible-zero"
    ELSE "priced"

Decide(i) ==
    IF ~i.provenance_valid THEN "unknown:unverified"
    ELSE IF ~i.fresh THEN "unknown:stale"
    ELSE IF ~i.subject_present THEN "unknown:missing-subject"
    ELSE IF ~Eligible(i) THEN "nomatch:not-eligible"
    ELSE IF ~i.signal_present THEN "unknown:missing-signal"
    ELSE IF i.check = TargetID THEN TargetDecide(i)
    ELSE LoadBalancerDecide(i)

Result(i) ==
    LET d == Decide(i) IN
    [decision |-> d,
     amount |-> IF d = "priced" THEN RawAmount(i) ELSE 0,
     quantity |-> IF i.check = CapacityID THEN i.hours ELSE 0,
     check |-> i.check,
     evidence |-> i.evidence]

PublicationFor(r) == IF r.decision = "priced" THEN {r.amount} ELSE {}

ConsumerOutputOf(r) ==
    [assessment |-> r,
     publications |-> PublicationFor(r),
     status |-> IF r.decision = "priced" THEN "saving" ELSE "none"]

FindingKey(i) == <<i.check, i.subject>>

BatchResultOf(a, b) ==
    IF FindingKey(a) = FindingKey(b)
    THEN IF Result(a) = Result(b) THEN "collapsed" ELSE "conflict"
    ELSE "distinct"

BatchPublicationsOf(a, b, batch) ==
    CASE batch = "collapsed" -> PublicationFor(Result(a))
      [] batch = "distinct" -> PublicationFor(Result(a)) \cup PublicationFor(Result(b))
      [] OTHER -> {}

VARIABLES phase, input, other, public_result, consumer_result, history,
    batch_result, publication, batch_publication
vars == <<phase, input, other, public_result, consumer_result, history,
    batch_result, publication, batch_publication>>

Init ==
    /\ phase = "start"
    /\ input = TGBase
    /\ other = TGBase
    /\ public_result = NoResult
    /\ consumer_result = NoConsumer
    /\ history = <<>>
    /\ batch_result = "none"
    /\ publication = {}
    /\ batch_publication = {}

Evaluate ==
    /\ phase = "start"
    /\ \E i \in Inputs, j \in Inputs :
        /\ phase' = "done"
        /\ input' = i
        /\ other' = j
        /\ public_result' = Result(i)
        /\ consumer_result' = ConsumerOutputOf(Result(i))
        /\ history' = <<i, j>>
        /\ batch_result' = BatchResultOf(i, j)
        /\ publication' = PublicationFor(Result(i))
        /\ batch_publication' = BatchPublicationsOf(i, j, BatchResultOf(i, j))

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

Done == phase = "done"
IsSuccess(d) ==
    d \in {"priced", "unpriced:free-resource", "unpriced:missing-rate",
           "unpriced:protection", "unpriced:credible-zero",
           "nomatch:active", "nomatch:not-eligible"}

TypeOK ==
    /\ phase \in {"start", "done"}
    /\ input \in AllInputs
    /\ other \in AllInputs
    /\ public_result \in {NoResult} \cup {Result(i) : i \in AllInputs}
    /\ consumer_result.publications \subseteq Nat
    /\ publication \subseteq Nat
    /\ batch_publication \subseteq Nat
    /\ batch_result \in {"none", "collapsed", "conflict", "distinct"}
    /\ Len(history) <= 2
    /\ \A k \in DOMAIN history : history[k] \in AllInputs

EvidenceTypes == Done => public_result.evidence \in EvidenceReferences

EligibilityIsolatesCheck ==
    Done => ((public_result.decision = "nomatch:not-eligible") => ~Eligible(input))

ThresholdEitherSide ==
    Done => ((public_result.decision = "priced") <=> (public_result.amount > 0))

NotAssessedHasNoSavings ==
    Done => (public_result.decision # "priced" => public_result.amount = 0 /\ publication = {})

PricedSavingsEqualsQuote ==
    Done => (public_result.decision = "priced" =>
        /\ public_result.amount = (input.rate * input.hours) \div Scale
        /\ public_result.quantity = input.hours)

ProtectionBlocksGuidance ==
    Done => (input.protection # "none" =>
        /\ public_result.decision # "priced"
        /\ publication = {})

HistoryMatchesCalls ==
    Done => (history = <<input, other>>)

ConsumerBoundaryMatchesPublic ==
    Done => (consumer_result.assessment = public_result /\ consumer_result.publications = publication)

AvailableHoursBound ==
    Done => (public_result.decision = "priced" =>
        /\ public_result.quantity >= 0
        /\ public_result.quantity <= LookbackQuantity * input.reserved)

PriceIdentityBound ==
    Done => (public_result.decision = "priced" =>
        /\ input.price_present
        /\ input.price_valid
        /\ input.check = CapacityID)

NoUnverifiedPublication ==
    Done => (publication # {} =>
        /\ input.provenance_valid
        /\ public_result.decision = "priced")

MonthlyBillingPeriod ==
    Done => (public_result.decision = "priced" =>
        /\ public_result.quantity > 0
        /\ public_result.quantity <= LookbackQuantity * input.reserved)

NoDoubleCounting ==
    Done => (Cardinality(publication) <= 1 /\
        (batch_result = "collapsed" => batch_publication = publication))

BatchConflictUsesProductionFindingKey ==
    Done => (/\ (batch_result = "conflict" =>
                    FindingKey(input) = FindingKey(other) /\ Result(input) # Result(other))
             /\ (batch_result = "distinct" => FindingKey(input) # FindingKey(other)))

NoStaleSuccessfulResult ==
    Done => (IsSuccess(public_result.decision) => input.fresh /\ input.provenance_valid)

TargetWitness == Done /\ public_result.check = TargetID /\ public_result.decision = "unpriced:free-resource"
CapacityWitness == Done /\ public_result.check = CapacityID /\ public_result.decision = "priced"
FailureWitness == Done /\ public_result.decision = "unknown:unverified"

NotReachedTarget == ~TargetWitness
NotReachedCapacity == ~CapacityWitness
NotReachedFailure == ~FailureWitness

=====
