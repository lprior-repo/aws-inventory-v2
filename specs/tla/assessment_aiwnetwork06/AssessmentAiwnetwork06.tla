---- MODULE AssessmentAiwnetwork06 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"resolver", "hosted", "adverse", "boundary"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwnetwork06"
ConsumerID == "aws-inventory-v2-aitsavings"
ResolverID == "aiwnetwork06.unreferenced_resolver_endpoint"
HostedZoneID == "aiwnetwork06.unused_private_hosted_zone"
Threshold == 1
Lookback == 30
NoAmount == -1

Price(subject, interval, source, present, provenance, amount) ==
    [subject |-> subject, interval_ms |-> interval, source |-> source,
     unit |-> "hours", present |-> present, provenance |-> provenance,
     amount_minor |-> amount, service |-> "route53", region |-> 3,
     resource |-> subject, quantity |-> Threshold]

Input(id, kind, source, scope, subject, interval, lookback, quantity, signal, price) ==
    [id |-> id, kind |-> kind, source |-> source, region |-> 3,
     subject |-> subject, observed_at_ms |-> 1800, interval_ms |-> interval,
     lookback_ms |-> lookback, dependency_scope |-> scope,
     quantity_scaled |-> quantity, unit |-> "hours", signal |-> signal,
     price |-> price]

ResolverValid == Input(
    ResolverID, "resolver-endpoint", "route53-resolver", "rules-and-vpcs",
    7, Lookback, Lookback, Threshold, "candidate",
    Price(7, Lookback, "route53-resolver", TRUE, "aws-price-list", 42))
HostedZoneValid == Input(
    HostedZoneID, "private-hosted-zone", "route53-hosted-zones", "query-logs-and-vpcs",
    8, Lookback, Lookback, Threshold, "candidate",
    Price(8, Lookback, "route53-hosted-zones", FALSE, "", NoAmount))
MissingRequired == [ResolverValid EXCEPT !.subject = 0]
MissingInterval == [ResolverValid EXCEPT !.interval_ms = 0]
MissingScope == [ResolverValid EXCEPT !.dependency_scope = "missing"]
Active == [ResolverValid EXCEPT !.signal = "active"]
BelowThreshold == [ResolverValid EXCEPT !.quantity_scaled = 0]
AboveThreshold == [ResolverValid EXCEPT !.quantity_scaled = Threshold + 1,
                   !.price.amount_minor = 84, !.price.quantity = Threshold + 1]
Protected == [HostedZoneValid EXCEPT !.signal = "protected"]
HostedActive == [HostedZoneValid EXCEPT !.signal = "active",
                 !.price.present = TRUE, !.price.provenance = "aws-price-list",
                 !.price.amount_minor = 42]
HostedPriced == [HostedZoneValid EXCEPT !.price.present = TRUE,
                 !.price.provenance = "aws-price-list", !.price.amount_minor = 42]
WrongUnit == [ResolverValid EXCEPT !.price.unit = "fortnights"]
LowercaseHours == [ResolverValid EXCEPT !.price.unit = "hours"]
ForgedSuccess == [ResolverValid EXCEPT !.price.provenance = "caller",
                  !.price.amount_minor = 999]

AllInputs == {ResolverValid, HostedZoneValid, MissingRequired, MissingInterval,
              MissingScope, Active, BelowThreshold, AboveThreshold, Protected,
              HostedActive, HostedPriced, WrongUnit, LowercaseHours, ForgedSuccess}

ExpectedKind(id) == IF id = ResolverID THEN "resolver-endpoint" ELSE "private-hosted-zone"
ExpectedSource(id) == IF id = ResolverID THEN "route53-resolver" ELSE "route53-hosted-zones"
ExpectedScope(id) == IF id = ResolverID THEN "rules-and-vpcs" ELSE "query-logs-and-vpcs"

PriceConflicts(input) ==
    /\ input.price.present
    /\ \/ input.price.subject # input.subject
       \/ input.price.interval_ms # input.interval_ms
       \/ input.price.source # input.source
       \/ input.price.unit \notin {"Hrs", "Hours", "hours"}

Classify(input) ==
    IF \/ input.subject = 0
       \/ input.region = 0
       \/ input.observed_at_ms = 0
       \/ input.interval_ms <= 0
       \/ input.lookback_ms <= 0
       \/ input.dependency_scope = "missing"
       THEN "unknown"
    ELSE IF \/ input.kind # ExpectedKind(input.id)
            \/ input.source # ExpectedSource(input.id)
         THEN "no-match"
    ELSE IF input.signal = "active"
         THEN "no-match"
    ELSE IF input.signal = "unknown"
         THEN "unknown"
    ELSE IF input.signal \in {"protected", "retained"}
         THEN "excluded"
    ELSE IF \/ input.dependency_scope # ExpectedScope(input.id)
            \/ input.quantity_scaled < 0
         THEN "unknown"
    ELSE IF \/ input.quantity_scaled < Threshold
            \/ input.interval_ms < Lookback
            \/ input.lookback_ms < Lookback
         THEN "no-match"
    ELSE IF PriceConflicts(input)
         THEN "unknown"
    ELSE "match"

Amount(input) ==
    IF /\ Classify(input) = "match"
       /\ input.price.present
       /\ ~PriceConflicts(input)
       /\ input.price.provenance # ""
       /\ input.price.amount_minor >= 0
    THEN input.price.amount_minor
    ELSE NoAmount

UnpricedReason(input) ==
    IF Classify(input) # "match" \/ Amount(input) >= 0
    THEN ""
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

ConsumerPriceVerified(input) ==
    /\ input.price.present
    /\ input.price.provenance = "aws-price-list"
    /\ input.price.subject = input.subject
    /\ input.price.resource = input.subject
    /\ input.price.interval_ms = input.interval_ms
    /\ input.price.source = input.source
    /\ input.price.unit = input.unit
    /\ input.price.service = "route53"
    /\ input.price.region = input.region
    /\ input.price.quantity = input.quantity_scaled
    /\ input.price.amount_minor = input.quantity_scaled * 42

ConsumerClassify(input) ==
    IF /\ Classify(input) = "match"
       /\ input.price.present
       /\ ~ConsumerPriceVerified(input)
    THEN "unknown"
    ELSE Classify(input)

ConsumerAmount(input) ==
    IF /\ ConsumerClassify(input) = "match"
       /\ ConsumerPriceVerified(input)
    THEN input.price.amount_minor
    ELSE NoAmount

ConsumerResult(input) ==
    [id |-> input.id, subject |-> input.subject, interval_ms |-> input.interval_ms,
     source |-> input.source, unit |-> input.unit,
     quantity_scaled |-> input.quantity_scaled, dependency_scope |-> input.dependency_scope,
     classification |-> ConsumerClassify(input), evidence |-> ConsumerClassify(input) = "match",
     amount_minor |-> ConsumerAmount(input),
     provenance |-> IF ConsumerAmount(input) >= 0 THEN "aws-price-list" ELSE "",
     unpriced_reason |-> IF ConsumerClassify(input) # "match" \/ ConsumerAmount(input) >= 0
                         THEN ""
                         ELSE IF ~input.price.present THEN "missing-price" ELSE "invalid-price",
     reason |-> IF ConsumerClassify(input) # Classify(input)
                THEN "unverified-price" ELSE Reason(input),
     remediation |-> IF ConsumerClassify(input) # Classify(input)
                     THEN "none" ELSE Remediation(input)]

NoResult == [id |-> "", subject |-> 0, interval_ms |-> 0, source |-> "", unit |-> "",
             quantity_scaled |-> 0, dependency_scope |-> "", classification |-> "empty",
             evidence |-> FALSE, amount_minor |-> NoAmount, provenance |-> "",
             unpriced_reason |-> "", reason |-> "", remediation |-> "none"]

Calls ==
    CASE Scenario = "resolver" -> <<ResolverValid, ResolverValid, WrongUnit, LowercaseHours>>
      [] Scenario = "hosted" -> <<HostedZoneValid, HostedPriced>>
      [] Scenario = "adverse" -> <<MissingRequired, MissingInterval, MissingScope,
                                    Active, ResolverValid, HostedActive, HostedPriced,
                                    ForgedSuccess, WrongUnit, LowercaseHours>>
      [] Scenario = "boundary" -> <<ResolverValid, BelowThreshold, AboveThreshold, Protected>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}
                \cup {ConsumerResult(input) : input \in AllInputs}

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
          /\ publication' = IF consumed.amount_minor >= 0 THEN <<consumed>> ELSE <<>>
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
    /\ \A input \in {MissingRequired, MissingInterval, MissingScope} :
         /\ Classify(input) = "unknown"
         /\ Amount(input) = NoAmount
         /\ ConsumerClassify(input) = "unknown"
         /\ ConsumerAmount(input) = NoAmount
         /\ Result(input).unpriced_reason = ""
         /\ ConsumerResult(input).unpriced_reason = ""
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
    /\ Amount(MissingRequired) = NoAmount
    /\ Amount(MissingInterval) = NoAmount
    /\ Amount(MissingScope) = NoAmount
    /\ ConsumerClassify(MissingRequired) = "unknown"
    /\ ConsumerClassify(MissingInterval) = "unknown"
    /\ ConsumerClassify(MissingScope) = "unknown"
    /\ ConsumerAmount(MissingRequired) = NoAmount
    /\ ConsumerAmount(MissingInterval) = NoAmount
    /\ ConsumerAmount(MissingScope) = NoAmount

WrongUnitRejected ==
    /\ Classify(WrongUnit) = "unknown"
    /\ PriceConflicts(WrongUnit)
    /\ Amount(WrongUnit) = NoAmount
    /\ ~Result(WrongUnit).evidence
    /\ ConsumerClassify(WrongUnit) = "unknown"
    /\ ConsumerAmount(WrongUnit) = NoAmount
    /\ ~ConsumerResult(WrongUnit).evidence

LowercaseHoursAccepted ==
    /\ Classify(LowercaseHours) = "match"
    /\ Amount(LowercaseHours) = 42
    /\ ConsumerClassify(LowercaseHours) = "match"
    /\ ConsumerAmount(LowercaseHours) = 42

UnpricedAndRecovered ==
    /\ Classify(HostedZoneValid) = "match"
    /\ Result(HostedZoneValid).unpriced_reason = "missing-price"
    /\ Amount(HostedZoneValid) = NoAmount
    /\ ConsumerClassify(HostedZoneValid) = "match"
    /\ ConsumerResult(HostedZoneValid).unpriced_reason = "missing-price"
    /\ ConsumerAmount(HostedZoneValid) = NoAmount
    /\ Classify(HostedPriced) = "match"
    /\ Result(HostedPriced).unpriced_reason = ""
    /\ Amount(HostedPriced) = 42
    /\ ConsumerClassify(HostedPriced) = "match"
    /\ ConsumerAmount(HostedPriced) = 42

ConsumerBoundaryMatchesPublic ==
    /\ ConsumerResult(ResolverValid).amount_minor = 42
    /\ ConsumerResult(HostedPriced).amount_minor = 42
    /\ ConsumerResult(ForgedSuccess).classification = "unknown"
    /\ ConsumerResult(ForgedSuccess).amount_minor = NoAmount
    /\ ConsumerResult(ForgedSuccess).provenance = ""

NoUnverifiedOrDuplicatePublication ==
    /\ Len(publication) <= 1
    /\ (Len(publication) = 1 <=> consumer_result.amount_minor >= 0)
    /\ (Len(publication) = 1 =>
         /\ publication[1] = consumer_result
         /\ consumer_result.classification = "match"
         /\ consumer_result.evidence
         /\ consumer_result.provenance = "aws-price-list")

ThresholdAndProtectionBoundaries ==
    /\ Classify(ResolverValid) = "match"
    /\ Amount(ResolverValid) = 42
    /\ Classify(BelowThreshold) = "no-match"
    /\ Amount(BelowThreshold) = NoAmount
    /\ Classify(AboveThreshold) = "match"
    /\ Amount(AboveThreshold) = 84
    /\ Classify(Protected) = "excluded"
    /\ Remediation(Protected) = "blocked"
    /\ Amount(Protected) = NoAmount

ResolverWitness ==
    /\ Scenario = "resolver"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1] = Result(ResolverValid)
    /\ history[2] = Result(ResolverValid)
    /\ public_result.id = ResolverID
    /\ public_result.classification = "match"
    /\ public_result.evidence
    /\ public_result.amount_minor = 42
    /\ public_result.provenance = "aws-price-list"
    /\ consumer_result = public_result
    /\ publication = <<public_result>>

HostedZoneWitness ==
    /\ Scenario = "hosted"
    /\ phase = "done"
    /\ Len(history) = 2
    /\ history[1].id = HostedZoneID
    /\ history[1].classification = "match"
    /\ history[1].evidence
    /\ history[1].amount_minor = NoAmount
    /\ history[1].unpriced_reason = "missing-price"
    /\ history[2].id = HostedZoneID
    /\ history[2].classification = "match"
    /\ history[2].evidence
    /\ history[2].amount_minor = 42
    /\ history[2].unpriced_reason = ""
    /\ public_result = history[2]
    /\ consumer_result = public_result
    /\ publication = <<public_result>>

AdverseWitness ==
    /\ Scenario = "adverse"
    /\ phase = "done"
    /\ Len(history) = 10
    /\ \A i \in 1..3 :
         /\ history[i].classification = "unknown"
         /\ history[i].amount_minor = NoAmount
         /\ history[i].unpriced_reason = ""
    /\ history[1].reason = "invalid-or-incomplete-evidence"
    /\ history[2].reason = "invalid-or-incomplete-evidence"
    /\ history[3].reason = "invalid-or-incomplete-evidence"
    /\ history[4].classification = "no-match"
    /\ history[4].reason = "active-counterexample"
    /\ history[4].amount_minor = NoAmount
    /\ history[5].classification = "match"
    /\ history[5].amount_minor = 42
    /\ history[6].classification = "no-match"
    /\ history[6].amount_minor = NoAmount
    /\ history[7].classification = "match"
    /\ history[7].amount_minor = 42
    /\ history[8].classification = "match"
    /\ history[8].amount_minor = 999
    /\ history[9].classification = "unknown"
    /\ history[9].amount_minor = NoAmount
    /\ ~history[9].evidence
    /\ history[10].classification = "match"
    /\ history[10].amount_minor = 42
    /\ history[10].evidence
    /\ public_result = history[10]
    /\ consumer_result.classification = "match"
    /\ consumer_result.amount_minor = 42
    /\ publication = <<public_result>>

BoundaryWitness ==
    /\ Scenario = "boundary"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1].classification = "match"
    /\ history[1].quantity_scaled = Threshold
    /\ history[2].classification = "no-match"
    /\ history[2].reason = "below-threshold"
    /\ history[3].classification = "match"
    /\ history[3].quantity_scaled = Threshold + 1
    /\ history[3].amount_minor = 84
    /\ history[4].classification = "excluded"
    /\ history[4].remediation = "blocked"
    /\ public_result = history[4]
    /\ publication = <<>>

NotReachedResolver == ~ResolverWitness
NotReachedHostedZone == ~HostedZoneWitness
NotReachedAdverse == ~AdverseWitness
NotReachedBoundary == ~BoundaryWitness
====
