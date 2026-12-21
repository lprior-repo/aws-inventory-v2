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
Threshold == 100

CheckKind(check) == IF check = "firewall" THEN "firewall" ELSE "accelerator"
ExpectedSignal(check) == IF check = "firewall" THEN "unattached" ELSE "unused"
EffectiveSignal(input) ==
    IF input.check = "firewall"
        /\ input.source = "valid"
        /\ input.provenance = "valid"
        /\ input.scope = "complete"
        /\ input.observed_signal # "missing"
    THEN input.observed_signal
    ELSE input.signal

Active(input) ==
    \/ input.check = "firewall" /\ EffectiveSignal(input) = "attached"
    \/ input.check = "accelerator" /\ EffectiveSignal(input) = "active"

Base(check, subject) ==
    [check |-> check,
     kind |-> CheckKind(check),
     signal_kind |-> CheckKind(check),
     signal |-> ExpectedSignal(check),
     observed_signal |-> "missing",
     subject |-> subject,
     source |-> "valid",
     provenance |-> "valid",
     interval |-> "valid",
     scope |-> "complete",
     protection |-> "unprotected",
     quantity |-> "valid",
     price |-> "valid",
     amount |-> 100]

FirewallGood == Base("firewall", "fw-1")
AcceleratorGood == Base("accelerator", "accelerator-1")
CrossFirewall == [FirewallGood EXCEPT !.check = "accelerator"]
CrossAccelerator == [AcceleratorGood EXCEPT !.check = "firewall"]
MissingSubject == [FirewallGood EXCEPT !.subject = ""]
MissingInterval == [FirewallGood EXCEPT !.interval = "missing"]
InvalidInterval == [FirewallGood EXCEPT !.interval = "invalid"]
MissingScope == [AcceleratorGood EXCEPT !.scope = "missing"]
PartialScope == [AcceleratorGood EXCEPT !.scope = "partial"]
ActiveFirewall == [FirewallGood EXCEPT !.observed_signal = "attached"]
MissingFirewallAssociations == [FirewallGood EXCEPT !.observed_signal = "unknown"]
AttachedFirewallHint == [FirewallGood EXCEPT !.observed_signal = "attached"]
ActiveAccelerator == [AcceleratorGood EXCEPT !.signal = "active"]
Below == [FirewallGood EXCEPT !.amount = 99]
Exact == [FirewallGood EXCEPT !.amount = 100]
Above == [FirewallGood EXCEPT !.amount = 101]
Zero == [FirewallGood EXCEPT !.amount = 0]
MissingPrice == [AcceleratorGood EXCEPT !.price = "missing"]
InvalidPrice == [AcceleratorGood EXCEPT !.amount = -1]
ProtectedAccelerator == [AcceleratorGood EXCEPT !.protection = "protected"]
RetainedAccelerator == [AcceleratorGood EXCEPT !.protection = "retained"]
UnknownProtection == [AcceleratorGood EXCEPT !.protection = "unknown"]
ZeroAccelerator == [AcceleratorGood EXCEPT !.amount = 0]

AllInputs == {
    FirewallGood, AcceleratorGood, CrossFirewall, CrossAccelerator, MissingSubject,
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
    ELSE "unknown"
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
     savings |-> "unknown", component |-> FALSE, guidance |-> "withheld",
     subject |-> "", interval |-> "missing", unit |-> "missing",
     source |-> "missing", provenance |-> "missing", price |-> "missing",
     amount |-> -1]

Calls ==
    CASE Scenario = "happy" -> <<FirewallGood, FirewallGood, AcceleratorGood, AcceleratorGood>>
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
     savings |-> "unknown", component |-> FALSE, guidance |-> "withheld"]

ConsumerResult(result) ==
    [key |-> result.key,
     check |-> result.check,
     class |-> result.class,
     reason |-> result.reason,
     savings |-> IF result.class = "priced" /\ result.component
                THEN result.savings ELSE "unknown",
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
ConsumerResultFromInput(input) ==
    LET outcome == ConsumerOutcome(input)
    IN [key |-> input.subject,
        check |-> input.check,
        class |-> outcome.class,
        reason |-> outcome.reason,
        savings |-> IF outcome.class = "priced" /\ ConsumerComponent(outcome)
                   THEN input.amount ELSE "unknown",
        component |-> ConsumerComponent(outcome),
        guidance |-> IF outcome.class # "priced" THEN "withheld"
                    ELSE IF input.protection = "unprotected" THEN "allowed" ELSE "blocked"]

ConsumerDomain == {ConsumerNoResult} \cup
    {ConsumerResult(Result(input)) : input \in AllInputs} \cup
    {ConsumerResultFromInput(input) : input \in AllInputs}

ConsumerOutputPublication(results) ==
    {output \in results :
        output.class = "priced"
        /\ output.component
        /\ output.guidance = "allowed"
        /\ output.savings # "unknown"}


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
            /\ output.class = "priced"
            /\ output.component
            /\ output.guidance = "allowed"
            /\ output.savings # "unknown"}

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
    /\ LET output == ConsumerResultFromInput(Calls[call])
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
    /\ \A input \in AllInputs :
        /\ input.check \in Checks
        /\ input.kind \in Kinds
        /\ input.signal_kind \in Kinds
        /\ input.signal \in Signals
        /\ input.source \in EvidenceStates
        /\ input.provenance \in EvidenceStates
        /\ input.interval \in IntervalStates
        /\ input.scope \in ScopeStates
        /\ input.protection \in ProtectionStates
        /\ input.quantity \in QuantityStates
        /\ input.price \in PriceStates
        /\ input.amount \in AmountDomain

EligibilityIsolatesCheck ==
    /\ Classify(FirewallGood) = "priced"
    /\ Classify(AcceleratorGood) = "priced"
    /\ Classify(CrossFirewall) = "no-match"
    /\ Reason(CrossFirewall) = "ineligible-kind"
    /\ Classify(CrossAccelerator) = "no-match"
    /\ Reason(CrossAccelerator) = "ineligible-kind"
    /\ \A input \in AllInputs :
        input.kind # CheckKind(input.check) => Classify(input) = "no-match"

MissingEvidenceHasNoSavings ==
    /\ \A input \in AllInputs :
        Classify(input) = "not-assessed" =>
            /\ Savings(input) = "unknown"
            /\ ~ComponentPresent(input)
            /\ Guidance(input) = "withheld"
    /\ Reason(MissingSubject) = "missing-subject"
    /\ Reason(MissingInterval) = "missing-interval"
    /\ Reason(MissingFirewallAssociations) = "unknown-signal"
    /\ Savings(MissingFirewallAssociations) = "unknown"
    /\ ~ComponentPresent(MissingFirewallAssociations)
    /\ Guidance(MissingFirewallAssociations) = "withheld"
    /\ Reason(MissingScope) = "missing-scope"
    /\ Reason(PartialScope) = "incomplete-scope"
    /\ Reason(MissingPrice) = "missing-price"
    /\ Reason(UnknownProtection) = "unknown-protection"

ActiveCounterexampleNoMatch ==
    /\ Classify(ActiveFirewall) = "no-match"
    /\ Classify(MissingFirewallAssociations) = "not-assessed"
    /\ Classify(AttachedFirewallHint) = "no-match"
    /\ Reason(AttachedFirewallHint) = "active-counterexample"
    /\ Classify(MissingFirewallAssociations) = "not-assessed"
    /\ Classify(ActiveAccelerator) = "no-match"
    /\ Reason(ActiveFirewall) = "active-counterexample"
    /\ Reason(ActiveAccelerator) = "active-counterexample"
    /\ Savings(ActiveFirewall) = "unknown"
    /\ Savings(ActiveAccelerator) = "unknown"

ThresholdEitherSide ==
    /\ \A amount \in AmountDomain :
        amount >= 0 =>
            /\ (Classify([FirewallGood EXCEPT !.amount = amount]) = "priced"
                <=> amount >= Threshold)
            /\ (Classify([FirewallGood EXCEPT !.amount = amount]) = "below-threshold"
                <=> amount > 0 /\ amount < Threshold)
            /\ (Classify([FirewallGood EXCEPT !.amount = amount]) = "credible-zero"
                <=> amount = 0)
    /\ Savings(Below) = "unknown"
    /\ Savings(Exact) = 100
    /\ Savings(Above) = 101
    /\ Savings(Zero) = "unknown"
    /\ ComponentPresent(Zero)

PricedComponentBound ==
    /\ \A result \in ResultDomain :
        result.class = "priced" =>
            /\ result.component
            /\ result.savings = result.amount
            /\ result.amount >= Threshold
            /\ result.subject # ""
            /\ result.interval = "valid"
            /\ result.unit = "valid"
            /\ result.source = "valid"
            /\ result.provenance = "valid"
            /\ result.price = "valid"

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
            consumer_history[index] = ConsumerResultFromInput(Calls[index])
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
        /\ output.class = "priced"
        /\ output.guidance = "allowed"
        /\ output.savings >= Threshold
        /\ output.key # ""

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1] = history[2]
    /\ history[3] = history[4]
    /\ history[1].class = "priced"
    /\ history[3].class = "priced"
    /\ public_result = history[4]
    /\ consumer_result = ConsumerResult(public_result)
    /\ consumer_history = ConsumerProjection(history)
    /\ publication = {ConsumerResult(Result(FirewallGood)), ConsumerResult(Result(AcceleratorGood))}

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 14
    /\ history[1].class = "priced"
    /\ history[2].reason = "missing-interval"
    /\ history[3].class = "priced"
    /\ history[4].reason = "active-counterexample"
    /\ history[5].class = "priced"
    /\ history[6].reason = "missing-scope"
    /\ history[7].class = "priced"
    /\ history[8].reason = "active-counterexample"
    /\ history[9].class = "priced"
    /\ history[10].reason = "active-counterexample"
    /\ history[11].class = "priced"
    /\ history[12].reason = "missing-scope"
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
    /\ history[1].savings = "unknown"
    /\ history[2].savings = 100
    /\ history[3].savings = 101
    /\ history[4].guidance = "blocked"
    /\ history[5].class = "credible-zero"
    /\ history[5].savings = "unknown"
    /\ history[5].component
    /\ publication = {ConsumerResult(Result(Above))}

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
