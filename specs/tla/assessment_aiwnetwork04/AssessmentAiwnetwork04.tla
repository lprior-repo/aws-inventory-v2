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
Active(input) ==
    \/ input.check = "firewall" /\ input.signal = "attached"
    \/ input.check = "accelerator" /\ input.signal = "active"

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

FirewallGood == Base("firewall", "fw-1")
AcceleratorGood == Base("accelerator", "accelerator-1")
CrossFirewall == [FirewallGood EXCEPT !.check = "accelerator"]
CrossAccelerator == [AcceleratorGood EXCEPT !.check = "firewall"]
MissingSubject == [FirewallGood EXCEPT !.subject = ""]
MissingInterval == [FirewallGood EXCEPT !.interval = "missing"]
InvalidInterval == [FirewallGood EXCEPT !.interval = "invalid"]
MissingScope == [AcceleratorGood EXCEPT !.scope = "missing"]
PartialScope == [AcceleratorGood EXCEPT !.scope = "partial"]
ActiveFirewall == [FirewallGood EXCEPT !.signal = "attached"]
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
    ActiveFirewall, ActiveAccelerator, Below, Exact, Above, Zero,
    MissingPrice, InvalidPrice, ProtectedAccelerator,
    RetainedAccelerator, UnknownProtection, ZeroAccelerator
}

Outcome(input) ==
    IF input.subject = ""
    THEN [class |-> "not-assessed", reason |-> "missing-subject"]
    ELSE IF input.kind # CheckKind(input.check)
    THEN [class |-> "no-match", reason |-> "ineligible-kind"]
    ELSE IF input.signal = "missing"
    THEN [class |-> "not-assessed", reason |-> "missing-signal"]
    ELSE IF input.signal_kind # CheckKind(input.check)
    THEN [class |-> "no-match", reason |-> "ineligible-kind"]
    ELSE IF input.signal = "unknown"
    THEN [class |-> "not-assessed", reason |-> "unknown-signal"]
    ELSE IF input.signal # ExpectedSignal(input.check)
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
        <<FirewallGood, MissingSubject, FirewallGood, MissingInterval,
          AcceleratorGood, MissingScope, AcceleratorGood, ActiveAccelerator,
          AcceleratorGood, ActiveAccelerator>>
      [] Scenario = "edge" -> <<Below, Exact, Above, ProtectedAccelerator, ZeroAccelerator>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

IsLatest(results, index) ==
    index \in 1..Len(results)
    /\ \A later \in index + 1..Len(results) :
        results[later].key # results[index].key
        \/ results[later].check # results[index].check

ConsumerPublication(results) ==
    {result \in ResultDomain :
        \E index \in 1..Len(results) :
            /\ results[index] = result
            /\ IsLatest(results, index)
            /\ result.class = "priced"
            /\ result.guidance = "allowed"}

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = {}

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ call = Len(history) + 1
    /\ LET result == Result(Calls[call])
           nextHistory == Append(history, result)
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = nextHistory
          /\ publication' = ConsumerPublication(nextHistory)
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \subseteq ResultDomain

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
    /\ Reason(MissingScope) = "missing-scope"
    /\ Reason(PartialScope) = "incomplete-scope"
    /\ Reason(MissingPrice) = "missing-price"
    /\ Reason(UnknownProtection) = "unknown-protection"

ActiveCounterexampleNoMatch ==
    /\ Classify(ActiveFirewall) = "no-match"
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

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A index \in 1..Len(history) : history[index] = Result(Calls[index])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ publication = ConsumerPublication(history)

NoDoubleCount ==
    \A left \in publication, right \in publication :
        left.key = right.key /\ left.check = right.check => left = right

NoUnverifiedPublication ==
    /\ \A result \in publication :
        /\ result.class = "priced"
        /\ result.guidance = "allowed"
        /\ result.component
        /\ result.savings = result.amount
        /\ result.source = "valid"
        /\ result.provenance = "valid"
    /\ ((public_result.class # "priced" \/ public_result.guidance # "allowed") =>
        \A result \in publication :
            result.key # public_result.key \/ result.check # public_result.check)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(history) = 4
    /\ history[1] = history[2]
    /\ history[3] = history[4]
    /\ history[1].class = "priced"
    /\ history[3].class = "priced"
    /\ public_result = history[4]
    /\ consumer_result = history[4]
    /\ publication = {Result(FirewallGood), Result(AcceleratorGood)}

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ Len(history) = 10
    /\ history[1].class = "priced"
    /\ history[2].reason = "missing-subject"
    /\ history[3].class = "priced"
    /\ history[4].reason = "missing-interval"
    /\ history[5].class = "priced"
    /\ history[6].reason = "missing-scope"
    /\ history[7].class = "priced"
    /\ history[8].reason = "active-counterexample"
    /\ history[9].class = "priced"
    /\ history[10].reason = "active-counterexample"
    /\ public_result = history[10]
    /\ consumer_result = history[10]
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
    /\ publication = {Result(Above)}

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
