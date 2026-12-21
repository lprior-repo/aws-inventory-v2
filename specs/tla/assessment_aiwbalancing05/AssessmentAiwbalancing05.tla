---- MODULE AssessmentAiwbalancing05 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

ListenerID == "unreferenced-shared-listener"
DuplicateID == "duplicate-overlapping-lb-footprint"
Checks == {ListenerID, DuplicateID}
Lookback == 604800000
\* TLC's integer range is smaller than the Rust fixed-point scale; 100 keeps
\* the same exact-division and amount-binding obligations in the finite model.
MoneyScale == 100
NoEffectiveEnd == 99999999
NoAmount == -1

Core(id) ==
    IF id = ListenerID
    THEN [kind |-> "listener", source |-> "describe-listeners",
          dependency_source |-> "describe-rules", unit |-> "listener-references",
          state |-> "shared", threshold |-> 0, at_least |-> FALSE,
          lookback |-> Lookback, price_unit |-> "listener-hours"]
    ELSE [kind |-> "load-balancer", source |-> "describe-load-balancers",
          dependency_source |-> "describe-listeners", unit |-> "overlapping-load-balancers",
          state |-> "overlapping", threshold |-> 1, at_least |-> TRUE,
          lookback |-> Lookback, price_unit |-> "load-balancer-hours"]

\* Optional records use tagged records so TLC never compares a record with a string.
Missing == [kind |-> "missing"]
None == [kind |-> "none"]
Conflicted == [kind |-> "conflicted"]
\* Exact integer milliseconds for 2026-12-19T00:00:00Z; adding seven days
\* yields 2026-12-26T00:00:00Z. IntervalDates accepts no other endpoints.
IntervalStart == 1797638400000
IntervalEnd == IntervalStart + 604800000
Interval == [kind |-> "interval", start |-> IntervalStart, end |-> IntervalEnd,
             complete |-> TRUE, date |-> 20261219]
IntervalDates(interval) ==
    IF interval.start = IntervalStart /\ interval.end = IntervalEnd
    THEN [start |-> 20261219, end |-> 20261226]
    ELSE [start |-> 0, end |-> 0]
Provenance == [kind |-> "provenance", evidence_id |-> 41, scope_digest |-> 42,
               observation_digest |-> 43]
RateProvenanceFor(id) ==
    LET core == Core(id)
    IN [kind |-> "rate-provenance", source_sha256 |-> 7,
        product |-> core.price_unit, region |-> "us-east-1", verification |-> "verified",
        rate |-> 25, quantity |-> MoneyScale, currency |-> "USD",
        rate_date |-> Interval.date, interval |-> Interval,
        effective_start |-> 20260101, effective_end |-> NoEffectiveEnd]

Obs(id, subject) ==
    LET core == Core(id)
    IN [id |-> id, subject |-> subject, region |-> "us-east-1", kind |-> core.kind,
        source |-> core.source, dependency_source |-> core.dependency_source,
        provenance |-> Provenance, interval |-> Interval, scope |-> "complete",
        signal |-> [kind |-> "signal", unit |-> core.unit, state |-> core.state,
                    count |-> core.threshold, quantity |-> MoneyScale, active |-> FALSE],
        protection |-> "none"]

PriceFor(id, subject) ==
    LET core == Core(id)
    IN [kind |-> "price", id |-> id, subject |-> subject, interval |-> Interval,
        unit |-> core.price_unit, source |-> "aws-price-list",
        rate_provenance |-> RateProvenanceFor(id),
        quantity |-> MoneyScale, rate |-> 25, amount |-> 25]

InputFor(id, subject) == [observation |-> Obs(id, subject), price |-> PriceFor(id, subject)]
WithCount(input, count) == [input EXCEPT !.observation.signal.count = count]

ListenerInput == InputFor(ListenerID, 7)
ListenerWest == [ListenerInput EXCEPT
    !.observation.region = "eu-west-1",
    !.price.rate_provenance.region = "eu-west-1"]
DuplicateWest == [InputFor(DuplicateID, 8) EXCEPT
    !.observation.region = "eu-west-1",
    !.price.rate_provenance.region = "eu-west-1"]
ListenerNear == WithCount(ListenerInput, 1)
DuplicateInput == InputFor(DuplicateID, 8)
DuplicateBelow == WithCount(DuplicateInput, 0)
DuplicateExact == DuplicateInput
DuplicateAbove == WithCount(InputFor(DuplicateID, 9), 2)
DuplicateMissingInterval == [DuplicateInput EXCEPT !.observation.interval = Missing]
DuplicateMissingDependency == [DuplicateInput EXCEPT !.observation.dependency_source = "missing"]
DuplicatePartialScope == [DuplicateInput EXCEPT !.observation.scope = "partial"]
ListenerActive == [ListenerInput EXCEPT !.observation.signal.active = TRUE]
DuplicateActive == [DuplicateInput EXCEPT !.observation.signal.active = TRUE]
ListenerMissingPrice == [ListenerInput EXCEPT !.price = Missing]
ListenerZero == [ListenerInput EXCEPT !.observation.signal.quantity = 0,
                                  !.price.quantity = 0, !.price.amount = 0,
                                  !.price.rate_provenance.quantity = 0]
ListenerForgedRate == [ListenerInput EXCEPT !.price.rate = 26, !.price.amount = 26]
ListenerStaleRate == [ListenerInput EXCEPT
    !.price.rate_provenance.effective_end = 20261219]
ListenerMislabeledInterval == [ListenerInput EXCEPT
    !.observation.interval.date = 20261220,
    !.price.interval.date = 20261220,
    !.price.rate_provenance.interval.date = 20261220]
DuplicateMislabeledInterval == [DuplicateInput EXCEPT
    !.observation.interval.date = 20261220,
    !.price.interval.date = 20261220,
    !.price.rate_provenance.interval.date = 20261220]
DuplicateExpiresBeforeEnd == [DuplicateInput EXCEPT
    !.price.rate_provenance.effective_end = 20261220]
DuplicateRecovered == DuplicateInput
ListenerUnverifiedRate == [ListenerInput EXCEPT
    !.price.rate_provenance.verification = "unverified"]
ListenerRecovered == ListenerInput
ListenerProtected == [ListenerInput EXCEPT !.observation.protection = "protected"]
ListenerRetained == [ListenerInput EXCEPT !.observation.protection = "retention"]
ListenerWrongPriceId == [ListenerInput EXCEPT !.price.id = DuplicateID]
ConflictA == InputFor(ListenerID, 10)
ConflictB == WithCount(ConflictA, 1)

ObservationFault(o) ==
    LET core == Core(o.id)
    IN IF o.source = "missing" THEN "missing-source"
       ELSE IF o.dependency_source = "missing" THEN "missing-dependency-source"
       ELSE IF o.provenance.kind = "missing" THEN "missing-provenance"
       ELSE IF o.interval.kind = "missing" THEN "missing-interval"
       ELSE IF ~o.interval.complete THEN "incomplete-interval"
       ELSE IF o.interval.start < 0 \/ o.interval.end <= o.interval.start THEN "invalid-interval"
       ELSE IF o.interval.end - o.interval.start < core.lookback THEN "insufficient-lookback"
       ELSE IF o.scope # "complete" THEN "incomplete-scope"
       ELSE IF o.signal.kind = "missing" THEN "missing-signal"
       ELSE IF o.signal.count < 0 THEN "invalid-signal"
       ELSE IF o.signal.quantity < 0 THEN "invalid-signal"
       ELSE "none"

ThresholdMet(o) ==
    LET core == Core(o.id)
    IN IF core.at_least
       THEN o.signal.count >= core.threshold
       ELSE o.signal.count = core.threshold

Eligible(o) ==
    LET core == Core(o.id)
    IN IF o.signal.kind = "missing" THEN FALSE
       ELSE o.kind = core.kind
            /\ o.source = core.source
            /\ o.dependency_source = core.dependency_source
            /\ o.signal.unit = core.unit
            /\ o.signal.state = core.state
            /\ ~o.signal.active
            /\ ThresholdMet(o)

RateExpired(rp, interval_end_date) ==
    rp.effective_start > rp.rate_date \/ rp.effective_end <= interval_end_date

PriceFault(o, p) ==
    LET core == Core(o.id)
    IN IF p.kind = "missing" THEN "missing-price"
       ELSE IF p.subject # o.subject THEN "subject-mismatch"
       ELSE IF p.id # o.id THEN "check-mismatch"
       ELSE IF p.interval # o.interval THEN "interval-mismatch"
       ELSE IF p.unit # core.price_unit THEN "unit-mismatch"
       ELSE IF p.source # "aws-price-list" THEN "unknown-source"
       ELSE IF p.quantity < 0 \/ p.rate < 0 THEN "invalid-quantity"
       ELSE IF p.amount < 0 THEN "invalid-amount"
       ELSE IF p.rate_provenance.kind = "missing" THEN "missing-provenance"
       ELSE IF p.rate_provenance.verification # "verified" THEN "unverified-rate"
       ELSE IF p.rate_provenance.source_sha256 = 0 THEN "missing-provenance"
       ELSE IF p.rate_provenance.product # p.unit \/
             p.rate_provenance.product # core.price_unit THEN "product-mismatch"
       ELSE IF p.rate_provenance.region # o.region THEN "region-mismatch"
       ELSE IF p.rate_provenance.currency # "USD" THEN "currency-mismatch"
       ELSE IF p.rate_provenance.interval # p.interval THEN "interval-mismatch"
       ELSE IF IntervalDates(p.interval).start # p.interval.date THEN "interval-mismatch"
       ELSE IF p.rate_provenance.rate_date # p.interval.date \/
             RateExpired(p.rate_provenance, IntervalDates(p.interval).end) THEN "stale-rate"
       ELSE IF p.rate_provenance.rate # p.rate THEN "rate-mismatch"
       ELSE IF p.rate_provenance.quantity # p.quantity THEN "quantity-mismatch"
       ELSE IF (p.quantity * p.rate) % MoneyScale # 0 THEN "inexact-amount"
       ELSE IF (p.quantity * p.rate) \div MoneyScale # p.amount THEN "amount-quantity-mismatch"
       ELSE IF o.signal.kind = "missing" THEN "quantity-mismatch"
       ELSE IF p.quantity # o.signal.quantity THEN "quantity-mismatch"
       ELSE IF o.id = ListenerID THEN "no-avoidable-charge"
       ELSE "none"

UnknownResult(o, reason) ==
    [classification |-> "unknown", id |-> o.id, subject |-> o.subject,
     evidence |-> o, price |-> None, pricing |-> "unpriced", reason |-> reason,
     amount |-> NoAmount, decision |-> "not-assessed"]

NoMatchResult(o) ==
    [classification |-> "no-match", id |-> o.id, subject |-> o.subject,
     evidence |-> o, price |-> None, pricing |-> "none", reason |-> "no-match",
     amount |-> NoAmount, decision |-> "no-match"]

MatchResult(o, p, pricing, reason, amount, decision) ==
    [classification |-> "match", id |-> o.id, subject |-> o.subject,
     evidence |-> o, price |-> p, pricing |-> pricing, reason |-> reason,
     amount |-> amount, decision |-> decision]

Classify(input) ==
    LET o == input.observation
        fault == ObservationFault(o)
    IN IF fault # "none" THEN UnknownResult(o, fault)
       ELSE IF ~Eligible(o) THEN NoMatchResult(o)
       ELSE IF PriceFault(o, input.price) # "none"
       THEN MatchResult(o, input.price, "unpriced", PriceFault(o, input.price), NoAmount, "not-assessed")
       ELSE LET amount == input.price.amount
                decision == IF amount = 0 THEN "no-savings"
                            ELSE IF o.protection = "protected" THEN "protected"
                            ELSE IF o.protection = "retention" THEN "retention-blocked"
                            ELSE "remediation-recommended"
            IN MatchResult(o, input.price, "priced", "none", amount, decision)

InputKey(input) == <<input.observation.id, input.observation.subject,
                     input.observation.region>>
ResultKey(result) ==
    IF result.evidence = "conflicted"
    THEN <<result.id, result.subject, result.region>>
    ELSE <<result.id, result.subject, result.evidence.region>>
Keys(inputs) == {InputKey(input) : input \in inputs}

ConflictResult(key) ==
    [classification |-> "unknown", id |-> key[1], subject |-> key[2],
     evidence |-> "conflicted", region |-> key[3], price |-> Conflicted, pricing |-> "unpriced",
     reason |-> "conflicting-evidence", amount |-> NoAmount, decision |-> "not-assessed"]

PriceConflictResult(input) ==
    MatchResult(input.observation, Conflicted, "unpriced", "conflicting-price",
                NoAmount, "not-assessed")

ResultFor(input, inputs) ==
    LET key == InputKey(input)
        observation_conflict == \E a \in inputs : \E b \in inputs :
            InputKey(a) = key /\ InputKey(b) = key /\ a.observation # b.observation
        price_conflict == \E a \in inputs : \E b \in inputs :
            InputKey(a) = key /\ InputKey(b) = key /\
            a.observation = b.observation /\ a.price # b.price
    IN IF observation_conflict THEN ConflictResult(key)
       ELSE IF price_conflict /\ ObservationFault(input.observation) = "none" /\
             Eligible(input.observation)
       THEN PriceConflictResult(input)
       ELSE Classify(input)

Results(inputs) ==
    {result \in {ResultFor(input, inputs) : input \in inputs} :
        result.classification # "no-match"}

Published(result) ==
    IF result.classification = "match" /\ result.pricing = "priced"
    THEN result.decision = "remediation-recommended" /\ result.amount > 0
        /\ result.price.rate_provenance.kind # "missing"
        /\ result.price.rate_provenance.verification = "verified"
    ELSE FALSE

Publication(results) == {result \in results : Published(result)}

ScenarioCalls ==
    CASE Scenario = "happy" ->
           <<{ListenerInput}, {ListenerForgedRate}, {ListenerRecovered}, {DuplicateInput}>>
      [] Scenario = "failure" ->
           <<{DuplicateInput}, {DuplicateMissingInterval}, {DuplicateActive}, {DuplicateInput}>>
      [] Scenario = "edge" ->
           <<{ListenerInput, ListenerWest, DuplicateInput, DuplicateWest},
             {ListenerInput, ListenerInput}, {DuplicateBelow}, {DuplicateExact},
             {DuplicateAbove}, {ConflictA, ConflictB}>>
CallLimit == Len(ScenarioCalls)
ExtraInputs == {ListenerNear, DuplicateWest, ListenerWest,
                DuplicateMissingDependency, DuplicatePartialScope, ListenerActive,
                DuplicateActive, ListenerMissingPrice, ListenerZero,
                ListenerProtected, ListenerRetained, ListenerWrongPriceId,
                ListenerForgedRate, ListenerStaleRate, ListenerUnverifiedRate,
                ListenerMislabeledInterval, DuplicateMislabeledInterval,
                DuplicateExpiresBeforeEnd, DuplicateRecovered, ListenerRecovered}
AllInputs == (UNION {ScenarioCalls[i] : i \in 1..CallLimit}) \cup ExtraInputs
AllResults == {Classify(input) : input \in AllInputs}
    \cup {ConflictResult(key) : key \in Keys(AllInputs)}
    \cup {PriceConflictResult(input) : input \in AllInputs}
AllPublications == {result \in AllResults : Published(result)}

VARIABLES phase, call, current_inputs, public_result, consumer_result,
          history, publication, publications
vars == <<phase, call, current_inputs, public_result, consumer_result,
          history, publication, publications>>

Init ==
    /\ phase = "ready" /\ call = 1
    /\ current_inputs = {} /\ public_result = {} /\ consumer_result = {}
    /\ history = <<>> /\ publication = {} /\ publications = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ LET next_inputs == ScenarioCalls[call]
           next_results == Results(next_inputs)
           next_publication == Publication(next_results)
       IN /\ current_inputs' = next_inputs
          /\ public_result' = next_results
          /\ consumer_result' = next_results
          /\ history' = Append(history, next_results)
          /\ publication' = next_publication
          /\ publications' = Append(publications, next_publication)
          /\ IF call < CallLimit
             THEN /\ phase' = "ready" /\ call' = call + 1
             ELSE /\ phase' = "done" /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ current_inputs \subseteq AllInputs
    /\ public_result \subseteq AllResults
    /\ consumer_result \subseteq AllResults
    /\ publication \subseteq AllPublications
    /\ history \in Seq(SUBSET AllResults)
    /\ publications \in Seq(SUBSET AllPublications)
    /\ Len(history) = Len(publications)
    /\ Len(history) <= CallLimit

PolicyTable ==
    /\ Core(ListenerID).threshold = 0 /\ ~Core(ListenerID).at_least
    /\ Core(DuplicateID).threshold = 1 /\ Core(DuplicateID).at_least
    /\ Core(ListenerID).lookback = Lookback /\ Core(DuplicateID).lookback = Lookback
    /\ Core(ListenerID).price_unit = "listener-hours"
    /\ Core(DuplicateID).price_unit = "load-balancer-hours"

IdIsolation ==
    /\ \A input \in AllInputs :
         LET result == Classify(input)
         IN result.classification = "match" =>
              /\ result.id = input.observation.id
              /\ result.subject = input.observation.subject
              /\ result.evidence = input.observation
    /\ \A result \in public_result :
         result.classification = "match" =>
            /\ result.id = result.evidence.id
            /\ result.subject = result.evidence.subject

PricedBinding ==
    \A input \in AllInputs :
        LET result == Classify(input)
            price == input.price
        IN result.pricing = "priced" =>
            /\ price.kind # "missing"
            /\ price.id = result.id /\ price.subject = result.subject
            /\ price.interval = result.evidence.interval
            /\ price.rate_provenance.kind # "missing"
            /\ price.rate_provenance.verification = "verified"
            /\ price.rate_provenance.source_sha256 # 0
            /\ price.rate_provenance.product = price.unit
            /\ price.rate_provenance.product = Core(price.id).price_unit
            /\ price.rate_provenance.currency = "USD"
            /\ price.rate_provenance.interval = price.interval
            /\ price.rate_provenance.rate_date = price.interval.date
            /\ IntervalDates(price.interval).start = price.interval.date
            /\ ~RateExpired(price.rate_provenance, IntervalDates(price.interval).end)
            /\ price.rate_provenance.rate = price.rate
            /\ price.rate_provenance.quantity = price.quantity
            /\ price.quantity = result.evidence.signal.quantity
            /\ result.amount = price.amount
            /\ result.amount = (price.quantity * price.rate) \div MoneyScale

ThresholdEitherSide ==
    /\ \A input \in AllInputs :
         ObservationFault(input.observation) = "none" =>
            (Classify(input).classification = "no-match" <=> ~Eligible(input.observation))
    /\ ThresholdMet(ListenerInput.observation)
    /\ ~ThresholdMet(ListenerNear.observation)
    /\ ~ThresholdMet(DuplicateBelow.observation)
    /\ ThresholdMet(DuplicateExact.observation)
    /\ ThresholdMet(DuplicateAbove.observation)

UnknownHasNoSavings ==
    /\ \A input \in AllInputs :
         Classify(input).classification = "unknown" =>
            /\ Classify(input).amount = NoAmount
            /\ Classify(input).decision = "not-assessed"
    /\ \A result \in public_result :
         result.classification = "unknown" => result.amount = NoAmount

ActiveCounterexampleNoMatch ==
    \A input \in AllInputs :
        ObservationFault(input.observation) = "none"
        /\ input.observation.signal.kind # "missing"
        /\ input.observation.signal.active =>
            Classify(input).classification = "no-match"

ProtectionBlocksCleanup ==
    \A input \in AllInputs :
        Classify(input).pricing = "priced"
        /\ input.observation.protection # "none" =>
            Classify(input).decision # "remediation-recommended"

OneItemPerRegionScopedIdentity ==
    \A key \in Keys(current_inputs) :
        Cardinality({result \in public_result : ResultKey(result) = key}) <= 1

DistinctRegionsPreserveLocalIds ==
    /\ Cardinality(Results({ListenerInput, ListenerWest})) = 2
    /\ {result.evidence.region : result \in Results({ListenerInput, ListenerWest})}
       = {"us-east-1", "eu-west-1"}
    /\ Cardinality(Results({DuplicateInput, DuplicateWest})) = 2
    /\ {result.evidence.region : result \in Results({DuplicateInput, DuplicateWest})}
       = {"us-east-1", "eu-west-1"}

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Results(ScenarioCalls[i])
    /\ \A i \in 1..Len(publications) : publications[i] = Publication(history[i])
    /\ (Len(history) = 0 => public_result = {} /\ publication = {})
    /\ (Len(history) > 0 =>
         /\ public_result = history[Len(history)]
         /\ publication = publications[Len(publications)])

ConsumerBoundaryMatchesPublic == consumer_result = public_result

NoUnverifiedPublication ==
    /\ publication = Publication(public_result)
    /\ \A result \in publication :
         /\ result.classification = "match"
         /\ result.pricing = "priced"
         /\ result.decision = "remediation-recommended"
         /\ result.amount > 0
         /\ result.price.rate_provenance.kind # "missing"
         /\ result.price.rate_provenance.verification = "verified"
         /\ result.price.rate_provenance.source_sha256 # 0
         /\ result.price.rate_provenance.product = result.price.unit
         /\ result.price.rate_provenance.region = result.evidence.region
         /\ result.price.rate_provenance.currency = "USD"
         /\ result.price.rate_provenance.interval = result.price.interval
         /\ result.price.rate_provenance.rate_date = result.price.interval.date
         /\ IntervalDates(result.price.interval).start = result.price.interval.date
         /\ ~RateExpired(result.price.rate_provenance, IntervalDates(result.price.interval).end)
         /\ result.price.rate_provenance.rate = result.price.rate
         /\ result.price.rate_provenance.quantity = result.price.quantity
         /\ result.price.quantity = result.evidence.signal.quantity
         /\ result.amount = result.price.amount
         /\ result.amount = (result.price.quantity * result.price.rate) \div MoneyScale

NoDoubleCounting ==
    \A left \in publication : \A right \in publication :
        ResultKey(left) = ResultKey(right) => left = right

ForgedRateValidAdverseRecovery ==
    /\ Classify(ListenerInput).pricing = "unpriced"
    /\ Classify(ListenerInput).reason = "no-avoidable-charge"
    /\ Classify(ListenerInput).decision = "not-assessed"
    /\ Publication({Classify(ListenerInput)}) = {}
    /\ Classify(ListenerForgedRate).pricing = "unpriced"
    /\ Classify(ListenerForgedRate).reason = "rate-mismatch"
    /\ Classify(ListenerForgedRate).decision = "not-assessed"
    /\ Publication({Classify(ListenerForgedRate)}) = {}
    /\ Classify(ListenerStaleRate).reason = "stale-rate"
    /\ Publication({Classify(ListenerStaleRate)}) = {}
    /\ Classify(ListenerUnverifiedRate).reason = "unverified-rate"
    /\ Publication({Classify(ListenerUnverifiedRate)}) = {}
    /\ Classify(ListenerRecovered) = Classify(ListenerInput)
    /\ Publication({Classify(ListenerRecovered)}) = Publication({Classify(ListenerInput)})
    /\ Classify(DuplicateMislabeledInterval).reason = "interval-mismatch"
    /\ Publication({Classify(DuplicateMislabeledInterval)}) = {}
    /\ Classify(DuplicateExpiresBeforeEnd).reason = "stale-rate"
    /\ Publication({Classify(DuplicateExpiresBeforeEnd)}) = {}
    /\ Classify([DuplicateInput EXCEPT
          !.price.rate_provenance.region = "us-west-2"]).reason = "region-mismatch"
    /\ Publication({Classify([DuplicateInput EXCEPT
          !.price.rate_provenance.region = "us-west-2"])}) = {}
    /\ Classify(DuplicateInput).pricing = "priced"
    /\ Classify(DuplicateRecovered) = Classify(DuplicateInput)
    /\ Publication({Classify(DuplicateRecovered)}) = Publication({Classify(DuplicateInput)})
    /\ Publication({Classify(DuplicateRecovered)}) # {}
    /\ (Scenario = "happy" /\ phase = "done" =>
         /\ history[2] = {Classify(ListenerForgedRate)}
         /\ history[3] = history[1]
         /\ publications[1] = {}
         /\ publications[2] = {}
         /\ publications[3] = publications[1])

HappyWitness ==
    /\ Scenario = "happy" /\ phase = "done" /\ call = 4
    /\ Len(history) = 4
    /\ Cardinality(history[1]) = 1
    /\ \A result \in history[1] :
         /\ result.id = ListenerID /\ result.subject = 7
         /\ result.pricing = "unpriced" /\ result.amount = NoAmount
         /\ result.reason = "no-avoidable-charge"
         /\ result.decision = "not-assessed"
    /\ history[2] = {Classify(ListenerForgedRate)}
    /\ \A result \in history[2] :
         /\ result.pricing = "unpriced" /\ result.reason = "rate-mismatch"
         /\ result.decision = "not-assessed"
    /\ history[3] = history[1]
    /\ Cardinality(history[4]) = 1
    /\ \A result \in history[4] :
         /\ result.id = DuplicateID /\ result.subject = 8
         /\ result.pricing = "priced" /\ result.amount = 25
    /\ consumer_result = public_result /\ public_result = history[4]
    /\ publications[1] = {}
    /\ publications[2] = {}
    /\ publications[3] = publications[1]
    /\ publications[4] # {}

FailureWitness ==
    /\ Scenario = "failure" /\ phase = "done" /\ call = 4
    /\ Len(history) = 4
    /\ Cardinality(history[1]) = 1
    /\ \A result \in history[1] :
         result.id = DuplicateID /\ result.pricing = "priced" /\ result.amount = 25
    /\ Cardinality(history[2]) = 1
    /\ \A result \in history[2] :
         /\ result.id = DuplicateID /\ result.classification = "unknown"
         /\ result.reason = "missing-interval" /\ result.amount = NoAmount
    /\ history[3] = {}
    /\ history[4] = history[1]
    /\ publications[2] = {} /\ publications[3] = {}
    /\ publications[4] = publications[1]
    /\ consumer_result = public_result /\ public_result = history[4]

EdgeWitness ==
    /\ Scenario = "edge" /\ phase = "done" /\ call = 6
    /\ Len(history) = 6
    /\ Cardinality(history[1]) = 4
    /\ {result.evidence.region : result \in history[1]} = {"us-east-1", "eu-west-1"}
    /\ {result.id : result \in history[1]} = {ListenerID, DuplicateID}
    /\ \A result \in history[1] :
         /\ result.subject = IF result.id = ListenerID THEN 7 ELSE 8
         /\ result.evidence.signal.count = IF result.id = ListenerID THEN 0 ELSE 1
         /\ result.amount = IF result.id = ListenerID THEN NoAmount ELSE 25
    /\ Cardinality({result \in history[1] : result.id = ListenerID
                    /\ result.evidence.region = "us-east-1"}) = 1
    /\ Cardinality({result \in history[1] : result.id = ListenerID
                    /\ result.evidence.region = "eu-west-1"}) = 1
    /\ Cardinality({result \in history[1] : result.id = DuplicateID
                    /\ result.evidence.region = "us-east-1"}) = 1
    /\ Cardinality({result \in history[1] : result.id = DuplicateID
                    /\ result.evidence.region = "eu-west-1"}) = 1
    /\ Cardinality(history[2]) = 1
    /\ \A result \in history[2] :
         /\ result.id = ListenerID /\ result.subject = 7
         /\ result.evidence.region = "us-east-1"
         /\ result.evidence.signal.count = 0 /\ result.amount = NoAmount
    /\ history[3] = {}
    /\ Cardinality(history[4]) = 1
    /\ \A result \in history[4] :
         /\ result.id = DuplicateID /\ result.subject = 8
         /\ result.evidence.signal.count = 1 /\ result.amount = 25
    /\ Cardinality(history[5]) = 1
    /\ \A result \in history[5] :
         /\ result.id = DuplicateID /\ result.subject = 9
         /\ result.evidence.signal.count = 2 /\ result.amount = 25
    /\ Cardinality(history[6]) = 1
    /\ \A result \in history[6] :
         /\ result.id = ListenerID /\ result.subject = 10
         /\ result.classification = "unknown"
         /\ result.reason = "conflicting-evidence" /\ result.amount = NoAmount
    /\ Cardinality(publications[1]) = 2
    /\ \A result \in publications[1] :
         /\ result.id = DuplicateID /\ result.subject = 8
         /\ result.evidence.region \in {"us-east-1", "eu-west-1"}
         /\ result.amount = 25
    /\ publications[2] = {} /\ publications[3] = {}
    /\ publications[4] # {} /\ publications[5] # {}
    /\ publications[6] = {}
    /\ Classify(ListenerMislabeledInterval).reason = "interval-mismatch"
    /\ Publication({Classify(ListenerMislabeledInterval)}) = {}
    /\ Classify(DuplicateExpiresBeforeEnd).reason = "stale-rate"
    /\ Publication({Classify(DuplicateExpiresBeforeEnd)}) = {}
    /\ Classify(DuplicateRecovered) = Classify(DuplicateInput)
    /\ Publication({Classify(DuplicateRecovered)}) # {}

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
