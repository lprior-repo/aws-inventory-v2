---- MODULE AssessmentP06 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aip06"

NatFeePerHour == 45
BytesFeePerUnit == 9

Claim(hours, address) == [hours |-> hours, address |-> address]

HappyClaims == <<Claim(2, "addr-a"), Claim(1, "addr-a"), Claim(3, "addr-b")>>
FailureClaims == <<Claim(1, "addr-a")>>
EdgeClaims == <<Claim(4, "addr-a"), Claim(4, "addr-a")>>

Calls ==
    CASE Scenario = "happy" -> <<HappyClaims>>
      [] Scenario = "failure" -> <<FailureClaims, FailureClaims>>
      [] Scenario = "edge" -> <<EdgeClaims>>
CallLimit == Len(Calls)

BytesFor(call) ==
    CASE Scenario = "happy" -> [known |-> TRUE, value |-> 0]
      [] Scenario = "failure" -> IF call = 1
          THEN [known |-> TRUE, value |-> 7]
          ELSE [known |-> FALSE, value |-> 0]
      [] Scenario = "edge" -> [known |-> TRUE, value |-> 0]
BytesDomain == {0, 7}


StatusFor(call) ==
    CASE Scenario = "failure" -> IF call = 1 THEN "classified" ELSE "unknown"
      [] Scenario = "happy" -> "classified"
      [] Scenario = "edge" -> "classified"

TrafficFor(call) ==
    [status |-> StatusFor(call),
     amount |-> [known |-> StatusFor(call) = "classified",
                 value |-> IF StatusFor(call) = "classified"
                            THEN BytesFor(call).value * BytesFeePerUnit ELSE 0]]

RECURSIVE GroupMaxFrom(_, _, _, _)
GroupMaxFrom(claims, address, index, current) ==
    IF index > Len(claims)
    THEN current
    ELSE LET claim == claims[index]
         IN IF claim.address = address /\ claim.hours > current
            THEN GroupMaxFrom(claims, address, index + 1, claim.hours)
            ELSE GroupMaxFrom(claims, address, index + 1, current)

GroupMax(claims, address) == GroupMaxFrom(claims, address, 1, 0)

BilledHours(claims) ==
    GroupMax(claims, "addr-a") + GroupMax(claims, "addr-b") + GroupMax(claims, "addr-c")

RECURSIVE ClaimSum(_)
ClaimSum(claims) ==
    IF Len(claims) = 0
    THEN 0
    ELSE (IF claims[1].hours > 0 THEN claims[1].hours ELSE 0) + ClaimSum(Tail(claims))

PriceResult(claims, bytes_qty, traffic) ==
     [claims |-> claims,
     bytes_qty |-> bytes_qty,
     billed_hours |-> BilledHours(claims),
     fixed_fee |-> BilledHours(claims) * NatFeePerHour,
     traffic |-> traffic]

NoResult ==
    [claims |-> <<>>,
     bytes_qty |-> [known |-> FALSE, value |-> 0],
     billed_hours |-> 0,
     fixed_fee |-> 0,
     traffic |-> [status |-> "unknown", amount |-> [known |-> FALSE, value |-> 0]]]

ResultDomain == {NoResult} \cup
    {PriceResult(claims, BytesFor(at_call), TrafficFor(at_call)) :
     claims \in {HappyClaims, FailureClaims, EdgeClaims},
       at_call \in 1..CallLimit}

VARIABLES phase, call, result
vars == <<phase, call, result>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ result = NoResult

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET claims == Calls[call]
           bytes_qty == BytesFor(call)
           traffic == TrafficFor(call)
       IN /\ result' = PriceResult(claims, bytes_qty, traffic)
          /\ IF call < CallLimit
             THEN /\ phase' = "ready"
                  /\ call' = call + 1
             ELSE /\ phase' = "done"
                  /\ call' = call

Terminal ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ result \in ResultDomain
    /\ result.billed_hours \in 0..100
    /\ result.fixed_fee \in 0..5000
    /\ result.traffic.status \in {"classified", "unknown"}
    /\ result.traffic.amount.known \in BOOLEAN
    /\ result.traffic.amount.value \in 0..5000
    /\ result.bytes_qty.known \in BOOLEAN
    /\ result.bytes_qty.value \in BytesDomain

FixedSeparateFromVariable ==
    phase = "done" =>
        /\ result.fixed_fee = result.billed_hours * NatFeePerHour
        /\ (result.traffic.status = "classified" =>
              /\ result.bytes_qty.known
              /\ result.traffic.amount = [known |-> TRUE,
                                           value |-> result.bytes_qty.value * BytesFeePerUnit])
        /\ (result.traffic.status = "unknown" =>
              /\ ~result.traffic.amount.known
              /\ result.traffic.amount.value = 0
              /\ ~result.bytes_qty.known
              /\ result.bytes_qty.value = 0)

NatOneHourFixedFee ==
    (phase = "done" /\ result.billed_hours >= 1) =>
        result.fixed_fee >= NatFeePerHour

SharedCountedOnce ==
    phase = "done" => result.billed_hours <= ClaimSum(result.claims)

NoZeroBytesZeroProcessing ==
    (phase = "done" /\ result.bytes_qty.known /\ result.bytes_qty.value = 0 /\ result.billed_hours >= 1) =>
        result.fixed_fee >= NatFeePerHour

SingleCallResult ==
    phase = "done" =>
        result = PriceResult(Calls[call], BytesFor(call), TrafficFor(call))

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ result.traffic.status = "classified"
    /\ result.billed_hours = 5
    /\ result.fixed_fee = 225
    /\ result.traffic.amount = [known |-> TRUE, value |-> 0]
    /\ result.bytes_qty = [known |-> TRUE, value |-> 0]

FailureFirstCallPublished ==
    (Scenario = "failure" /\ phase = "ready" /\ call = 2) =>
        /\ result.traffic.status = "classified"
        /\ result.bytes_qty = [known |-> TRUE, value |-> 7]
        /\ result.traffic.amount = [known |-> TRUE, value |-> 7 * BytesFeePerUnit]
        /\ result.fixed_fee = NatFeePerHour

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ result.traffic.status = "unknown"
    /\ result.bytes_qty = [known |-> FALSE, value |-> 0]
    /\ result.billed_hours = 1
    /\ result.fixed_fee = NatFeePerHour
    /\ result.traffic.amount = [known |-> FALSE, value |-> 0]
    /\ result.claims = FailureClaims

FailureCallReplacesPreviousResult ==
    (Scenario = "failure" /\ phase = "done") =>
        /\ result.traffic.status = "unknown"
        /\ result.bytes_qty = [known |-> FALSE, value |-> 0]
        /\ result.traffic.amount = [known |-> FALSE, value |-> 0]
        /\ result.fixed_fee = NatFeePerHour

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ result.traffic.status = "classified"
    /\ result.billed_hours = 4
    /\ result.fixed_fee = 180
    /\ result.traffic.amount = [known |-> TRUE, value |-> 0]
    /\ result.bytes_qty = [known |-> TRUE, value |-> 0]

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====