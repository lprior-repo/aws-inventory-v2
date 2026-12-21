---- MODULE AssessmentWnetwork07 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwnetwork07"
Endpoint == "wnetwork07.unreferenced_endpoint"
Address == "wnetwork07.disabled_region_retained_address"
IDs == {Endpoint, Address}
Kinds == {"vpc-endpoint", "public-ipv4"}
Classifications == {"none", "priced", "below-threshold", "unpriced", "no-match", "unknown"}
MissingBool == [present |-> FALSE, value |-> FALSE]
BoolEvidence(value) == [present |-> TRUE, value |-> value]
MissingNumber == -1
ExpectedQuantity == 720
MissingAmount == -1
Amounts == {MissingAmount, 0, 99, 100, 199, 200, 201}
Threshold(id) == IF id = Endpoint THEN 100 ELSE 200
ExpectedKind(id) == IF id = Endpoint THEN "vpc-endpoint" ELSE "public-ipv4"

Evidence(deployed, interval, dependency_scope, refs, region, retained) ==
    [deployed |-> deployed, interval |-> interval, dependency_scope |-> dependency_scope,
     refs |-> refs, region |-> region, retained |-> retained]
CompleteEvidence == Evidence(TRUE, 720, BoolEvidence(TRUE), 0, BoolEvidence(FALSE), BoolEvidence(TRUE))
Charge(quantity, amount, provenance, unpriced) ==
    [quantity |-> quantity, amount |-> amount,
     provenance |-> provenance, unpriced |-> unpriced]
PricedCharge(amount) == Charge(ExpectedQuantity, amount, TRUE, FALSE)
Input(id, kind, ev, charge) ==
    [id |-> id, kind |-> kind, evidence |-> ev, charge |-> charge]

EndpointPriced == Input(Endpoint, "vpc-endpoint", CompleteEvidence, PricedCharge(100))
EndpointBelow == Input(Endpoint, "vpc-endpoint", CompleteEvidence, PricedCharge(99))
EndpointZero == Input(Endpoint, "vpc-endpoint", CompleteEvidence, PricedCharge(0))
EndpointConflict == Input(Endpoint, "vpc-endpoint", CompleteEvidence,
    Charge(ExpectedQuantity, 100, TRUE, TRUE))
EndpointMissingScope ==
    Input(Endpoint, "vpc-endpoint", Evidence(TRUE, 720, MissingBool, 0, BoolEvidence(FALSE), BoolEvidence(TRUE)), PricedCharge(100))
EndpointMissingInterval ==
    Input(Endpoint, "vpc-endpoint", Evidence(TRUE, MissingNumber, BoolEvidence(TRUE), 0, BoolEvidence(FALSE), BoolEvidence(TRUE)), PricedCharge(100))
EndpointActive ==
    Input(Endpoint, "vpc-endpoint", Evidence(TRUE, 720, BoolEvidence(TRUE), 1, BoolEvidence(FALSE), BoolEvidence(TRUE)), PricedCharge(100))
AddressMissingRegion ==
    Input(Address, "public-ipv4", Evidence(TRUE, 720, BoolEvidence(TRUE), 0, MissingBool, BoolEvidence(TRUE)), PricedCharge(200))
AddressMissingRetention ==
    Input(Address, "public-ipv4", Evidence(TRUE, 720, BoolEvidence(TRUE), 0, BoolEvidence(FALSE), MissingBool), PricedCharge(200))
EndpointNoPrice ==
    Input(Endpoint, "vpc-endpoint", CompleteEvidence,
          Charge(ExpectedQuantity, MissingAmount, FALSE, TRUE))
AddressBoundary == Input(Address, "public-ipv4", CompleteEvidence, PricedCharge(200))
AddressBelow == Input(Address, "public-ipv4", CompleteEvidence, PricedCharge(199))
WrongKind == Input(Endpoint, "public-ipv4", CompleteEvidence, PricedCharge(201))
AllInputs == {EndpointPriced, EndpointBelow, EndpointZero, EndpointConflict,
              EndpointMissingScope, EndpointMissingInterval, EndpointActive,
              AddressMissingRegion, AddressMissingRetention, EndpointNoPrice,
              AddressBoundary, AddressBelow, WrongKind}

ChargeClass(input) ==
    IF input.charge.quantity = MissingNumber THEN "unknown"
    ELSE IF input.charge.quantity # ExpectedQuantity THEN "unknown"
    ELSE IF input.charge.amount = MissingAmount /\ input.charge.unpriced THEN "unpriced"
    ELSE IF input.charge.amount = MissingAmount THEN "unknown"
    ELSE IF input.charge.amount # MissingAmount /\ input.charge.unpriced THEN "unknown"
    ELSE IF input.charge.amount < 0 THEN "unknown"
    ELSE IF ~input.charge.provenance THEN "unknown"
    ELSE IF input.charge.amount > 0 /\ input.charge.amount >= Threshold(input.id)
         THEN "priced"
         ELSE "below-threshold"

AddressEvidenceClass(input) ==
    IF ~input.evidence.region.present THEN "unknown"
    ELSE IF input.evidence.region.value THEN "no-match"
    ELSE IF ~input.evidence.retained.present THEN "unknown"
    ELSE IF ~input.evidence.retained.value THEN "no-match"
    ELSE ChargeClass(input)

EvidenceClass(input) ==
    IF input.id = Endpoint THEN
        IF ~input.evidence.dependency_scope.present THEN "unknown"
        ELSE IF input.evidence.refs = MissingNumber THEN "unknown"
        ELSE IF input.evidence.refs > 0 THEN "no-match"
        ELSE ChargeClass(input)
    ELSE AddressEvidenceClass(input)

Classify(input) ==
    IF input.kind # ExpectedKind(input.id) THEN "no-match"
    ELSE IF input.evidence.deployed = MissingBool THEN "unknown"
    ELSE IF ~input.evidence.deployed THEN "no-match"
    ELSE IF input.evidence.interval = MissingNumber THEN "unknown"
    ELSE IF input.evidence.interval # 720 THEN "unknown"
    ELSE EvidenceClass(input)

Savings(input) == IF Classify(input) = "priced" THEN input.charge.amount ELSE 0
Observed(input) ==
    IF Classify(input) \in {"priced", "below-threshold"} THEN input.charge.amount ELSE 0
Result(input) == [classification |-> Classify(input), savings |-> Savings(input),
                  observed |-> Observed(input), input |-> input,
                  assessment_id |-> input.id, assessment_evidence |-> input.evidence]
NoResult == [classification |-> "none", savings |-> 0, observed |-> 0, input |-> WrongKind,
             assessment_id |-> WrongKind.id, assessment_evidence |-> WrongKind.evidence]

Calls ==
    CASE Scenario = "happy" -> <<EndpointPriced, EndpointPriced>>
      [] Scenario = "failure" -> <<EndpointPriced, EndpointMissingInterval,
          EndpointMissingScope, AddressMissingRegion, AddressMissingRetention, EndpointActive>>
      [] Scenario = "edge" -> <<AddressBoundary>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>> ELSE <<>>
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
    /\ public_result.assessment_id \in IDs
    /\ consumer_result.assessment_id \in IDs
    /\ public_result.assessment_evidence \in {i.evidence : i \in AllInputs}
    /\ consumer_result.assessment_evidence \in {i.evidence : i \in AllInputs}
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<>>} \cup {<<n>> : n \in 0..201}

EvidenceGates ==
    /\ \A input \in AllInputs :
         Classify(input) \in {"unknown", "unpriced", "no-match"} =>
            /\ Savings(input) = 0
            /\ Observed(input) = 0
    /\ Classify(EndpointMissingScope) = "unknown"
    /\ Classify(EndpointNoPrice) = "unpriced"
    /\ Savings(EndpointNoPrice) = 0
    /\ Classify(EndpointConflict) = "unknown"
    /\ Savings(EndpointConflict) = 0

Isolation ==
    /\ Classify(WrongKind) = "no-match"
    /\ Savings(WrongKind) = 0
    /\ Classify(EndpointActive) = "no-match"
    /\ Savings(EndpointActive) = 0
    /\ Classify(AddressMissingRegion) = "unknown"
    /\ Savings(AddressMissingRegion) = 0
    /\ Classify(AddressMissingRetention) = "unknown"
    /\ Savings(AddressMissingRetention) = 0
    /\ Classify(EndpointMissingInterval) = "unknown"
    /\ Savings(EndpointMissingInterval) = 0
    /\ Classify(EndpointMissingScope) = "unknown"
    /\ Classify(EndpointPriced) = "priced"
    /\ Classify(AddressBoundary) = "priced"

ThresholdEitherSide ==
    /\ \A input \in AllInputs :
         Classify(input) \in {"priced", "below-threshold"} =>
            /\ (Classify(input) = "priced" <=>
                input.charge.amount > 0 /\ input.charge.amount >= Threshold(input.id))
            /\ (Classify(input) = "below-threshold" <=>
                ~(input.charge.amount > 0 /\ input.charge.amount >= Threshold(input.id)))
    /\ Classify(EndpointBelow) = "below-threshold"
    /\ Classify(EndpointZero) = "below-threshold"
    /\ Classify(EndpointPriced) = "priced"
    /\ Classify(AddressBelow) = "below-threshold"
    /\ Classify(AddressBoundary) = "priced"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

AssessmentBinding ==
    /\ \A input \in AllInputs :
         Result(input).assessment_id = input.id
             /\ Result(input).assessment_evidence = input.evidence

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])
    /\ consumer_result.assessment_id = consumer_result.input.id
    /\ consumer_result.assessment_evidence = consumer_result.input.evidence

NoUnverifiedPublication ==
    /\ (public_result.classification # "priced" => publication = <<>>)
    /\ (public_result.classification = "priced" => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(EndpointPriced)
    /\ history[2] = history[1]
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ history[1].assessment_id = Endpoint
    /\ history[1].assessment_evidence = EndpointPriced.evidence
    /\ consumer_result = history[2]
    /\ publication = <<100>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 6
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ history[2] = Result(EndpointMissingInterval)
    /\ history[2].input.evidence.interval = MissingNumber
    /\ history[2].classification = "unknown"
    /\ history[2].savings = 0
    /\ history[2].assessment_id = Endpoint
    /\ history[2].assessment_evidence = EndpointMissingInterval.evidence
    /\ history[3] = Result(EndpointMissingScope)
    /\ history[3].input.evidence.dependency_scope = MissingBool
    /\ history[3].input.evidence.refs = 0
    /\ history[3].classification = "unknown"
    /\ history[3].savings = 0
    /\ history[3].assessment_id = Endpoint
    /\ history[3].assessment_evidence = EndpointMissingScope.evidence
    /\ history[4] = Result(AddressMissingRegion)
    /\ history[4].input.evidence.region = MissingBool
    /\ history[4].classification = "unknown"
    /\ history[4].savings = 0
    /\ history[4].assessment_id = Address
    /\ history[4].assessment_evidence = AddressMissingRegion.evidence
    /\ history[5] = Result(AddressMissingRetention)
    /\ history[5].input.evidence.retained = MissingBool
    /\ history[5].classification = "unknown"
    /\ history[5].savings = 0
    /\ history[5].assessment_id = Address
    /\ history[5].assessment_evidence = AddressMissingRetention.evidence
    /\ history[6] = Result(EndpointActive)
    /\ history[6].classification = "no-match"
    /\ history[6].savings = 0
    /\ history[6].assessment_id = Endpoint
    /\ history[6].assessment_evidence = EndpointActive.evidence
    /\ public_result = history[6]
    /\ consumer_result = history[6]
    /\ publication = <<>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(AddressBoundary)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 200
    /\ history[1].assessment_id = Address
    /\ history[1].assessment_evidence = history[1].input.evidence
    /\ history[1].input.charge.amount = Threshold(Address)
    /\ consumer_result = history[1]
    /\ publication = <<200>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====
