---- MODULE AssessmentAiwnetwork06 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"resolver", "hosted", "adverse", "boundary"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwnetwork06"
ConsumerID == "aws-inventory-v2-aitsavings"
ResolverID == "network.unreferenced_resolver_endpoint"
HostedZoneID == "network.unused_private_hosted_zone"
ResolverInterval == 1
Lookback == 90
NoAmount == -1

NoResult == [id |-> "", subject |-> 0, interval_ms |-> 0, source |-> "", unit |-> "",
             quantity_scaled |-> 0, dependency_scope |-> "", classification |-> "empty",
             evidence |-> FALSE, amount_minor |-> NoAmount, provenance |-> "",
             unpriced_reason |-> "", reason |-> "", remediation |-> "none"]
UnverifiedResult(input) ==
    [id |-> input.id, subject |-> input.subject, interval_ms |-> input.interval_ms,
     source |-> input.source, unit |-> input.unit,
     quantity_scaled |-> input.quantity_scaled, dependency_scope |-> input.dependency_scope,
     classification |-> "error", evidence |-> FALSE,
     amount_minor |-> NoAmount, provenance |-> "",
     unpriced_reason |-> "", reason |-> "unverified-quantity",
     remediation |-> "none"]
Price(subject, interval, source, unit, present, provenance, amount, quantity) ==
    [subject |-> subject, interval_ms |-> interval, source |-> source,
     unit |-> unit, present |-> present, provenance |-> provenance,
     amount_minor |-> amount, service |-> "route53", region |-> 3,
     resource |-> subject, quantity |-> quantity, binding |-> TRUE]

Input(id, kind, source, scope, subject, interval, lookback, quantity, signal, price) ==
    [id |-> id, kind |-> kind, source |-> source, region |-> 3,
     subject |-> subject, observed_at_ms |-> 1800, interval_ms |-> interval,
     lookback_ms |-> lookback, dependency_scope |-> scope,
     quantity_scaled |-> quantity, unit |-> "hours", signal |-> signal,
     price |-> price]

ResolverValid == Input(
    ResolverID, "resolver-endpoint", "route53-resolver", "rules-and-vpcs",
    7, ResolverInterval, 0, 1, "candidate",
    Price(7, ResolverInterval, "route53-resolver", "hours", TRUE, "aws-price-list", 42, 1))
HostedZoneValid == Input(
    HostedZoneID, "private-hosted-zone", "route53-hosted-zones", "query-logs-and-vpcs",
    8, Lookback, Lookback, 0, "candidate",
    Price(8, Lookback, "route53-hosted-zones", "hours", FALSE, "", NoAmount, 0))
MissingRequired == [ResolverValid EXCEPT !.subject = 0]
MissingInterval == [ResolverValid EXCEPT !.interval_ms = 0]
MissingScope == [ResolverValid EXCEPT !.dependency_scope = "missing"]
ZeroTimeResolver == [ResolverValid EXCEPT !.observed_at_ms = 0]
ZeroTimeHostedZone == [HostedZoneValid EXCEPT !.observed_at_ms = 0]
Active == [ResolverValid EXCEPT !.signal = "active"]
ResolverActiveMissingScope == [ResolverValid EXCEPT !.dependency_scope = "missing",
                                 !.signal = "active"]
HostedActiveMissingScope == [HostedZoneValid EXCEPT !.dependency_scope = "missing",
                             !.signal = "active"]
ShortResolverInterval == [ResolverValid EXCEPT !.interval_ms = 0]
ShortHostedZoneWindow == [HostedZoneValid EXCEPT !.interval_ms = Lookback - 1,
                          !.lookback_ms = Lookback - 1]
LongHostedZoneWindow == [HostedZoneValid EXCEPT !.interval_ms = Lookback + 1,
                         !.lookback_ms = Lookback + 1]
AboveQuantity == [ResolverValid EXCEPT !.quantity_scaled = 2,
                  !.price.amount_minor = 84, !.price.quantity = 2,
                  !.price.binding = TRUE]
Protected == [HostedZoneValid EXCEPT !.signal = "protected"]
HostedActive == [HostedZoneValid EXCEPT !.signal = "active"]
WrongUnit == [ResolverValid EXCEPT !.price.unit = "fortnights"]
LowercaseHours == [ResolverValid EXCEPT !.price.unit = "hours"]
ForgedSuccess == [ResolverValid EXCEPT !.price.provenance = "caller",
                  !.price.amount_minor = 999, !.price.binding = FALSE]

AllInputs == {ResolverValid, HostedZoneValid, MissingRequired, MissingInterval,
              MissingScope, ZeroTimeResolver, ZeroTimeHostedZone, Active,
              ResolverActiveMissingScope, HostedActiveMissingScope,
              ShortResolverInterval, ShortHostedZoneWindow, LongHostedZoneWindow,
              AboveQuantity, Protected,
              WrongUnit, LowercaseHours, ForgedSuccess}

ExpectedKind(id) == IF id = ResolverID THEN "resolver-endpoint" ELSE "private-hosted-zone"
ExpectedSource(id) == IF id = ResolverID THEN "route53-resolver" ELSE "route53-hosted-zones"
ExpectedScope(id) == IF id = ResolverID THEN "rules-and-vpcs" ELSE "query-logs-and-vpcs"

PriceConflicts(input) ==
    /\ input.price.present
    /\ \/ input.price.subject # input.subject
       \/ input.price.interval_ms # input.interval_ms
       \/ input.price.source # input.source

ConsumerPriceVerified(input) ==
    /\ input.id = ResolverID
    /\ input.price.binding
    /\ input.price.subject = input.subject
    /\ input.price.interval_ms = input.interval_ms
    /\ input.price.source = input.source
    /\ input.price.unit \in {"Hrs", "Hours", "hours"}
    /\ input.price.provenance = "aws-price-list"
    /\ input.price.amount_minor = input.quantity_scaled * 42
    /\ input.price.service = "route53"
    /\ input.price.region = input.region
    /\ input.price.resource = input.subject
    /\ input.price.quantity = input.quantity_scaled
    /\ input.price.amount_minor = input.price.quantity * 42

Classify(input) ==
    IF \/ input.subject = 0
       \/ input.region = 0
       \/ input.observed_at_ms <= 0
       THEN "unknown"
    ELSE IF input.kind # ExpectedKind(input.id)
            \/ input.source # ExpectedSource(input.id)
         THEN "no-match"
    ELSE IF input.signal = "active"
         THEN "no-match"
    ELSE IF input.dependency_scope = "missing"
         THEN "unknown"
    ELSE IF input.signal = "unknown"
         THEN "unknown"
    ELSE IF input.signal \in {"protected", "retained"}
         THEN "excluded"
    ELSE IF \/ input.dependency_scope # ExpectedScope(input.id)
       \/ input.quantity_scaled < 0
       \/ input.interval_ms = 0
         THEN "unknown"
    ELSE IF input.id = HostedZoneID
            /\ (input.interval_ms < Lookback \/ input.lookback_ms < Lookback)
         THEN "unknown"
    ELSE IF PriceConflicts(input)
         THEN "unknown"
    ELSE IF input.price.present
            /\ input.price.unit \notin {"Hrs", "Hours", "hours"}
         THEN "unknown"
    ELSE IF input.price.present
            /\ ~ConsumerPriceVerified(input)
         THEN "unknown"
    ELSE "match"

Amount(input) ==
    IF /\ input.id = ResolverID
       /\ Classify(input) = "match"
       /\ input.price.present
       /\ ConsumerPriceVerified(input)
    THEN input.price.amount_minor
    ELSE NoAmount

UnpricedReason(input) ==
    IF Classify(input) # "match" \/ Amount(input) >= 0
    THEN ""
    ELSE IF input.id = HostedZoneID
         THEN "missing-price"
    ELSE IF ~input.price.present
         THEN "missing-price"
    ELSE IF input.price.provenance = ""
         THEN "missing-provenance"
    ELSE "invalid-price"

Reason(input) ==
    IF Classify(input) = "unknown"
    THEN "invalid-or-incomplete-evidence"
    ELSE IF Classify(input) = "no-match"
         THEN IF input.signal = "active"
              THEN "active-counterexample"
              ELSE IF \/ input.kind # ExpectedKind(input.id)
                      \/ input.source # ExpectedSource(input.id)
                   THEN "eligibility-mismatch"
                   ELSE "below-threshold"
    ELSE IF Classify(input) = "excluded"
         THEN input.signal
    ELSE ""

Remediation(input) ==
    IF Classify(input) = "excluded"
    THEN "blocked"
    ELSE IF Classify(input) # "match"
         THEN "none"
    ELSE IF input.id = ResolverID
         THEN "review-dependencies-then-remove-endpoint"
         ELSE "review-dependencies-then-remove-hosted-zone"

Result(input) ==
    [id |-> input.id, subject |-> input.subject, interval_ms |-> input.interval_ms,
     source |-> input.source, unit |-> input.unit,
     quantity_scaled |-> input.quantity_scaled, dependency_scope |-> input.dependency_scope,
     classification |-> Classify(input), evidence |-> Classify(input) = "match",
     amount_minor |-> Amount(input),
     provenance |-> IF Amount(input) >= 0 THEN input.price.provenance ELSE "",
     unpriced_reason |-> UnpricedReason(input), reason |-> Reason(input),
     remediation |-> Remediation(input)]

ConsumerAvailable(input) == FALSE

ConsumerClassify(input) == "error"

ConsumerAmount(input) == NoAmount

ConsumerResult(input) == UnverifiedResult(input)

Calls ==
    CASE Scenario = "resolver" -> <<ResolverValid, ResolverValid>>
      [] Scenario = "hosted" -> <<HostedZoneValid, HostedZoneValid>>
      [] Scenario = "adverse" -> <<MissingRequired, MissingInterval, MissingScope,
                                    ZeroTimeResolver, ZeroTimeHostedZone, Active,
                                    ResolverActiveMissingScope, HostedActiveMissingScope,
                                    ResolverValid, ForgedSuccess,
                                    WrongUnit, LowercaseHours>>
      [] Scenario = "boundary" -> <<ResolverValid, ShortResolverInterval,
                                     ShortHostedZoneWindow, HostedZoneValid,
                                     LongHostedZoneWindow, Protected>>
CallLimit == Len(Calls)
ResultDomain == {NoResult}
               \cup {Result(input) : input \in AllInputs}
               \cup {UnverifiedResult(input) : input \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET public == Result(Calls[call])
           consumed == ConsumerResult(Calls[call])
       IN /\ public_result' = public
          /\ consumer_result' = consumed
          /\ history' = Append(history, public)
          /\ publication' = <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in Seq(ResultDomain)

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 => consumer_result = ConsumerResult(Calls[Len(history)]))

OnlyOwnIdAndBoundEvidence ==
    /\ \A i \in 1..Len(history) :
         /\ history[i].id = Calls[i].id
         /\ history[i].subject = Calls[i].subject
         /\ history[i].interval_ms = Calls[i].interval_ms
         /\ history[i].source = Calls[i].source
         /\ history[i].unit = Calls[i].unit
         /\ history[i].quantity_scaled = Calls[i].quantity_scaled
         /\ history[i].dependency_scope = Calls[i].dependency_scope
    /\ \A input \in AllInputs :
         /\ Classify(input) = "match" => Result(input).evidence
         /\ Classify(input) # "match" => ~Result(input).evidence

UnknownAndRejectedHaveNoSavings ==
    /\ \A input \in AllInputs :
         /\ Classify(input) # "match" => Amount(input) = NoAmount
         /\ ConsumerClassify(input) # "match" => ConsumerAmount(input) = NoAmount
         /\ ~ConsumerAvailable(input) => ConsumerResult(input) = UnverifiedResult(input)
    /\ \A input \in {MissingRequired, MissingInterval, MissingScope,
                     ZeroTimeResolver, ZeroTimeHostedZone} :
         /\ Classify(input) = "unknown"
         /\ Amount(input) = NoAmount
         /\ ConsumerClassify(input) = "error"
         /\ ConsumerAmount(input) = NoAmount
         /\ Result(input).unpriced_reason = ""
         /\ ConsumerResult(input) = UnverifiedResult(input)
    /\ public_result.classification # "match" =>
         /\ public_result.amount_minor = NoAmount
         /\ publication = <<>>
    /\ consumer_result.classification # "match" =>
         /\ consumer_result.amount_minor = NoAmount
         /\ publication = <<>>

MissingObservationsRejected ==
    /\ Classify(MissingRequired) = "unknown"
    /\ Classify(MissingInterval) = "unknown"
    /\ Classify(MissingScope) = "unknown"
    /\ Classify(ZeroTimeResolver) = "unknown"
    /\ Classify(ZeroTimeHostedZone) = "unknown"
    /\ Amount(MissingRequired) = NoAmount
    /\ Amount(MissingInterval) = NoAmount
    /\ Amount(MissingScope) = NoAmount
    /\ Amount(ZeroTimeResolver) = NoAmount
    /\ Amount(ZeroTimeHostedZone) = NoAmount
    /\ ConsumerClassify(MissingRequired) = "error"
    /\ ConsumerClassify(MissingInterval) = "error"
    /\ ConsumerClassify(MissingScope) = "error"
    /\ ConsumerClassify(ZeroTimeResolver) = "error"
    /\ ConsumerClassify(ZeroTimeHostedZone) = "error"
    /\ ConsumerAmount(MissingRequired) = NoAmount
    /\ ConsumerAmount(MissingInterval) = NoAmount
    /\ ConsumerAmount(MissingScope) = NoAmount
    /\ ConsumerAmount(ZeroTimeResolver) = NoAmount
    /\ ConsumerAmount(ZeroTimeHostedZone) = NoAmount

WrongUnitRejected ==
    /\ Classify(WrongUnit) = "unknown"
    /\ Amount(WrongUnit) = NoAmount
    /\ ~Result(WrongUnit).evidence
    /\ ConsumerClassify(WrongUnit) = "error"
    /\ ConsumerAmount(WrongUnit) = NoAmount
    /\ ConsumerResult(WrongUnit) = UnverifiedResult(WrongUnit)

LowercaseHoursAccepted ==
    /\ Classify(LowercaseHours) = "match"
    /\ Amount(LowercaseHours) = 42
    /\ ConsumerClassify(LowercaseHours) = "error"
    /\ ConsumerAmount(LowercaseHours) = NoAmount
    /\ ConsumerResult(LowercaseHours) = UnverifiedResult(LowercaseHours)

UnpricedConsumptionRejected ==
    /\ Classify(HostedZoneValid) = "match"
    /\ Result(HostedZoneValid).unpriced_reason = "missing-price"
    /\ Amount(HostedZoneValid) = NoAmount
    /\ ConsumerClassify(HostedZoneValid) = "error"
    /\ ConsumerAmount(HostedZoneValid) = NoAmount
    /\ ConsumerResult(HostedZoneValid) = UnverifiedResult(HostedZoneValid)

ConsumerBoundaryConsistent ==
    /\ \A input \in AllInputs :
         /\ ~ConsumerAvailable(input)
         /\ ConsumerResult(input) = UnverifiedResult(input)
    /\ \A input \in AllInputs :
         /\ ConsumerClassify(input) = "error"
         /\ ConsumerAmount(input) = NoAmount

ConsumerBoundaryMatchesPublic ==
    /\ (Len(history) = 0 => consumer_result = NoResult)
    /\ (Len(history) > 0 => consumer_result = ConsumerResult(Calls[Len(history)]))
    /\ publication = <<>>

ActiveOverridesMissingScope ==
    /\ Classify(ResolverActiveMissingScope) = "no-match"
    /\ Reason(ResolverActiveMissingScope) = "active-counterexample"
    /\ Amount(ResolverActiveMissingScope) = NoAmount
    /\ ConsumerClassify(ResolverActiveMissingScope) = "error"
    /\ ConsumerAmount(ResolverActiveMissingScope) = NoAmount
    /\ Classify(HostedActiveMissingScope) = "no-match"
    /\ Reason(HostedActiveMissingScope) = "active-counterexample"
    /\ Amount(HostedActiveMissingScope) = NoAmount
    /\ ConsumerClassify(HostedActiveMissingScope) = "error"
    /\ ConsumerAmount(HostedActiveMissingScope) = NoAmount

NoUnverifiedOrDuplicatePublication ==
    /\ Len(publication) <= 1
    /\ publication = <<>>

WindowAndProtectionBoundaries ==
    /\ Classify(ResolverValid) = "match"
    /\ Amount(ResolverValid) = 42
    /\ ConsumerAmount(ResolverValid) = NoAmount
    /\ Classify(ShortResolverInterval) = "unknown"
    /\ Amount(ShortResolverInterval) = NoAmount
    /\ Classify(ShortHostedZoneWindow) = "unknown"
    /\ Amount(ShortHostedZoneWindow) = NoAmount
    /\ Classify(HostedZoneValid) = "match"
    /\ Result(HostedZoneValid).evidence
    /\ Amount(HostedZoneValid) = NoAmount
    /\ Classify(LongHostedZoneWindow) = "match"
    /\ Result(LongHostedZoneWindow).evidence
    /\ Amount(LongHostedZoneWindow) = NoAmount
    /\ Classify(AboveQuantity) = "match"
    /\ Amount(AboveQuantity) = 84
    /\ ConsumerAmount(AboveQuantity) = NoAmount
    /\ Classify(Protected) = "excluded"
    /\ Remediation(Protected) = "blocked"
    /\ Amount(Protected) = NoAmount
    /\ ConsumerAmount(Protected) = NoAmount

UnpricedAndRecovered ==
    Scenario = "adverse" =>
        /\ (Len(history) < 9 \/ history[9].classification = "match")
        /\ (Len(history) < 9 \/ history[9].amount_minor = 42)
        /\ (Len(history) < 10 \/ history[10].classification = "unknown")
        /\ (Len(history) < 10 \/ history[10].amount_minor = NoAmount)
        /\ (Len(history) < 12 \/ history[12].classification = "match")
        /\ (Len(history) < 12 \/ history[12].amount_minor = 42)
        /\ publication = <<>>

ResolverWitness ==
    /\ Scenario = "resolver"
    /\ phase = "done"
    /\ ~ConsumerAvailable(ResolverValid)
    /\ ConsumerResult(ResolverValid) = UnverifiedResult(ResolverValid)
    /\ ConsumerClassify(ResolverValid) = "error"
    /\ ConsumerAmount(ResolverValid) = NoAmount
    /\ consumer_result = UnverifiedResult(ResolverValid)
    /\ Len(history) = 2
    /\ history[1] = Result(ResolverValid)
    /\ history[2] = Result(ResolverValid)
    /\ public_result.id = ResolverID
    /\ public_result.classification = "match"
    /\ public_result.evidence
    /\ public_result.amount_minor = 42
    /\ public_result.provenance = "aws-price-list"
    /\ consumer_result = UnverifiedResult(ResolverValid)
    /\ consumer_result.id = ResolverID
    /\ consumer_result.classification = "error"
    /\ consumer_result.amount_minor = NoAmount
    /\ publication = <<>>

HostedZoneWitness ==
    /\ Scenario = "hosted"
    /\ phase = "done"
    /\ ~ConsumerAvailable(HostedZoneValid)
    /\ ConsumerResult(HostedZoneValid) = UnverifiedResult(HostedZoneValid)
    /\ ConsumerClassify(HostedZoneValid) = "error"
    /\ ConsumerAmount(HostedZoneValid) = NoAmount
    /\ consumer_result = UnverifiedResult(HostedZoneValid)
    /\ Len(history) = 2
    /\ history[1].id = HostedZoneID
    /\ history[1].classification = "match"
    /\ history[1].evidence
    /\ history[1].amount_minor = NoAmount
    /\ history[1].unpriced_reason = "missing-price"
    /\ history[2].id = HostedZoneID
    /\ history[2].classification = "match"
    /\ history[2].evidence
    /\ history[2].amount_minor = NoAmount
    /\ history[2].unpriced_reason = "missing-price"
    /\ public_result = history[2]
    /\ consumer_result = UnverifiedResult(HostedZoneValid)
    /\ consumer_result.id = HostedZoneID
    /\ consumer_result.classification = "error"
    /\ consumer_result.amount_minor = NoAmount
    /\ publication = <<>>

AdverseWitness ==
    /\ Scenario = "adverse"
    /\ phase = "done"
    /\ Len(history) = 12
    /\ \A i \in 1..3 :
         /\ history[i].classification = "unknown"
         /\ history[i].amount_minor = NoAmount
         /\ history[i].unpriced_reason = ""
    /\ history[1].reason = "invalid-or-incomplete-evidence"
    /\ history[2].reason = "invalid-or-incomplete-evidence"
    /\ history[3].reason = "invalid-or-incomplete-evidence"
    /\ history[4].classification = "unknown"
    /\ history[4].amount_minor = NoAmount
    /\ history[5].classification = "unknown"
    /\ history[5].amount_minor = NoAmount
    /\ history[6].classification = "no-match"
    /\ history[6].reason = "active-counterexample"
    /\ history[6].amount_minor = NoAmount
    /\ history[7].classification = "no-match"
    /\ history[7].reason = "active-counterexample"
    /\ history[7].amount_minor = NoAmount
    /\ history[8].classification = "no-match"
    /\ history[8].reason = "active-counterexample"
    /\ history[8].amount_minor = NoAmount
    /\ history[9].classification = "match"
    /\ history[9].amount_minor = 42
    /\ history[10].classification = "unknown"
    /\ history[10].amount_minor = NoAmount
    /\ ~history[10].evidence
    /\ history[11].classification = "unknown"
    /\ history[11].amount_minor = NoAmount
    /\ history[12].classification = "match"
    /\ history[12].amount_minor = 42
    /\ history[12].evidence
    /\ public_result = history[12]
    /\ consumer_result = UnverifiedResult(LowercaseHours)
    /\ consumer_result.id = ResolverID
    /\ consumer_result.classification = "error"
    /\ consumer_result.amount_minor = NoAmount
    /\ publication = <<>>

BoundaryWitness ==
    /\ Scenario = "boundary"
    /\ phase = "done"
    /\ Len(history) = 6
    /\ history[1].classification = "match"
    /\ history[1].quantity_scaled = 1
    /\ history[2].classification = "unknown"
    /\ history[2].reason = "invalid-or-incomplete-evidence"
    /\ history[3].classification = "unknown"
    /\ history[3].amount_minor = NoAmount
    /\ ~history[3].evidence
    /\ history[4].classification = "match"
    /\ history[4].evidence
    /\ history[4].amount_minor = NoAmount
    /\ history[5].classification = "match"
    /\ history[5].evidence
    /\ history[5].amount_minor = NoAmount
    /\ history[6].classification = "excluded"
    /\ history[6].remediation = "blocked"
    /\ public_result = history[6]
    /\ consumer_result = UnverifiedResult(Protected)
    /\ consumer_result.id = HostedZoneID
    /\ consumer_result.classification = "error"
    /\ consumer_result.amount_minor = NoAmount
    /\ publication = <<>>

NotReachedResolver == ~ResolverWitness
NotReachedHostedZone == ~HostedZoneWitness
NotReachedAdverse == ~AdverseWitness
NotReachedBoundary == Scenario = "boundary" => phase = "ready"

ResolverWitnessAtDone == (phase = "done") => ResolverWitness
HostedZoneWitnessAtDone == (phase = "done") => HostedZoneWitness
AdverseWitnessAtDone == (phase = "done") => AdverseWitness
BoundaryWitnessAtDone == (phase = "done") => BoundaryWitness
====
