---- MODULE AssessmentWnetwork07 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "threshold"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwnetwork07"
Endpoint == "wnetwork07.unreferenced_endpoint"
Address == "wnetwork07.disabled_region_retained_address"
IDs == {Endpoint, Address}
Kinds == {"AWS::EC2::VPCEndpoint", "AWS::EC2::VPCEndpointService", "AWS::EC2::EIP"}
Classifications == {"none", "priced", "below-threshold", "unpriced", "no-match", "unknown"}
MissingBool == [present |-> FALSE, value |-> FALSE]
BoolEvidence(value) == [present |-> TRUE, value |-> value]
MissingNumber == -1
ExpectedQuantity == 720
MissingAmount == -1
Amounts == {MissingAmount, 0, 99, 100, 199, 200, 201, 720}
Threshold(id) == IF id = Endpoint THEN 100 ELSE 200
ExpectedKind(id) == IF id = Endpoint THEN "AWS::EC2::VPCEndpoint" ELSE "AWS::EC2::EIP"
Subject(id) == IF id = Endpoint THEN "endpoint-subject" ELSE "address-subject"
PublicationKey(id) == <<Subject(id), id>>
PublicationKeys == {PublicationKey(Endpoint), PublicationKey(Address)}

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

EndpointPriced == Input(Endpoint, "AWS::EC2::VPCEndpoint", CompleteEvidence, PricedCharge(720))
EndpointBoundary == Input(Endpoint, "AWS::EC2::VPCEndpoint", CompleteEvidence, PricedCharge(100))
EndpointBelow == Input(Endpoint, "AWS::EC2::VPCEndpoint", CompleteEvidence, PricedCharge(99))
EndpointZero == Input(Endpoint, "AWS::EC2::VPCEndpoint", CompleteEvidence, PricedCharge(0))
EndpointConflict == Input(Endpoint, "AWS::EC2::VPCEndpoint", CompleteEvidence,
    Charge(ExpectedQuantity, 100, TRUE, TRUE))
EndpointMissingScope ==
    Input(Endpoint, "AWS::EC2::VPCEndpoint", Evidence(TRUE, 720, MissingBool, 0, BoolEvidence(FALSE), BoolEvidence(TRUE)), PricedCharge(100))
EndpointMissingInterval ==
    Input(Endpoint, "AWS::EC2::VPCEndpoint", Evidence(TRUE, MissingNumber, BoolEvidence(TRUE), 0, BoolEvidence(FALSE), BoolEvidence(TRUE)), PricedCharge(100))
EndpointShortInterval ==
    Input(Endpoint, "AWS::EC2::VPCEndpoint", Evidence(TRUE, 1, BoolEvidence(TRUE), 0, BoolEvidence(FALSE), BoolEvidence(TRUE)), PricedCharge(100))
EndpointActive ==
    Input(Endpoint, "AWS::EC2::VPCEndpoint", Evidence(TRUE, 720, BoolEvidence(TRUE), 1, BoolEvidence(FALSE), BoolEvidence(TRUE)), PricedCharge(100))
AddressMissingRegion ==
    Input(Address, "AWS::EC2::EIP", Evidence(TRUE, 720, BoolEvidence(TRUE), 0, MissingBool, BoolEvidence(TRUE)), PricedCharge(200))
AddressMissingRetention ==
    Input(Address, "AWS::EC2::EIP", Evidence(TRUE, 720, BoolEvidence(TRUE), 0, BoolEvidence(FALSE), MissingBool), PricedCharge(200))
EndpointNoPrice ==
    Input(Endpoint, "AWS::EC2::VPCEndpoint", CompleteEvidence,
          Charge(ExpectedQuantity, MissingAmount, FALSE, TRUE))
AddressBoundary == Input(Address, "AWS::EC2::EIP", CompleteEvidence, PricedCharge(200))
AddressBelow == Input(Address, "AWS::EC2::EIP", CompleteEvidence, PricedCharge(199))
WrongKind == Input(Endpoint, "AWS::EC2::EIP", CompleteEvidence, PricedCharge(201))
EndpointServiceWrongKind == Input(Endpoint, "AWS::EC2::VPCEndpointService", CompleteEvidence, PricedCharge(720))
AllInputs == {EndpointPriced, EndpointBoundary, EndpointBelow, EndpointZero, EndpointConflict,
              EndpointMissingScope, EndpointMissingInterval, EndpointShortInterval, EndpointActive,
              AddressMissingRegion, AddressMissingRetention, EndpointNoPrice,
              AddressBoundary, AddressBelow, WrongKind, EndpointServiceWrongKind}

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

ProductionKindMatches(input) == input.kind = ExpectedKind(input.id)

EvidenceClass(input) ==
    IF input.id = Endpoint THEN
        IF ~input.evidence.dependency_scope.present THEN "unknown"
        ELSE IF input.evidence.refs = MissingNumber THEN "unknown"
        ELSE IF input.evidence.refs > 0 THEN "no-match"
        ELSE ChargeClass(input)
    ELSE AddressEvidenceClass(input)

Classify(input) ==
    IF ~ProductionKindMatches(input) THEN "no-match"
    ELSE IF input.evidence.deployed \notin {TRUE, FALSE} THEN "unknown"
    ELSE IF ~input.evidence.deployed THEN "no-match"
    ELSE IF input.evidence.interval = MissingNumber THEN "unknown"
    ELSE IF input.evidence.interval # 720 THEN "unknown"
    ELSE EvidenceClass(input)

Savings(input) == IF Classify(input) = "priced" THEN input.charge.amount ELSE 0
Observed(input) ==
    IF Classify(input) \in {"priced", "below-threshold"} THEN input.charge.amount ELSE 0
Result(input) == [classification |-> Classify(input), savings |-> Savings(input),
                  observed |-> Observed(input), input |-> input,
                  assessment_id |-> input.id, assessment_evidence |-> input.evidence,
                  publication_key |-> PublicationKey(input.id), conflicted |-> FALSE,
                  original_input |-> input, conflict_input |-> input]
ConflictResult(previous, incoming) == [previous EXCEPT
    !.classification = "unknown", !.savings = 0, !.observed = 0, !.conflicted = TRUE,
    !.input = incoming.input, !.assessment_id = incoming.assessment_id,
    !.assessment_evidence = incoming.assessment_evidence,
    !.conflict_input = incoming.input]
ConflictResultDomain == {ConflictResult(Result(i), Result(j)) : i \in AllInputs, j \in AllInputs}
NoResult == [classification |-> "none", savings |-> 0, observed |-> 0, input |-> WrongKind,
             assessment_id |-> WrongKind.id, assessment_evidence |-> WrongKind.evidence,
             publication_key |-> PublicationKey(WrongKind.id), conflicted |-> FALSE,
             original_input |-> WrongKind, conflict_input |-> WrongKind]
EmptyPublication(key) == [NoResult EXCEPT !.publication_key = key]

Calls ==
    CASE Scenario = "happy" -> <<EndpointPriced, EndpointPriced, EndpointMissingScope, EndpointPriced>>
      [] Scenario = "failure" -> <<EndpointPriced, EndpointMissingInterval,
          EndpointMissingScope, AddressMissingRegion, AddressMissingRetention, EndpointActive,
          EndpointServiceWrongKind, EndpointShortInterval>>
      [] Scenario = "edge" -> <<AddressBoundary>>
      [] Scenario = "threshold" -> <<EndpointBoundary>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}
EmptyPublicationDomain == {EmptyPublication(key) : key \in PublicationKeys}
PublicationResultDomain == ResultDomain \cup EmptyPublicationDomain \cup ConflictResultDomain

VARIABLES phase, call, public_result, consumer_result, history, publication, publish_outcomes, publication_history
vars == <<phase, call, public_result, consumer_result, history, publication, publish_outcomes, publication_history>>

Publish(pubState, result) ==
    LET publication_key == result.publication_key
    IN IF pubState[publication_key].classification = "none" THEN
           <<[pubState EXCEPT ![publication_key] = result], "published">>
       ELSE IF pubState[publication_key].conflicted THEN
           IF ~result.conflicted THEN
               <<[pubState EXCEPT ![publication_key] = result], "recovered">>
           ELSE
               <<[pubState EXCEPT ![publication_key] = ConflictResult(pubState[publication_key], result)], "conflict">>
       ELSE IF pubState[publication_key] = result THEN
           <<pubState, "duplicate">>
       ELSE
           <<[pubState EXCEPT ![publication_key] = ConflictResult(pubState[publication_key], result)], "conflict">>

PublicationSavings(pubState) ==
    {pubState[key].savings : key \in {k \in PublicationKeys :
        pubState[k].classification = "priced"}}

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = [key \in PublicationKeys |-> EmptyPublication(key)]
    /\ publish_outcomes = <<>>
    /\ publication_history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ LET published == Publish(publication, result)
             IN /\ publication' = published[1]
                /\ publish_outcomes' = Append(publish_outcomes, published[2])
                /\ publication_history' = Append(publication_history, published[1])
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
    /\ \A input \in AllInputs : input.kind \in Kinds
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ public_result.assessment_id \in IDs
    /\ consumer_result.assessment_id \in IDs
    /\ public_result.publication_key \in PublicationKeys
    /\ consumer_result.publication_key \in PublicationKeys
    /\ publish_outcomes \in Seq({"published", "duplicate", "conflict", "recovered"})
    /\ public_result.assessment_evidence \in {i.evidence : i \in AllInputs}
    /\ consumer_result.assessment_evidence \in {i.evidence : i \in AllInputs}
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in [PublicationKeys -> PublicationResultDomain]
    /\ publication_history \in Seq([PublicationKeys -> PublicationResultDomain])
    /\ Len(publication_history) <= CallLimit

KeyedPublication ==
    /\ Len(publish_outcomes) = Len(history)
    /\ Len(publication_history) = Len(history)
    /\ {key \in PublicationKeys : publication[key].classification # "none"}
         = {history[i].publication_key : i \in 1..Len(history)}
    /\ \A key \in PublicationKeys : publication[key].publication_key = key
    /\ \A key \in PublicationKeys :
        (publication[key].classification = "none" =>
            publication[key].assessment_id = publication[key].input.id)
    /\ \A key \in PublicationKeys :
        (publication[key].classification = "none" =>
            publication[key].assessment_evidence = publication[key].input.evidence)
    /\ \A key \in PublicationKeys :
        (publication[key].conflicted =>
            publication[key].classification = "unknown"
            /\ publication[key].assessment_id = publication[key].input.id
            /\ publication[key].assessment_evidence = publication[key].input.evidence
            /\ publication[key].assessment_id = publication[key].conflict_input.id
            /\ publication[key].assessment_evidence = publication[key].conflict_input.evidence
            /\ publication[key].original_input.id = publication[key].conflict_input.id
            /\ publication[key].original_input.evidence # publication[key].conflict_input.evidence)
    /\ \A key \in PublicationKeys :
        (publication[key].classification # "priced" =>
            publication[key].savings = 0)
    /\ (Len(publish_outcomes) > 0 => publish_outcomes[1] = "published")

EvidenceGates ==
    /\ (\A input \in AllInputs :
         (Classify(input) \in {"unknown", "unpriced", "no-match"} =>
            Savings(input) = 0 /\ Observed(input) = 0))
    /\ Classify(EndpointMissingScope) = "unknown"
    /\ Classify(EndpointNoPrice) = "unpriced"
    /\ Savings(EndpointNoPrice) = 0
    /\ Classify(EndpointConflict) = "unknown"
    /\ Savings(EndpointConflict) = 0

Isolation ==
    /\ Classify(WrongKind) = "no-match"
    /\ Savings(WrongKind) = 0
    /\ ProductionKindMatches(EndpointPriced)
    /\ ProductionKindMatches(AddressBoundary)
    /\ ~ProductionKindMatches(EndpointServiceWrongKind)
    /\ Classify(EndpointServiceWrongKind) = "no-match"
    /\ Savings(EndpointServiceWrongKind) = 0
    /\ Classify(EndpointActive) = "no-match"
    /\ Savings(EndpointActive) = 0
    /\ Classify(AddressMissingRegion) = "unknown"
    /\ Savings(AddressMissingRegion) = 0
    /\ Classify(AddressMissingRetention) = "unknown"
    /\ Savings(AddressMissingRetention) = 0
    /\ Classify(EndpointMissingInterval) = "unknown"
    /\ Savings(EndpointMissingInterval) = 0
    /\ Classify(EndpointShortInterval) = "unknown"
    /\ Savings(EndpointShortInterval) = 0
    /\ Classify(EndpointMissingScope) = "unknown"
    /\ Classify(EndpointPriced) = "priced"
    /\ Classify(AddressBoundary) = "priced"

ThresholdEitherSide ==
    /\ (\A input \in AllInputs :
         (Classify(input) \in {"priced", "below-threshold"} =>
            /\ (Classify(input) = "priced" <=>
                input.charge.amount > 0 /\ input.charge.amount >= Threshold(input.id))
            /\ (Classify(input) = "below-threshold" <=>
                ~(input.charge.amount > 0 /\ input.charge.amount >= Threshold(input.id)))))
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
    /\ \A key \in PublicationKeys :
        publication[key].classification \notin {"priced", "none"} => publication[key].savings = 0
    /\ (phase = "ready" /\ call = 1 => PublicationSavings(publication) = {})

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 4
    /\ history[1] = Result(EndpointPriced)
    /\ history[2] = history[1]
    /\ history[3] = Result(EndpointMissingScope)
    /\ history[4] = history[1]
    /\ history[1].classification = "priced"
    /\ history[1].savings = 720
    /\ history[1].assessment_id = Endpoint
    /\ history[1].assessment_evidence = EndpointPriced.evidence
    /\ publish_outcomes = <<"published", "duplicate", "conflict", "recovered">>
    /\ DOMAIN publication = PublicationKeys
    /\ publication_history[2] = publication_history[1]
    /\ publication_history[3][PublicationKey(Endpoint)].conflicted
    /\ publication_history[3][PublicationKey(Endpoint)].classification = "unknown"
    /\ publication_history[3][PublicationKey(Endpoint)].savings = 0
    /\ publication_history[3][PublicationKey(Endpoint)].original_input = EndpointPriced
    /\ publication_history[3][PublicationKey(Endpoint)].conflict_input = EndpointMissingScope
    /\ publication_history[4][PublicationKey(Endpoint)] = history[4]
    /\ history[3].assessment_id = Endpoint
    /\ publication[PublicationKey(Endpoint)] = history[4]
    /\ history[4] = history[1]
    /\ consumer_result = history[4]
    /\ PublicationSavings(publication) = {720}

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 8
    /\ history[1].classification = "priced"
    /\ history[1].savings = 720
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
    /\ history[7] = Result(EndpointServiceWrongKind)
    /\ history[7].classification = "no-match"
    /\ history[7].savings = 0
    /\ history[7].assessment_id = Endpoint
    /\ history[7].assessment_evidence = EndpointServiceWrongKind.evidence
    /\ history[8] = Result(EndpointShortInterval)
    /\ history[8].input.evidence.interval = 1
    /\ history[8].classification = "unknown"
    /\ history[8].savings = 0
    /\ history[8].assessment_id = Endpoint
    /\ history[8].assessment_evidence = EndpointShortInterval.evidence
    /\ public_result = history[8]
    /\ consumer_result = history[8]
    /\ publication[PublicationKey(Endpoint)].classification = "unknown"
    /\ publication[PublicationKey(Endpoint)].savings = 0
    /\ PublicationSavings(publication) = {}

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
    /\ PublicationSavings(publication) = {200}

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

ThresholdWitness ==
    /\ Scenario = "threshold"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 1
    /\ history[1] = Result(EndpointBoundary)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 100
    /\ history[1].input.charge.amount = Threshold(Endpoint)
    /\ publication[PublicationKey(Endpoint)] = history[1]
    /\ PublicationSavings(publication) = {100}

NotReachedThreshold == ~ThresholdWitness
====
