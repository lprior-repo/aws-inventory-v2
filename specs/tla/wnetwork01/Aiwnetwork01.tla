---- MODULE Aiwnetwork01 ----
EXTENDS Naturals, FiniteSets

CONSTANTS Nil

Checks == {"EIP", "NAT"}
Kinds == {"ElasticIp", "NatGateway"}
Signals == {"Unassociated", "Associated", "ZeroRoutes", "PositiveRoutes", "Missing"}
Intervals == {"Present", "Missing"}
Scopes == {"Complete", "Partial", "Missing"}
Protections == {"Unprotected", "Protected", "RetentionBlocked"}
Counterexamples == {"ObservedNone", "Active", "Missing"}
PriceStates == {"Priced", "Unpriced", "Missing"}
PriceInstants == {"Matching", "Forged", "Missing"}
Statuses == {"NoMatch", "Unknown", "Protected", "NotAssessed", "BelowThreshold", "Priced"}
Reasons == {"MissingInterval", "MissingScope", "MissingSignal", "MissingActive", "PriceInstantMismatch", "PriceUnavailable", "None"}
Amounts == {0, 49999999, 50000000, 50000001, 449999999, 450000000, 450000001}

Input == [
    check: Checks,
    kind: Kinds,
    signal: Signals,
    interval: Intervals,
    scope: Scopes,
    active: Counterexamples,
    protection: Protections,
    price_instant: PriceInstants,
    price: PriceStates,
    amount: Amounts
]

ValidEip == [check |-> "EIP", kind |-> "ElasticIp", signal |-> "Unassociated",
    interval |-> "Present", scope |-> "Complete", active |-> "ObservedNone",
    protection |-> "Unprotected", price_instant |-> "Matching", price |-> "Priced", amount |-> 50000000]
ValidNat == [check |-> "NAT", kind |-> "NatGateway", signal |-> "ZeroRoutes",
    interval |-> "Present", scope |-> "Complete", active |-> "ObservedNone",
    protection |-> "Unprotected", price_instant |-> "Matching", price |-> "Priced", amount |-> 450000000]
MissingInterval == [ValidEip EXCEPT !.interval = "Missing"]
MissingScope == [ValidNat EXCEPT !.scope = "Missing"]
ActiveEip == [ValidEip EXCEPT !.active = "Active"]
MissingActiveEip == [ValidEip EXCEPT !.active = "Missing"]
MissingSignal == [ValidEip EXCEPT !.signal = "Missing"]
MissingNatSignal == [ValidNat EXCEPT !.signal = "Missing"]
BelowEip == [ValidEip EXCEPT !.amount = 49999999]
AboveEip == [ValidEip EXCEPT !.amount = 50000001]
BelowNat == [ValidNat EXCEPT !.amount = 449999999]
ProtectedEip == [ValidEip EXCEPT !.protection = "RetentionBlocked"]
UnpricedNat == [ValidNat EXCEPT !.price = "Unpriced"]
MissingPriceEip == [ValidEip EXCEPT !.price = "Missing"]
ForgedInstantEip == [ValidEip EXCEPT !.price_instant = "Forged"]
WrongKind == [ValidNat EXCEPT !.kind = "ElasticIp"]
Inputs == {ValidEip, ValidNat, MissingInterval, MissingScope, MissingSignal, MissingNatSignal, MissingActiveEip,
    ActiveEip, BelowEip, AboveEip, BelowNat, ProtectedEip, UnpricedNat, MissingPriceEip,
    ForgedInstantEip, WrongKind}

Threshold(check) == IF check = "EIP" THEN 50000000 ELSE 450000000

Decision == [
    status: Statuses,
    check: Checks,
    reason: Reasons,
    savings: Amounts \union {Nil}
]

Result(i) ==
    IF (i.check = "EIP" /\ i.kind /= "ElasticIp")
        \/ (i.check = "NAT" /\ i.kind /= "NatGateway") THEN
        [status |-> "NoMatch", check |-> i.check, reason |-> "None", savings |-> Nil]
    ELSE IF i.interval = "Missing" THEN
        [status |-> "Unknown", check |-> i.check, reason |-> "MissingInterval", savings |-> Nil]
    ELSE IF i.scope /= "Complete" THEN
        [status |-> "Unknown", check |-> i.check, reason |-> "MissingScope", savings |-> Nil]
    ELSE IF (i.check = "EIP" /\ i.signal = "Missing")
        \/ (i.check = "NAT" /\ i.signal = "Missing") THEN
        [status |-> "Unknown", check |-> i.check, reason |-> "MissingSignal", savings |-> Nil]
    ELSE IF (i.check = "EIP" /\ i.signal /= "Unassociated")
        \/ (i.check = "NAT" /\ i.signal /= "ZeroRoutes") THEN
        [status |-> "NoMatch", check |-> i.check, reason |-> "None", savings |-> Nil]
    ELSE IF i.active = "Missing" THEN
        [status |-> "Unknown", check |-> i.check, reason |-> "MissingActive", savings |-> Nil]
    ELSE IF i.active = "Active" THEN
        [status |-> "NoMatch", check |-> i.check, reason |-> "None", savings |-> Nil]
    ELSE IF i.protection /= "Unprotected" THEN
        [status |-> "Protected", check |-> i.check, reason |-> "None", savings |-> Nil]
    ELSE IF i.price_instant /= "Matching" THEN
        [status |-> "Unknown", check |-> i.check, reason |-> "PriceInstantMismatch", savings |-> Nil]
    ELSE IF i.price = "Missing" THEN
        [status |-> "NotAssessed", check |-> i.check, reason |-> "PriceUnavailable", savings |-> Nil]
    ELSE IF i.price = "Unpriced" THEN
        [status |-> "NotAssessed", check |-> i.check, reason |-> "None", savings |-> Nil]
    ELSE IF i.amount < Threshold(i.check) THEN
        [status |-> "BelowThreshold", check |-> i.check, reason |-> "None", savings |-> 0]
    ELSE
        [status |-> "Priced", check |-> i.check, reason |-> "None", savings |-> i.amount]

VARIABLES input, result, published, generation
vars == <<input, result, published, generation>>

Init ==
    /\ input = ValidEip
    /\ result = Nil
    /\ published = FALSE
    /\ generation = 0

Evaluate(i) ==
    /\ i \in Inputs
    /\ generation < 4
    /\ input' = i
    /\ result' = Result(i)
    /\ published' = (Result(i).status = "Priced")
    /\ generation' = generation + 1

RemoveRequiredField ==
    LET removed == [input EXCEPT !.interval = "Missing"]
    IN
    /\ input.interval /= "Missing"
    /\ generation < 4
    /\ input' = removed
    /\ result' = Result(removed)
    /\ published' = (Result(removed).status = "Priced")
    /\ generation' = generation + 1

Recover ==
    /\ input.interval = "Missing"
    /\ generation < 4
    /\ input' = ValidEip
    /\ result' = Nil
    /\ published' = FALSE
    /\ generation' = generation + 1

Terminal == generation = 4 /\ UNCHANGED vars
Next == (\E i \in Inputs: Evaluate(i)) \/ RemoveRequiredField \/ Recover \/ Terminal
Spec == Init /\ [][Next]_vars

GenerationBound == generation \in 0..4

TypeOK ==
    /\ input \in Input
    /\ result = Nil \/ result \in Decision
    /\ published \in BOOLEAN
    /\ generation \in 0..4

Safety ==
    /\ result /= Nil => result.check = input.check
    /\ result /= Nil /\ result.status \in {"Unknown", "NoMatch", "Protected", "NotAssessed"}
        => result.savings = Nil
    /\ result /= Nil /\ result.status = "BelowThreshold" => result.savings = 0
    /\ result /= Nil /\ result.status = "Priced" => result.savings >= Threshold(input.check)

NoStaleSuccess ==
    published => /\ result /= Nil
                /\ result.status = "Priced"
                /\ input.interval = "Present"
                /\ input.scope = "Complete"
                /\ input.active = "ObservedNone"
                /\ ((input.check = "EIP" /\ input.signal = "Unassociated")
                    \/ (input.check = "NAT" /\ input.signal = "ZeroRoutes"))
                /\ input.price_instant = "Matching"
                /\ result.savings >= Threshold(input.check)

HappyWitness ==
    result /= Nil /\ result.status = "Priced" /\ published
    /\ ((input.check = "EIP" /\ result.check = "EIP" /\ result.savings = 50000000)
        \/ (input.check = "NAT" /\ result.check = "NAT" /\ result.savings = 450000000))
FailureWitness ==
    (result /= Nil /\ result.status = "Unknown" /\ result.reason = "MissingInterval"
        /\ result.savings = Nil /\ ~published)
    \/ (result /= Nil /\ result.status = "NoMatch" /\ input.active = "Active" /\ ~published)
    \/ (result /= Nil /\ result.status = "Unknown" /\ result.reason = "MissingActive"
        /\ result.savings = Nil /\ ~published)
    \/ (result /= Nil /\ result.status = "Unknown" /\ result.reason = "PriceInstantMismatch"
        /\ input.price_instant = "Forged" /\ result.savings = Nil /\ ~published)
    \/ (result /= Nil /\ result.status = "Unknown" /\ result.reason = "MissingSignal"
        /\ input.check = "NAT" /\ input.signal = "Missing" /\ result.savings = Nil /\ ~published)
EdgeWitness ==
    result /= Nil /\ result.status = "BelowThreshold" /\ result.savings = 0 /\ ~published

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

\* Rust refinement: Evaluate(i) is wnetwork01::classify/assess_deployed;
\* RemoveRequiredField and Recover are consecutive consumer calls. The model
\* intentionally excludes AWS I/O, parser behavior, and the p06 rate lookup.
====
