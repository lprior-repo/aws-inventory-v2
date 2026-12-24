---- MODULE AssessmentAiwnetwork04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwnetwork04"
Checks == {"firewall", "accelerator"}
Kinds == {"firewall", "accelerator", "other"}
Signals == {"missing", "unattached", "attached", "unused", "active", "unknown"}
EvidenceStates == {"missing", "invalid", "valid"}
IntervalStates == {"missing", "invalid", "valid"}
ScopeStates == {"missing", "partial", "unknown", "complete"}
ProtectionStates == {"missing", "unprotected", "protected", "retained", "unknown"}
QuantityStates == {"missing", "invalid-unit", "valid"}
PriceStates == {"missing", "invalid", "valid"}
AmountDomain == {-1, 0, 1, 99, 100, 101}
UnknownAmount == -999
Threshold == 100

CheckKind(check) == IF check = "firewall" THEN "firewall" ELSE "accelerator"
ExpectedSignal(check) == IF check = "firewall" THEN "unattached" ELSE "unused"
EffectiveSignal(input) == input.signal

Active(input) ==
    \/ input.check = "firewall" /\ EffectiveSignal(input) = "attached"
    \/ input.check = "accelerator" /\ EffectiveSignal(input) = "active"

Base(check, subject) ==
    [check |-> check,
     kind |-> CheckKind(check),
     signal_kind |-> CheckKind(check),
     signal |-> ExpectedSignal(check),
     subject |-> subject,
     source |-> "valid",
     provenance |-> "valid",
     interval |-> "valid",
     scope |-> "complete",
     protection |-> "unprotected",
     quantity |-> "valid",
     price |-> "valid",
     amount |-> 100]

FirewallGood == [Base("firewall", "fw-1") EXCEPT !.signal = "unattached"]
FirewallUnknown == [Base("firewall", "fw-1") EXCEPT !.signal = "unknown"]
AcceleratorGood == Base("accelerator", "accelerator-1")
CrossFirewall == [FirewallGood EXCEPT !.check = "accelerator"]
CrossAccelerator == [AcceleratorGood EXCEPT !.check = "firewall"]
MissingSubject == [FirewallGood EXCEPT !.subject = ""]
MissingInterval == [FirewallGood EXCEPT !.interval = "missing"]
InvalidInterval == [FirewallGood EXCEPT !.interval = "invalid"]
MissingScope == [AcceleratorGood EXCEPT !.scope = "missing"]
PartialScope == [AcceleratorGood EXCEPT !.scope = "partial"]
ActiveFirewall == [FirewallGood EXCEPT !.signal = "attached"]
MissingFirewallAssociations == [Base("firewall", "fw-1") EXCEPT !.signal = "unknown"]
AttachedFirewallHint == [FirewallGood EXCEPT !.signal = "attached"]
ActiveAccelerator == [AcceleratorGood EXCEPT !.signal = "active"]
Below == [AcceleratorGood EXCEPT !.amount = 99]
Exact == [AcceleratorGood EXCEPT !.amount = 100]
Above == [AcceleratorGood EXCEPT !.amount = 101]
Zero == [AcceleratorGood EXCEPT !.amount = 0]
MissingPrice == [AcceleratorGood EXCEPT !.price = "missing"]
InvalidPrice == [AcceleratorGood EXCEPT !.amount = -1]
ProtectedAccelerator == [AcceleratorGood EXCEPT !.protection = "protected"]
RetainedAccelerator == [AcceleratorGood EXCEPT !.protection = "retained"]
UnknownProtection == [AcceleratorGood EXCEPT !.protection = "unknown"]
ZeroAccelerator == [AcceleratorGood EXCEPT !.amount = 0]

AllInputs == {
    FirewallGood, FirewallUnknown, AcceleratorGood, CrossFirewall, CrossAccelerator, MissingSubject,
    MissingInterval, InvalidInterval, MissingScope, PartialScope,
    ActiveFirewall, MissingFirewallAssociations, ActiveAccelerator, AttachedFirewallHint, Below, Exact, Above, Zero,
    MissingPrice, InvalidPrice, ProtectedAccelerator,
    RetainedAccelerator, UnknownProtection, ZeroAccelerator
}

Outcome(input) ==
    IF input.subject = ""
    THEN [class |-> "not-assessed", reason |-> "missing-subject"]
    ELSE IF input.kind # CheckKind(input.check)
    THEN [class |-> "no-match", reason |-> "ineligible-kind"]
    ELSE IF EffectiveSignal(input) = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-signal"]
    ELSE IF input.signal_kind # CheckKind(input.check)
    THEN [class |-> "no-match", reason |-> "ineligible-kind"]
    ELSE IF EffectiveSignal(input) = "unknown"
    THEN [class |-> "not-assessed", reason |-> "unknown-signal"]
    ELSE IF EffectiveSignal(input) # ExpectedSignal(input.check)
    THEN IF Active(input)
         THEN [class |-> "no-match", reason |-> "active-counterexample"]
         ELSE [class |-> "no-match", reason |-> "ineligible-signal"]
    ELSE IF input.source = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-source"]
    ELSE IF input.source = "invalid"
    THEN [class |-> "not-assessed", reason |-> "invalid-source"]
    ELSE IF input.provenance = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-provenance"]
    ELSE IF input.provenance = "invalid"
    THEN [class |-> "not-assessed", reason |-> "invalid-provenance"]
    ELSE IF input.interval = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-interval"]
    ELSE IF input.interval = "invalid"
    THEN [class |-> "not-assessed", reason |-> "invalid-interval"]
    ELSE IF input.scope = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-scope"]
    ELSE IF input.scope # "complete"
    THEN [class |-> "not-assessed", reason |-> "incomplete-scope"]
    ELSE IF input.protection = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-protection"]
    ELSE IF input.protection = "unknown"
    THEN [class |-> "not-assessed", reason |-> "unknown-protection"]
    ELSE IF input.quantity = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-quantity"]
    ELSE IF input.quantity = "invalid-unit"
    THEN [class |-> "not-assessed", reason |-> "invalid-unit"]
    ELSE IF input.price = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-price"]
    ELSE IF input.price = "invalid"
    THEN [class |-> "not-assessed", reason |-> "invalid-price"]
    ELSE IF input.amount < 0
    THEN [class |-> "not-assessed", reason |-> "invalid-price"]
    ELSE IF input.amount = 0
    THEN [class |-> "credible-zero", reason |-> "zero"]
    ELSE IF input.amount >= Threshold
    THEN [class |-> "priced", reason |-> "threshold-met"]
    ELSE [class |-> "below-threshold", reason |-> "below-threshold"]

Classify(input) == Outcome(input).class
Reason(input) == Outcome(input).reason
Savings(input) ==
    IF Classify(input) = "priced" THEN input.amount
    ELSE UnknownAmount
ResultIsValid(input) ==
    (Outcome(input).class = "priced" => Savings(input) = input.amount)
    /\ (Outcome(input).class # "priced" => Savings(input) = UnknownAmount)
ComponentPresent(input) == Classify(input) \in {"priced", "below-threshold", "credible-zero"}
Guidance(input) ==
    IF Classify(input) # "priced" THEN "withheld"
    ELSE IF input.protection = "unprotected" THEN "allowed"
    ELSE "blocked"
Result(input) ==
    [key |-> input.subject,
     check |-> input.check,
     class |-> Classify(input),
     reason |-> Reason(input),
     savings |-> Savings(input),
     component |-> ComponentPresent(input),
     guidance |-> Guidance(input),
     subject |-> input.subject,
     interval |-> input.interval,
     unit |-> input.quantity,
     source |-> input.source,
     provenance |-> input.provenance,
     price |-> input.price,
     amount |-> input.amount]

NoResult ==
    [key |-> "", check |-> "", class |-> "empty", reason |-> "empty",
     savings |-> UnknownAmount, component |-> FALSE, guidance |-> "withheld",
     subject |-> "", interval |-> "missing", unit |-> "missing",
     source |-> "missing", provenance |-> "missing", price |-> "missing",
     amount |-> -1]

Calls ==
    CASE Scenario = "happy" -> <<FirewallGood, FirewallUnknown, AcceleratorGood, AcceleratorGood>>
      [] Scenario = "failure" ->
        <<FirewallGood, MissingInterval, FirewallGood, ActiveFirewall,
          AcceleratorGood, MissingScope, AcceleratorGood, ActiveAccelerator,
          AcceleratorGood, ActiveAccelerator, MissingScope, ActiveAccelerator,
          FirewallGood, MissingFirewallAssociations>>
      [] Scenario = "edge" -> <<Below, Exact, Above, ProtectedAccelerator, ZeroAccelerator>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}

ConsumerNoResult ==
    [key |-> "", check |-> "", class |-> "empty", reason |-> "empty",
     amount |-> -1, savings |-> UnknownAmount, component |-> FALSE, guidance |-> "withheld"]

ConsumerResultValueValid(result) ==
    (result.class = "priced"
        => result.savings # UnknownAmount /\ result.savings = result.amount)
    /\ (result.class # "priced" => result.savings = UnknownAmount)
ConsumerResult(result) ==
    [key |-> result.key,
     check |-> result.check,
     class |-> result.class,
     reason |-> result.reason,
     amount |-> result.amount,
     savings |-> IF result.class = "priced" /\ result.component
                THEN result.savings ELSE UnknownAmount,
     component |-> result.component,
     guidance |-> result.guidance]

ConsumerOutcome(input) ==
    IF input.subject = ""
    THEN [class |-> "not-assessed", reason |-> "missing-subject"]
    ELSE IF input.kind # CheckKind(input.check)
    THEN [class |-> "no-match", reason |-> "ineligible-kind"]
    ELSE IF EffectiveSignal(input) = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-signal"]
    ELSE IF input.signal_kind # CheckKind(input.check)
    THEN [class |-> "no-match", reason |-> "ineligible-kind"]
    ELSE IF EffectiveSignal(input) = "unknown"
    THEN [class |-> "not-assessed", reason |-> "unknown-signal"]
    ELSE IF EffectiveSignal(input) # ExpectedSignal(input.check)
    THEN IF Active(input)
         THEN [class |-> "no-match", reason |-> "active-counterexample"]
         ELSE [class |-> "no-match", reason |-> "ineligible-signal"]
    ELSE IF input.source = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-source"]
    ELSE IF input.source = "invalid"
    THEN [class |-> "not-assessed", reason |-> "invalid-source"]
    ELSE IF input.provenance = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-provenance"]
    ELSE IF input.provenance = "invalid"
    THEN [class |-> "not-assessed", reason |-> "invalid-provenance"]
    ELSE IF input.interval = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-interval"]
    ELSE IF input.interval = "invalid"
    THEN [class |-> "not-assessed", reason |-> "invalid-interval"]
    ELSE IF input.scope = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-scope"]
    ELSE IF input.scope # "complete"
    THEN [class |-> "not-assessed", reason |-> "incomplete-scope"]
    ELSE IF input.protection = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-protection"]
    ELSE IF input.protection = "unknown"
    THEN [class |-> "not-assessed", reason |-> "unknown-protection"]
    ELSE IF input.quantity = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-quantity"]
    ELSE IF input.quantity = "invalid-unit"
    THEN [class |-> "not-assessed", reason |-> "invalid-unit"]
    ELSE IF input.price = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-price"]
    ELSE IF input.price = "invalid"
    THEN [class |-> "not-assessed", reason |-> "invalid-price"]
    ELSE IF input.amount < 0
    THEN [class |-> "not-assessed", reason |-> "invalid-price"]
    ELSE IF input.amount = 0
    THEN [class |-> "credible-zero", reason |-> "zero"]
    ELSE IF input.amount >= Threshold
    THEN [class |-> "priced", reason |-> "threshold-met"]
    ELSE [class |-> "below-threshold", reason |-> "below-threshold"]

ConsumerComponent(outcome) == outcome.class \in {"priced", "below-threshold", "credible-zero"}
ConsumerDomain == {ConsumerNoResult} \cup
    {ConsumerResult(Result(input)) : input \in AllInputs}

OutputValueIsValid(output) ==
    (output.class = "priced"
        => output.savings # UnknownAmount /\ output.savings = output.amount)
    /\ (output.class # "priced" => output.savings = UnknownAmount)

ConsumerOutputPublication(results) ==
    {output \in results :
        OutputValueIsValid(output)
        /\ output.class = "priced" /\ output.component /\ output.guidance = "allowed"
        /\ output.savings \in AmountDomain
        /\ output.savings >= Threshold}


VARIABLES phase, call, public_result, consumer_result, history, pending, consumer_history, publication
vars == <<phase, call, public_result, consumer_result, history, pending, consumer_history, publication>>

ConsumerProjection(results) == [index \in 1..Len(results) |-> ConsumerResult(results[index])]
IsLatest(results, index) ==
    index \in 1..Len(results)
    /\ \A later \in index + 1..Len(results) :
        results[later].key # results[index].key
        \/ results[later].check # results[index].check

ConsumerPublication(results) ==
    {output \in ConsumerDomain :
        \E index \in 1..Len(results) :
            /\ output = results[index]
            /\ IsLatest(results, index)
            /\ OutputValueIsValid(output)
            /\ output.class = "priced"
            /\ output.component
            /\ output.guidance = "allowed"
            /\ OutputValueIsValid(output)
            /\ output.savings \in AmountDomain
            /\ output.savings >= Threshold}

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = ConsumerNoResult
    /\ history = <<>>
    /\ pending = <<>>
    /\ consumer_history = <<>>
    /\ publication = {}

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ call = Len(history) + 1
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ history' = Append(history, result)
          /\ pending' = <<result>>
          /\ consumer_result' = ConsumerNoResult
          /\ publication' = ConsumerOutputPublication({item \in publication :
                item.key # result.key \/ item.check # result.check})
    /\ phase' = "consume"
    /\ UNCHANGED <<call, consumer_history>>

Consume ==
    /\ phase = "consume"
    /\ call \in 1..CallLimit
    /\ Len(consumer_history) = call - 1
    /\ LET output == ConsumerResult(pending[1])
           nextHistory == Append(consumer_history, output)
       IN /\ consumer_result' = output
          /\ consumer_history' = nextHistory
          /\ pending' = <<>>
          /\ publication' = ConsumerOutputPublication({item \in publication :
                item.key # output.key \/ item.check # output.check} \cup
                IF output.class = "priced" /\ output.component /\ output.guidance = "allowed"
                THEN {output} ELSE {})
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call
    /\ UNCHANGED <<public_result, history>>

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Consume \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "consume", "done"}
    /\ call \in 1..CallLimit
    /\ call = Len(history) + IF phase = "ready" THEN 1 ELSE 0
    /\ (phase = "ready" => call <= CallLimit)
    /\ (phase = "consume" => call <= CallLimit)
    /\ (phase = "done" => call = CallLimit)
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ConsumerDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ pending \in Seq(ResultDomain)
    /\ Len(pending) <= 1
    /\ consumer_history \in Seq(ConsumerDomain)
    /\ Len(consumer_history) <= CallLimit
    /\ publication \subseteq ConsumerDomain

EvidenceTypes ==
    /\ \A index \in 1..Len(history) :
        /\ history[index].check \in Checks
        /\ history[index].source \in EvidenceStates
        /\ history[index].provenance \in EvidenceStates
        /\ history[index].interval \in IntervalStates
        /\ history[index].unit \in QuantityStates
        /\ history[index].price \in PriceStates
        /\ history[index].amount \in AmountDomain
    /\ \A index \in 1..Len(consumer_history) :
        consumer_history[index].check \in Checks

EligibilityIsolatesCheck ==
    /\ \A index \in 1..Len(history) :
        LET input == Calls[index]
            result == history[index]
        IN /\ (input.kind # CheckKind(input.check)
                => /\ result.class = "no-match"
                   /\ result.reason = "ineligible-kind")
           /\ (input.check = "firewall" /\ input.signal = "unattached"
                /\ input.source = "valid" /\ input.provenance = "valid"
                /\ input.interval = "valid" /\ input.scope = "complete"
                /\ input.price = "valid" /\ input.amount = 100
                => /\ result.class = "priced"
                   /\ result.check = "firewall"
                   /\ result.savings = 100)
           /\ (input.check = "accelerator" /\ input.signal = "unused"
                /\ input.source = "valid" /\ input.provenance = "valid"
                /\ input.interval = "valid" /\ input.scope = "complete"
                /\ input.price = "valid" /\ input.amount = 100
                => /\ result.class = "priced"
                   /\ result.check = "accelerator"
                   /\ result.savings = 100)

MissingEvidenceHasNoSavings ==
    /\ \A index \in 1..Len(history) :
        history[index].class = "not-assessed" =>
            /\ history[index].savings = UnknownAmount
            /\ ~history[index].component
            /\ history[index].guidance = "withheld"
    /\ \A index \in 1..Len(consumer_history) :
        consumer_history[index].class = "not-assessed" =>
            /\ consumer_history[index].savings = UnknownAmount
            /\ ~consumer_history[index].component
            /\ consumer_history[index].guidance = "withheld"

ActiveCounterexampleNoMatch ==
    /\ \A index \in 1..Len(history) :
        (Calls[index].signal = "attached" /\ Calls[index].check = "firewall")
        \/ (Calls[index].signal = "active" /\ Calls[index].check = "accelerator")
        => /\ history[index].class = "no-match"
           /\ history[index].reason = "active-counterexample"
           /\ history[index].savings = UnknownAmount
           /\ ~history[index].component
    /\ \A index \in 1..Len(consumer_history) :
        consumer_history[index].reason = "active-counterexample" =>
            /\ consumer_history[index].class = "no-match"
            /\ consumer_history[index].savings = UnknownAmount
            /\ ~consumer_history[index].component

ThresholdEitherSide ==
    /\ \A index \in 1..Len(history) :
        LET input == Calls[index]
        IN input.check = "accelerator"
            /\ input.kind = CheckKind(input.check)
            /\ input.signal_kind = CheckKind(input.check)
            /\ input.signal = ExpectedSignal(input.check)
            /\ input.subject # ""
            /\ input.source = "valid"
            /\ input.provenance = "valid"
            /\ input.interval = "valid"
            /\ input.scope = "complete"
            /\ input.protection \in {"unprotected", "protected", "retained"}
            /\ input.quantity = "valid"
            /\ input.price = "valid"
            /\ input.amount >= 0
            => /\ (history[index].class = "priced"
                    <=> input.amount >= Threshold)
               /\ (history[index].class = "below-threshold"
                    <=> input.amount > 0 /\ input.amount < Threshold)
               /\ (history[index].class = "credible-zero"
                    <=> input.amount = 0)
    /\ \A index \in 1..Len(consumer_history) :
        consumer_history[index].class = "below-threshold"
        => consumer_history[index].savings = UnknownAmount

PricedComponentBound ==
    /\ \A index \in 1..Len(history) :
        LET result == history[index]
        IN result.class = "priced" =>
            /\ result.component
            /\ result.savings = result.amount
            /\ result.amount >= Threshold
            /\ result.subject # ""
            /\ result.interval = "valid"
            /\ result.unit = "valid"
            /\ result.source = "valid"
            /\ result.provenance = "valid"
            /\ result.price = "valid"
    /\ \A index \in 1..Len(consumer_history) :
        LET result == consumer_history[index]
        IN result.class = "priced" =>
            /\ result.component
            /\ result.savings = result.amount
            /\ result.amount >= Threshold
            /\ result.key # ""
            /\ result.check \in Checks

PendingPublication ==
    IF pending = <<>>
    THEN ConsumerPublication(consumer_history)
    ELSE {output \in ConsumerPublication(consumer_history) :
        output.key # pending[1].key
        \/ output.check # pending[1].check}

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "consume" => Len(history) = call)
    /\ (phase = "done" => Len(history) = call)
    /\ Len(consumer_history) = IF phase = "consume" THEN Len(history) - 1 ELSE Len(history)
    /\ \A index \in 1..Len(history) : history[index] = Result(Calls[index])
    /\ \A index \in 1..Len(consumer_history) :
            consumer_history[index] = ConsumerResult(Result(Calls[index]))
    /\ publication = PendingPublication
    /\ pending = IF phase = "consume" THEN <<history[Len(history)]>> ELSE <<>>
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ (phase = "ready" => consumer_result = IF Len(consumer_history) = 0 THEN ConsumerNoResult ELSE consumer_history[Len(consumer_history)])
    /\ (phase = "consume" => consumer_result = ConsumerNoResult)
    /\ (phase = "done" => consumer_result = IF Len(consumer_history) = 0 THEN ConsumerNoResult ELSE consumer_history[Len(consumer_history)])
    /\ \A index \in 1..Len(consumer_history) :
            consumer_history[index] = ConsumerResult(history[index])
    /\ publication = PendingPublication

RejectedCallRevokesPublication ==
    IF pending = <<>>
    THEN TRUE
    ELSE IF pending[1].class = "priced" /\ pending[1].guidance = "allowed"
         THEN TRUE
         ELSE \A output \in publication :
             output.key # pending[1].key
             \/ output.check # pending[1].check

NoDoubleCount ==
    \A left \in publication, right \in publication :
        left.key = right.key /\ left.check = right.check => left = right

NoUnverifiedPublication ==
    \A output \in publication :
        output.class = "priced"
        /\ output.guidance = "allowed"
        /\ OutputValueIsValid(output)
        /\ output.savings \in AmountDomain
        /\ output.savings >= Threshold
        /\ output.key # ""

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1] = Result(FirewallGood)
    /\ FirewallGood.signal = "unattached"
    /\ Outcome(FirewallGood).class = "priced"
    /\ history[1].check = "firewall"
    /\ history[1].savings = 100
    /\ history[2].class = "not-assessed"
    /\ history[2].reason = "unknown-signal"
    /\ history[3].class = "priced"
    /\ history[3].check = "accelerator"
    /\ history[3].savings = 100
    /\ history[4].class = "priced"
    /\ history[4].check = "accelerator"
    /\ history[4].savings = 100
    /\ public_result = history[4]
    /\ consumer_result = ConsumerResult(public_result)
    /\ consumer_history = ConsumerProjection(history)
    /\ publication = {ConsumerResult(Result(AcceleratorGood))}

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 14
    /\ history[1].check = "firewall"
    /\ history[1].class = "priced"
    /\ history[1].savings = 100
    /\ history[2].reason = "missing-interval"
    /\ history[3].check = "firewall"
    /\ history[3].class = "priced"
    /\ history[3].savings = 100
    /\ history[4].reason = "active-counterexample"
    /\ history[5].check = "accelerator"
    /\ history[5].class = "priced"
    /\ history[5].savings = 100
    /\ history[6].reason = "missing-scope"
    /\ history[7].check = "accelerator"
    /\ history[7].class = "priced"
    /\ history[8].reason = "active-counterexample"
    /\ history[9].check = "accelerator"
    /\ history[9].class = "priced"
    /\ history[10].reason = "active-counterexample"
    /\ history[11].reason = "missing-scope"
    /\ history[12].reason = "active-counterexample"
    /\ history[13].check = "firewall"
    /\ history[13].class = "priced"
    /\ history[14].reason = "unknown-signal"
    /\ public_result = history[14]
    /\ consumer_result = ConsumerResult(public_result)
    /\ publication = {}

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(history) = 5
    /\ history[1].class = "below-threshold"
    /\ history[1].savings = UnknownAmount
    /\ history[2].class = "priced"
    /\ history[2].savings = 100
    /\ history[3].class = "priced"
    /\ history[3].savings = 101
    /\ history[4].class = "priced"
    /\ history[4].guidance = "blocked"
    /\ history[4].savings = 100
    /\ history[5].class = "credible-zero"
    /\ history[5].savings = UnknownAmount
    /\ history[5].component
    /\ publication = {}

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

====
