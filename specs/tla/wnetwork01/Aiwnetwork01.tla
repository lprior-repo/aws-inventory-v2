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
ActiveNat == [ValidNat EXCEPT !.active = "Active"]
PartialActiveNat == [ValidNat EXCEPT !.scope = "Partial", !.active = "Active"]
PartialMissingActiveNat == [ValidNat EXCEPT !.scope = "Partial", !.active = "Missing"]
MissingScopeActiveNat == [ValidNat EXCEPT !.scope = "Missing", !.active = "Active"]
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
    ActiveEip, ActiveNat, PartialActiveNat, PartialMissingActiveNat, MissingScopeActiveNat, BelowEip, AboveEip, BelowNat, ProtectedEip, UnpricedNat, MissingPriceEip,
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
    ELSE IF i.check = "NAT" /\ i.scope /= "Complete" /\ i.active = "Active" THEN
        [status |-> "NoMatch", check |-> i.check, reason |-> "None", savings |-> Nil]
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

VARIABLES input, result, published, generation, seenEipHappy, seenNatHappy
vars == <<input, result, published, generation, seenEipHappy, seenNatHappy>>

Init ==
    /\ input = ValidEip
    /\ result = Nil
    /\ published = FALSE
    /\ generation = 0
    /\ seenEipHappy = FALSE
    /\ seenNatHappy = FALSE

Evaluate(i) ==
    /\ i \in Inputs
    /\ generation < 4
    /\ input' = i
    /\ result' = Result(i)
    /\ published' = (Result(i).status = "Priced")
    /\ seenEipHappy' = (seenEipHappy \/ (i.check = "EIP" /\ Result(i).status = "Priced"
        /\ Result(i).savings = 50000000))
    /\ seenNatHappy' = (seenNatHappy \/ (i.check = "NAT" /\ Result(i).status = "Priced"
        /\ Result(i).savings = 450000000))
    /\ generation' = generation + 1

RemoveRequiredField ==
    LET removed == [input EXCEPT !.interval = "Missing"]
    IN
    /\ input.interval /= "Missing"
    /\ generation < 4
    /\ input' = removed
    /\ result' = Result(removed)
    /\ published' = (Result(removed).status = "Priced")
    /\ seenEipHappy' = seenEipHappy
    /\ seenNatHappy' = seenNatHappy
    /\ generation' = generation + 1

RecoveredInput == IF input.check = "NAT" THEN ValidNat ELSE ValidEip

Recover ==
    /\ input.interval = "Missing"
    /\ generation < 4
    /\ input' = RecoveredInput
    /\ result' = Result(RecoveredInput)
    /\ published' = (result'.status = "Priced")
    /\ seenEipHappy' = (seenEipHappy \/ (RecoveredInput.check = "EIP"
        /\ Result(RecoveredInput).status = "Priced"
        /\ Result(RecoveredInput).savings = 50000000))
    /\ seenNatHappy' = (seenNatHappy \/ (RecoveredInput.check = "NAT"
        /\ Result(RecoveredInput).status = "Priced"
        /\ Result(RecoveredInput).savings = 450000000))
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
    /\ seenEipHappy \in BOOLEAN
    /\ seenNatHappy \in BOOLEAN

CorrectSignal == (input.check = "EIP" /\ input.signal = "Unassociated")
    \/ (input.check = "NAT" /\ input.signal = "ZeroRoutes")

Safety ==
    /\ result /= Nil => result.check = input.check
    /\ input = PartialActiveNat /\ result /= Nil =>
        /\ result.status = "NoMatch"
        /\ result.savings = Nil
        /\ ~published
    /\ input = PartialMissingActiveNat /\ result /= Nil =>
        /\ result.status = "Unknown"
        /\ result.reason = "MissingScope"
        /\ result.savings = Nil
        /\ ~published
    /\ input = MissingScopeActiveNat /\ result /= Nil =>
        /\ result.status = "NoMatch"
        /\ result.savings = Nil
        /\ ~published
    /\ result /= Nil /\ result.status \in {"Unknown", "NoMatch", "Protected", "NotAssessed"}
        => result.savings = Nil
    /\ result /= Nil /\ result.status = "BelowThreshold" => result.savings = 0
    /\ result /= Nil /\ result.status = "Priced" =>
        /\ result.savings = input.amount
        /\ result.savings >= Threshold(input.check)
        /\ input.interval = "Present"
        /\ input.scope = "Complete"
        /\ input.active = "ObservedNone"
        /\ input.protection = "Unprotected"
        /\ input.price_instant = "Matching"
        /\ input.price = "Priced"
        /\ CorrectSignal

NoStaleSuccess ==
    published => /\ result /= Nil
                /\ result.status = "Priced"
                /\ input.interval = "Present"
                /\ input.scope = "Complete"
                /\ input.active = "ObservedNone"
                /\ input.protection = "Unprotected"
                /\ input.price_instant = "Matching"
                /\ input.price = "Priced"
                /\ CorrectSignal
                /\ result.savings = input.amount
                /\ result.savings >= Threshold(input.check)

HappyWitness == seenEipHappy /\ seenNatHappy
EipMissingIntervalWitness == seenEipHappy /\ result /= Nil /\ result.status = "Unknown"
    /\ result.reason = "MissingInterval" /\ input.check = "EIP" /\ result.savings = Nil /\ ~published
EipActiveWitness == seenEipHappy /\ result /= Nil /\ result.status = "NoMatch"
    /\ input.active = "Active" /\ input.check = "EIP" /\ result.savings = Nil /\ ~published
EipMissingActiveWitness == seenEipHappy /\ result /= Nil /\ result.status = "Unknown"
    /\ result.reason = "MissingActive" /\ input.check = "EIP" /\ result.savings = Nil /\ ~published
EipForgedInstantWitness == seenEipHappy /\ result /= Nil /\ result.status = "Unknown"
    /\ result.reason = "PriceInstantMismatch" /\ input.price_instant = "Forged"
    /\ input.check = "EIP" /\ result.savings = Nil /\ ~published
NatFailureWitness == seenNatHappy /\ result /= Nil /\ result.status = "Unknown"
    /\ result.reason = "MissingSignal" /\ input.check = "NAT" /\ input.signal = "Missing"
    /\ result.savings = Nil /\ ~published
MissingScopeWitness == seenNatHappy /\ result /= Nil /\ result.status = "Unknown"
    /\ result.reason = "MissingScope" /\ input.check = "NAT" /\ input.scope = "Missing"
    /\ result.savings = Nil /\ ~published
FailureWitness == EipMissingIntervalWitness \/ EipActiveWitness \/ EipMissingActiveWitness
    \/ EipForgedInstantWitness \/ NatFailureWitness

EdgeWitness ==
    result /= Nil /\ result.status = "BelowThreshold" /\ result.savings = 0 /\ ~published

EipThresholdBoundaryWitness ==
    seenEipHappy /\ result /= Nil /\ input.check = "EIP" /\ input.kind = "ElasticIp"
        /\ input.active = "ObservedNone" /\ input.interval = "Present"
        /\ input.scope = "Complete" /\ input.protection = "Unprotected"
        /\ input.price_instant = "Matching" /\ input.price = "Priced"
        /\ input.amount = 50000000 /\ result.status = "Priced"
        /\ result.savings = 50000000

NatThresholdBoundaryWitness ==
    seenNatHappy /\ result /= Nil /\ input.check = "NAT" /\ input.kind = "NatGateway"
        /\ input.active = "ObservedNone" /\ input.interval = "Present"
        /\ input.scope = "Complete" /\ input.protection = "Unprotected"
        /\ input.price_instant = "Matching" /\ input.price = "Priced"
        /\ input.amount = 450000000 /\ result.status = "Priced"
        /\ result.savings = 450000000

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedMissingScope == ~MissingScopeWitness
NatActiveWitness == seenNatHappy /\ result /= Nil /\ result.status = "NoMatch"
    /\ input.check = "NAT" /\ input.signal = "ZeroRoutes" /\ input.active = "Active" /\ ~published
NotReachedNatActive == ~NatActiveWitness
NotReachedEdge == ~EdgeWitness
NotReachedEipThreshold == ~EipThresholdBoundaryWitness
NotReachedNatThreshold == ~NatThresholdBoundaryWitness

====
