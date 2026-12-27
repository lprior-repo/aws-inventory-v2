---- MODULE AssessmentAiwnetwork05 ----
EXTENDS Integers, Naturals, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwnetwork05"
IpamID == "network.unassociated_ipam_allocation_cost"
EndpointID == "network.orphaned_interface_endpoint"
IDs == {IpamID, EndpointID}
Missing == "missing"
MissingInterval == [start |-> -1, end |-> -1, asOf |-> -1]
MissingNumber == -1
MissingScope == "missing-scope"
Hour == 3600
Lookback == 2592000
Threshold == 1000000

ValidInterval(input) ==
    IF input.interval = MissingInterval
    THEN FALSE
    ELSE LET duration == input.interval.end - input.interval.start
             age == input.interval.asOf - input.interval.end
         IN /\ duration > 0
            /\ duration % Hour = 0
            /\ (input.id = IpamID \/ duration <= Lookback)
            /\ age >= 0
            /\ age <= Lookback

IpamDurationProven(input) ==
    /\ input.interval # MissingInterval
    /\ input.interval.end - input.interval.start > Lookback

ValidPriceScope(input) ==
    /\ input.pricePartition = input.partition
    /\ input.priceRegion = input.region

ValidPriceInterval(input) ==
    IF input.interval = MissingInterval
    THEN FALSE
    ELSE /\ input.priceEffectiveStart <= input.priceQueriedAt
         /\ input.priceQueriedAt <= input.interval.start
         /\ IF input.priceEffectiveEnd = MissingNumber
            THEN TRUE
            ELSE /\ input.priceQueriedAt < input.priceEffectiveEnd
                 /\ input.interval.end <= input.priceEffectiveEnd

Hours(input) ==
    IF ValidInterval(input)
    THEN (input.interval.end - input.interval.start) \div Hour
    ELSE 0

Amount(input) ==
    IF /\ ValidInterval(input)
       /\ ValidPriceInterval(input)
       /\ ValidPriceScope(input)
       /\ input.price \in Nat
       /\ input.quantity \in Nat
    THEN input.quantity * Hours(input) * input.price
    ELSE 0

Interval == [start |-> 0, end |-> Hour, asOf |-> Hour]
IpamInterval == [start |-> 0, end |-> Lookback + Hour, asOf |-> Lookback + Hour]
IpamValid ==
    [id |-> IpamID,
     account |-> "111111111111",
     subject |-> "ipam-allocation-1",
     kind |-> "ipam-pool-allocation",
     partition |-> "aws",
     region |-> "us-east-1",
     source |-> "ec2:DescribeIpamPoolAllocations",
     interval |-> IpamInterval,
     scope |-> "complete",
     signal |-> "unassociated",
     quantity |-> 1000,
     quantitySubject |-> "ipam-allocation-1",
     unit |-> "address",
     quantitySource |-> "ec2:DescribeIpamPoolAllocations",
     provenance |-> "allocation-cidr",
     price |-> MissingNumber,
     priceUnit |-> "address",
     priceSource |-> "aws-pricing",
     pricePartition |-> "aws",
    priceRegion |-> "us-east-1",
    priceQueriedAt |-> 0,
     priceEffectiveStart |-> 0,
     priceEffectiveEnd |-> MissingNumber,
     active |-> FALSE,
     protected |-> FALSE,
     retention |-> FALSE]
EndpointValid ==
    [id |-> EndpointID,
     account |-> "111111111111",
     subject |-> "endpoint-1",
     kind |-> "vpc-endpoint",
     partition |-> "aws",
     region |-> "us-east-1",
     source |-> "ec2:DescribeVpcEndpoints",
     interval |-> Interval,
     scope |-> "complete",
     signal |-> "zero-enis",
     eniListPresent |-> TRUE,
     quantity |-> 1,
     quantitySubject |-> "endpoint-1",
     unit |-> "endpoint",
     quantitySource |-> "ec2:DescribeVpcEndpoints",
     provenance |-> "endpoint-inventory",
     price |-> 1000000,
     priceUnit |-> "endpoint",
     priceSource |-> "aws-pricing",
     pricePartition |-> "aws",
    priceRegion |-> "us-east-1",
    priceQueriedAt |-> 0,
     priceEffectiveStart |-> 0,
     priceEffectiveEnd |-> MissingNumber,
     active |-> FALSE,
     protected |-> FALSE,
     retention |-> FALSE]

IpamMissingSubject == [IpamValid EXCEPT !.subject = Missing]
IpamMissingInterval == [IpamValid EXCEPT !.interval = MissingInterval]
IpamMissingScope == [IpamValid EXCEPT !.scope = MissingScope]
IpamMissingQuantity == [IpamValid EXCEPT !.quantity = MissingNumber]
EndpointMissingSubject == [EndpointValid EXCEPT !.subject = Missing]
EndpointMissingInterval == [EndpointValid EXCEPT !.interval = MissingInterval]
EndpointMissingScope == [EndpointValid EXCEPT !.scope = MissingScope]
EndpointMissingQuantity == [EndpointValid EXCEPT !.quantity = MissingNumber]
EndpointMissingPrice == [EndpointValid EXCEPT !.price = MissingNumber]
EndpointMissingENIList == [EndpointValid EXCEPT !.eniListPresent = FALSE]
IpamInvalidInterval == [IpamValid EXCEPT !.interval = [start |-> 0, end |-> 0, asOf |-> 0]]
IpamOneHour == [IpamValid EXCEPT !.interval = Interval]
IpamDurationLookbackExact == [IpamValid EXCEPT !.interval = [start |-> 0, end |-> Lookback, asOf |-> Lookback]]
EndpointStaleInterval == [EndpointValid EXCEPT !.interval = [start |-> 0, end |-> Hour, asOf |-> Hour + Lookback + 1]]
EndpointLookbackExact == [EndpointValid EXCEPT !.interval = [start |-> 0, end |-> Hour, asOf |-> Hour + Lookback]]
EndpointDurationLookbackExact == [EndpointValid EXCEPT !.interval = [start |-> 0, end |-> Lookback, asOf |-> Lookback]]
EndpointDurationLookbackOutside == [EndpointValid EXCEPT !.interval = [start |-> 0, end |-> Lookback + Hour, asOf |-> Lookback + Hour]]
IpamActive == [IpamValid EXCEPT !.signal = "associated"]
EndpointActive == [EndpointValid EXCEPT !.signal = "one-eni", !.subject = "endpoint-active", !.quantitySubject = "endpoint-active"]
IpamExact == IpamValid
EndpointExact == EndpointValid
EndpointBelow == [EndpointValid EXCEPT !.price = 999999, !.subject = "endpoint-below", !.quantitySubject = "endpoint-below"]
EndpointAbove == [EndpointValid EXCEPT !.price = 1000001, !.subject = "endpoint-above", !.quantitySubject = "endpoint-above"]
EndpointForeignPrice == [EndpointValid EXCEPT !.priceRegion = "us-west-2"]
IpamConflict == [IpamValid EXCEPT !.scope = "incomplete"]
IpamQuantityDifferent == [IpamValid EXCEPT !.quantity = 2000]
EndpointActiveSameKey == [EndpointValid EXCEPT !.signal = "one-eni"]
EndpointRecovered == [EndpointValid EXCEPT !.subject = "endpoint-recovered", !.quantitySubject = "endpoint-recovered"]
EndpointOtherAccount == [EndpointValid EXCEPT !.account = "222222222222"]
EndpointZero == [EndpointValid EXCEPT !.price = 0, !.subject = "endpoint-zero", !.quantitySubject = "endpoint-zero"]
IpamProtected == [IpamValid EXCEPT !.protected = TRUE]
EndpointRetention == [EndpointValid EXCEPT !.retention = TRUE, !.subject = "endpoint-retention", !.quantitySubject = "endpoint-retention"]
EndpointWrongPriceUnit == [EndpointValid EXCEPT !.priceUnit = "address"]
EndpointFuturePrice == [EndpointValid EXCEPT !.priceQueriedAt = Hour + 1]
EndpointExpiringPrice == [EndpointValid EXCEPT !.interval = [start |-> 0, end |-> 2 * Hour, asOf |-> 2 * Hour], !.priceEffectiveEnd = Hour]
EndpointWrongQuantitySubject == [EndpointValid EXCEPT !.quantitySubject = "another-endpoint"]
IpamQuantityZero == [IpamValid EXCEPT !.quantity = 0]
EndpointQuantityZero == [EndpointValid EXCEPT !.quantity = 0]
EndpointQuantityTwo == [EndpointValid EXCEPT !.quantity = 2]

AllInputs == {
    IpamValid, EndpointValid, EndpointRecovered,
    IpamMissingSubject, IpamMissingInterval, IpamMissingScope, IpamMissingQuantity,
    EndpointMissingSubject, EndpointMissingInterval, EndpointMissingScope,
    EndpointMissingQuantity, EndpointMissingPrice, EndpointMissingENIList,
    EndpointOtherAccount,
    IpamInvalidInterval, IpamOneHour, IpamDurationLookbackExact, EndpointStaleInterval, EndpointLookbackExact,
    EndpointDurationLookbackExact, EndpointDurationLookbackOutside,
    IpamActive, EndpointActive, EndpointActiveSameKey,
    IpamExact, EndpointExact, EndpointBelow, EndpointAbove,
    IpamConflict, IpamQuantityDifferent, EndpointZero, EndpointForeignPrice, IpamProtected,
    EndpointRetention, EndpointWrongPriceUnit, EndpointFuturePrice, EndpointExpiringPrice,
    EndpointWrongQuantitySubject, IpamQuantityZero, EndpointQuantityZero, EndpointQuantityTwo
}

MissingRequired(input) ==
    \/ input.subject = Missing
    \/ input.quantity = MissingNumber
    \/ input.kind = Missing
    \/ input.source = Missing
    \/ input.interval = MissingInterval
    \/ input.scope = MissingScope
    \/ input.signal = Missing
    \/ input.quantitySubject = Missing
    \/ input.unit = Missing
    \/ input.quantitySource = Missing
    \/ input.provenance = Missing
    \/ input.id = EndpointID /\ input.eniListPresent = FALSE

KindMatches(input) ==
    \/ /\ input.id = IpamID
       /\ input.kind = "ipam-pool-allocation"
    \/ /\ input.id = EndpointID
       /\ input.kind = "vpc-endpoint"

SourceMatches(input) ==
    \/ /\ input.id = IpamID
       /\ input.source = "ec2:DescribeIpamPoolAllocations"
    \/ /\ input.id = EndpointID
       /\ input.source = "ec2:DescribeVpcEndpoints"

ProvenanceMatches(input) ==
    \/ /\ input.id = IpamID
       /\ input.unit = "address"
       /\ input.quantitySource = "ec2:DescribeIpamPoolAllocations"
       /\ input.provenance = "allocation-cidr"
    \/ /\ input.id = EndpointID
       /\ input.unit = "endpoint"
       /\ input.quantitySource = "ec2:DescribeVpcEndpoints"
       /\ input.provenance = "endpoint-inventory"

ActiveCounterexample(input) ==
    \/ input.active
    \/ /\ input.id = IpamID
       /\ input.signal = "associated"
    \/ /\ input.id = EndpointID
       /\ input.signal = "one-eni"

ActiveNoMatch(input) ==
    /\ ~MissingRequired(input)
    /\ input.scope = "complete"
    /\ ValidInterval(input)
    /\ KindMatches(input)
    /\ SourceMatches(input)
    /\ input.quantitySubject = input.subject
    /\ ProvenanceMatches(input)
    /\ ActiveCounterexample(input)

SignalMatches(input) ==
    \/ /\ input.id = IpamID
       /\ input.signal = "unassociated"
    \/ /\ input.id = EndpointID
       /\ input.eniListPresent
       /\ input.signal = "zero-enis"

Classification(input) ==
    IF MissingRequired(input)
    THEN "unknown"
    ELSE IF input.scope # "complete"
         THEN "unknown"
         ELSE IF ~ValidInterval(input)
              THEN "unknown"
              ELSE IF ~KindMatches(input) \/ ~SourceMatches(input)
                   THEN "no-match"
                   ELSE IF input.quantity = MissingNumber
                        THEN "unknown"
                   ELSE IF input.quantitySubject # input.subject \/ ~ProvenanceMatches(input)
                        THEN "unknown"
                        ELSE IF ActiveCounterexample(input)
                             THEN "no-match"
                             ELSE IF ~SignalMatches(input)
                                  THEN "no-match"
                                  ELSE IF input.id = IpamID /\ ~IpamDurationProven(input)
                                       THEN "no-match"
                                       ELSE IF input.quantity < 1
                                           \/ /\ input.id = EndpointID
                                              /\ input.quantity # 1
                                       THEN "no-match"
                                       ELSE IF input.protected \/ input.retention
                                                 THEN "excluded"
                                                 ELSE IF input.price = MissingNumber
                                                      THEN "unpriced"
                                                      ELSE IF input.priceUnit # input.unit
                                                              \/ input.priceSource # "aws-pricing"
                                                              \/ ~ValidPriceInterval(input)
                                                              \/ ~ValidPriceScope(input)
                                                           THEN "unknown"
                                                           ELSE IF input.id = IpamID
                                                                THEN "unknown"
                                                                ELSE IF Amount(input) = 0
                                                                     THEN "zero"
                                                                     ELSE IF Amount(input) >= Threshold
                                                                          THEN "priced"
                                                                          ELSE "no-match"

EvidenceAvailable(input) == Classification(input) \in {"priced", "unpriced", "zero", "excluded"}
NoEvidence == [subject |-> Missing, interval |-> MissingInterval, unit |-> Missing, source |-> Missing, provenance |-> Missing, quantity |-> MissingNumber, price |-> MissingNumber, amount |-> MissingNumber]
Evidence(input) ==
    IF EvidenceAvailable(input)
    THEN [subject |-> input.subject,
          interval |-> input.interval,
          unit |-> input.unit,
          source |-> input.quantitySource,
          provenance |-> input.provenance,
          quantity |-> input.quantity,
          price |-> input.price,
          amount |-> IF Classification(input) = "priced" THEN Amount(input)
                     ELSE IF Classification(input) = "zero" THEN 0 ELSE MissingNumber]
    ELSE NoEvidence

Remediation(input) ==
    IF Classification(input) \in {"priced", "unpriced"}
    THEN IF input.id = IpamID THEN "review-release-ipam-allocation" ELSE "review-delete-orphaned-endpoint"
    ELSE "none"

Result(input) ==
    [id |-> input.id,
     classification |-> Classification(input),
     savings |-> IF Classification(input) = "priced" THEN Amount(input) ELSE 0,
     amount |-> IF Classification(input) = "priced" THEN Amount(input)
                ELSE IF Classification(input) = "zero" THEN 0 ELSE MissingNumber,
     evidence |-> Evidence(input),
     remediation |-> Remediation(input),
     input |-> input]

NoInput == [IpamValid EXCEPT !.id = "missing", !.subject = Missing]
NoResult == [id |-> Missing, classification |-> "none", savings |-> 0, amount |-> 0, evidence |-> NoEvidence, remediation |-> "none", input |-> NoInput]
ResultDomain == {NoResult} \cup {Result(input) : input \in AllInputs}

Calls ==
    CASE Scenario = "happy" -> <<IpamValid, IpamValid, EndpointValid>>
      [] Scenario = "failure" -> <<IpamValid, IpamMissingInterval, IpamMissingScope, IpamValid, EndpointValid, EndpointMissingInterval, EndpointRecovered, EndpointActiveSameKey>>
      [] Scenario = "edge" -> <<EndpointExact, EndpointBelow, EndpointActive, IpamProtected, EndpointValid, EndpointMissingInterval, EndpointMissingScope, EndpointRecovered, EndpointActiveSameKey, EndpointMissingQuantity, EndpointMissingPrice, EndpointBelow, EndpointAbove, IpamProtected, EndpointRetention, EndpointMissingPrice, EndpointLookbackExact, EndpointDurationLookbackExact, EndpointDurationLookbackOutside, EndpointMissingENIList>>
CallLimit == Len(Calls)

CallSet(sequence) == {sequence[index] : index \in 1..Len(sequence)}
Key(input) == [id |-> input.id, account |-> input.account, region |-> input.region, resource |-> input.subject]
ItemKey(item) ==
    [id |-> item.id, account |-> item.account, region |-> item.region, resource |-> item.subject]
FirstOccurrence(sequence, index) ==
    \A prior \in 1..(index - 1) : Key(sequence[prior]) # Key(sequence[index])
Conflicting(sequence, input) ==
    /\ input.subject # Missing
    /\ \E other \in CallSet(sequence) : Key(other) = Key(input) /\ other # input
ActiveConflict(sequence, input) ==
    /\ Conflicting(sequence, input)
    /\ \E other \in CallSet(sequence) :
        Key(other) = Key(input) /\ ActiveNoMatch(other)
    /\ \A other \in CallSet(sequence) :
        Key(other) # Key(input) \/ Classification(other) # "unknown"
Unscoped(sequence, input) ==
    \E other \in CallSet(sequence) :
        other.id = input.id /\ other.subject = Missing
Item(input) ==
    [id |-> input.id,
     account |-> input.account,
     region |-> input.region,
     subject |-> input.subject,
     interval |-> Evidence(input).interval,
     unit |-> Evidence(input).unit,
     source |-> Evidence(input).source,
     provenance |-> Evidence(input).provenance,
     amount |-> Evidence(input).amount,
     decision |-> Classification(input),
     savings |-> Result(input).savings,
     remediation |-> Remediation(input),
     evidence |-> Evidence(input)]
ConflictItem(input) ==
    [Item(input) EXCEPT
        !.interval = MissingInterval,
        !.unit = Missing,
        !.source = Missing,
        !.provenance = Missing,
        !.amount = MissingNumber,
        !.decision = "unknown",
        !.savings = 0,
        !.remediation = "none",
        !.evidence = NoEvidence]
NoMatchConflictItem(input) ==
    [ConflictItem(input) EXCEPT !.decision = "no-match"]
ConsumerItem(sequence, index) ==
    IF Conflicting(sequence, sequence[index])
    THEN IF ActiveConflict(sequence, sequence[index])
         THEN NoMatchConflictItem(sequence[index])
         ELSE ConflictItem(sequence[index])
    ELSE Item(sequence[index])
ItemDomain == {Item(input) : input \in AllInputs}
    \cup {ConflictItem(input) : input \in AllInputs}
    \cup {NoMatchConflictItem(input) : input \in AllInputs}
BatchPublication(sequence) ==
    {ConsumerItem(sequence, index) : index \in {i \in 1..Len(sequence) :
        FirstOccurrence(sequence, i)
        /\ (sequence[i].subject = Missing
            \/ ~Unscoped(sequence, sequence[i]))}}

VARIABLES phase, call, public_result, consumer_result, history
vars == <<phase, call, public_result, consumer_result, history>>

Init ==
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = {}
    /\ history = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ history' = Append(history, Calls[call])
    /\ public_result' = Result(Calls[call])
    /\ consumer_result' = BatchPublication(history')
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
    /\ Calls \in Seq(AllInputs)
    /\ Len(Calls) = CallLimit
    /\ public_result \in ResultDomain
    /\ consumer_result \in SUBSET ItemDomain
    /\ history \in Seq(AllInputs)
    /\ Len(history) <= CallLimit

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.id \in IDs
         /\ input.quantity \in Nat \/ input.quantity = MissingNumber
         /\ input.price \in Nat \/ input.price = MissingNumber
         /\ input.partition \in {"aws", "aws-cn", "aws-us-gov"}
         /\ input.region \in STRING
         /\ input.pricePartition \in {"aws", "aws-cn", "aws-us-gov"}
         /\ input.priceRegion \in STRING
         /\ input.priceQueriedAt \in Nat
         /\ input.priceEffectiveStart \in Nat
         /\ input.priceEffectiveEnd \in Nat \/ input.priceEffectiveEnd = MissingNumber
         /\ input.scope \in {"complete", "incomplete", MissingScope}
    /\ \A input \in AllInputs : Result(input).id = input.id

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A index \in 1..Len(history) : history[index] = Calls[index]
    /\ public_result = IF Len(history) = 0 THEN NoResult ELSE Result(history[Len(history)])

ConsumerBoundaryMatchesPublic == consumer_result = BatchPublication(history)

NoUnverifiedPublication ==
    /\ \A input \in AllInputs :
         Classification(input) # "priced" => Result(input).savings = 0
    /\ \A item \in consumer_result :
        ( /\ item.savings = IF item.decision = "priced" THEN item.amount ELSE 0
          /\ (item.decision \in {"unknown", "no-match"} =>
                /\ item.amount = MissingNumber
                /\ item.evidence = NoEvidence
                /\ item.savings = 0)
          /\ (item.decision = "priced" =>
                \E input \in CallSet(history) :
                  /\ item = Item(input)
                  /\ Classification(input) = "priced"
                  /\ ~Conflicting(history, input)
                  /\ ~Unscoped(history, input)
                  /\ item.amount = Amount(input)
                  /\ item.evidence = Evidence(input)) )

NoStaleSuccessfulResult ==
    Len(history) > 0 /\
    Classification(history[Len(history)]) \in {"unknown", "no-match"} =>
        \A item \in consumer_result :
            item.decision = "priced" =>
                /\ Key(history[Len(history)]) # ItemKey(item)
                /\ (history[Len(history)].subject # Missing
                    \/ history[Len(history)].id # item.id)

NoDoubleCounting ==
    \A first, second \in consumer_result :
        (first.id = second.id /\ first.subject = second.subject) => first = second

PositiveIsolation ==
    /\ Result(IpamValid).id = IpamID
    /\ Result(IpamValid).classification = "unpriced"
    /\ Result(IpamValid).savings = 0
    /\ Result(IpamValid).remediation = "review-release-ipam-allocation"
    /\ Result(IpamValid).evidence.subject = "ipam-allocation-1"
    /\ Result(IpamValid).evidence.unit = "address"
    /\ Result(IpamValid).evidence.source = "ec2:DescribeIpamPoolAllocations"
    /\ Result(IpamValid).evidence.provenance = "allocation-cidr"
    /\ Result(IpamValid).evidence.amount = MissingNumber
    /\ Result(EndpointValid).id = EndpointID
    /\ Result(EndpointValid).evidence.subject = "endpoint-1"
    /\ Result(EndpointValid).evidence.unit = "endpoint"
    /\ Result(EndpointValid).evidence.source = "ec2:DescribeVpcEndpoints"
    /\ Result(EndpointValid).evidence.provenance = "endpoint-inventory"
    /\ Result(EndpointValid).evidence.amount = 1000000
    /\ Result(IpamValid).evidence # Result(EndpointValid).evidence

UnknownZeroAndUnpricedAreDistinct ==
    /\ Classification(IpamMissingInterval) = "unknown"
    /\ Classification(EndpointZero) = "zero"
    /\ Classification(IpamQuantityDifferent) = "unpriced"
    /\ Classification(IpamValid) = "unpriced"
    /\ Result(IpamValid).amount = MissingNumber
    /\ Result(IpamValid).remediation = "review-release-ipam-allocation"
    /\ Result(IpamMissingInterval).savings = 0
    /\ Result(EndpointZero).savings = 0
    /\ Result(IpamQuantityDifferent).savings = 0
    /\ Result(IpamMissingInterval).amount = MissingNumber
    /\ Result(EndpointZero).amount = 0
    /\ Result(IpamQuantityDifferent).amount = MissingNumber
    /\ Result(IpamQuantityDifferent).remediation # "none"

ThresholdEitherSide ==
    /\ Amount(EndpointBelow) = 999999
    /\ Amount(EndpointExact) = 1000000
    /\ Amount(EndpointAbove) = 1000001
    /\ Classification(EndpointBelow) = "no-match"
    /\ Classification(EndpointExact) = "priced"
    /\ Classification(EndpointAbove) = "priced"
    /\ Classification(IpamExact) = "unpriced"
    /\ Result(IpamExact).amount = MissingNumber
    /\ Result(IpamExact).savings = 0

IpamDurationGate ==
    /\ Classification(IpamValid) = "unpriced"
    /\ Classification(IpamOneHour) = "no-match"
    /\ Classification(IpamDurationLookbackExact) = "no-match"
    /\ Result(IpamOneHour).savings = 0
    /\ Result(IpamDurationLookbackExact).savings = 0
    /\ Classification(EndpointDurationLookbackOutside) = "unknown"

QuantityThresholdEitherSide ==
    /\ Classification(IpamQuantityZero) = "no-match"
    /\ Classification(IpamQuantityDifferent) = "unpriced"
    /\ Classification(EndpointQuantityZero) = "no-match"
    /\ Classification(EndpointQuantityTwo) = "no-match"
    /\ Classification(EndpointExact) = "priced"
    /\ Result(IpamQuantityZero).savings = 0
    /\ Result(EndpointQuantityZero).savings = 0
    /\ Result(EndpointQuantityTwo).savings = 0

ProtectionBlocksCleanup ==
    /\ Classification(IpamProtected) = "excluded"
    /\ Classification(EndpointRetention) = "excluded"
    /\ Remediation(IpamProtected) = "none"
    /\ Remediation(EndpointRetention) = "none"
    /\ Result(IpamProtected).savings = 0
    /\ Result(EndpointRetention).savings = 0

ActiveConflictWitness ==
    /\ BatchPublication(<<IpamValid, IpamActive>>) = {NoMatchConflictItem(IpamValid)}
    /\ BatchPublication(<<IpamActive, IpamValid>>) = {NoMatchConflictItem(IpamActive)}
    /\ Key(EndpointValid) = Key(EndpointActiveSameKey)
    /\ Key(EndpointForeignPrice) = Key(EndpointActiveSameKey)
    /\ Classification(EndpointActiveSameKey) = "no-match"
    /\ Classification(EndpointForeignPrice) = "unknown"
    /\ Classification(EndpointValid) = "priced"
    /\ BatchPublication(<<EndpointActiveSameKey>>) = {Item(EndpointActiveSameKey)}
    /\ BatchPublication(<<EndpointForeignPrice>>) = {Item(EndpointForeignPrice)}
    /\ BatchPublication(<<EndpointValid>>) = {Item(EndpointValid)}
    /\ BatchPublication(<<EndpointValid, EndpointActiveSameKey>>) =
        {NoMatchConflictItem(EndpointValid)}
    /\ BatchPublication(<<EndpointActiveSameKey, EndpointValid>>) =
        {NoMatchConflictItem(EndpointActiveSameKey)}
    /\ BatchPublication(<<EndpointForeignPrice, EndpointActiveSameKey>>) =
        {ConflictItem(EndpointForeignPrice)}
    /\ BatchPublication(<<EndpointActiveSameKey, EndpointForeignPrice>>) =
        {ConflictItem(EndpointActiveSameKey)}

PriceScopeRecoveryWitness ==
    /\ Classification(EndpointForeignPrice) = "unknown"
    /\ Result(EndpointForeignPrice).savings = 0
    /\ Classification(EndpointValid) = "priced"
    /\ Result(EndpointValid).savings = 1000000
    /\ BatchPublication(<<EndpointForeignPrice>>) = {Item(EndpointForeignPrice)}
    /\ BatchPublication(<<EndpointValid>>) = {Item(EndpointValid)}
    /\ BatchPublication(<<EndpointForeignPrice, EndpointValid>>) =
        {ConflictItem(EndpointForeignPrice)}
    /\ BatchPublication(<<EndpointValid, EndpointForeignPrice>>) =
        {ConflictItem(EndpointValid)}
    /\ BatchPublication(<<EndpointValid, EndpointActiveSameKey>>) =
        {NoMatchConflictItem(EndpointValid)}
    /\ BatchPublication(<<EndpointActiveSameKey, EndpointValid>>) =
        {NoMatchConflictItem(EndpointValid)}

PriceIntervalRecoveryWitness ==
    /\ PriceScopeRecoveryWitness
    /\ Classification(EndpointWrongPriceUnit) = "unknown"
    /\ Classification(EndpointFuturePrice) = "unknown"
    /\ Classification(EndpointExpiringPrice) = "unknown"
    /\ Result(EndpointWrongPriceUnit).savings = 0
    /\ Result(EndpointFuturePrice).savings = 0
    /\ Result(EndpointExpiringPrice).savings = 0
    /\ BatchPublication(<<EndpointWrongPriceUnit>>) = {Item(EndpointWrongPriceUnit)}
    /\ BatchPublication(<<EndpointFuturePrice>>) = {Item(EndpointFuturePrice)}
    /\ BatchPublication(<<EndpointExpiringPrice>>) = {Item(EndpointExpiringPrice)}
    /\ BatchPublication(<<EndpointValid>>) = {Item(EndpointValid)}
    /\ Classification(EndpointValid) = "priced"
    /\ BatchPublication(<<EndpointFuturePrice, EndpointValid>>) =
        {ConflictItem(EndpointFuturePrice)}
    /\ BatchPublication(<<EndpointValid, EndpointFuturePrice>>) =
        {ConflictItem(EndpointValid)}
    /\ BatchPublication(<<EndpointExpiringPrice, EndpointValid>>) =
        {ConflictItem(EndpointExpiringPrice)}
    /\ BatchPublication(<<EndpointValid, EndpointExpiringPrice>>) =
        {ConflictItem(EndpointValid)}
    /\ BatchPublication(<<EndpointWrongPriceUnit, EndpointValid>>) =
        {ConflictItem(EndpointWrongPriceUnit)}
    /\ BatchPublication(<<EndpointValid, EndpointWrongPriceUnit>>) =
        {ConflictItem(EndpointValid)}

RecoveryAndConflictWitness ==
    /\ ActiveConflictWitness
    /\ PriceIntervalRecoveryWitness
    /\ BatchPublication(<<IpamMissingInterval>>) = {Item(IpamMissingInterval)}
    /\ BatchPublication(<<IpamValid>>) = {Item(IpamValid)}
    /\ BatchPublication(<<IpamMissingQuantity, EndpointValid>>) =
        {Item(IpamMissingQuantity), Item(EndpointValid)}
    /\ BatchPublication(<<EndpointValid, IpamMissingQuantity>>) =
        {Item(EndpointValid), Item(IpamMissingQuantity)}
    /\ BatchPublication(<<IpamValid, IpamConflict>>) = {ConflictItem(IpamValid)}
    /\ BatchPublication(<<IpamConflict, IpamValid>>) = {ConflictItem(IpamConflict)}
    /\ BatchPublication(<<IpamQuantityDifferent, IpamValid>>) = {ConflictItem(IpamQuantityDifferent)}
    /\ BatchPublication(<<IpamValid, IpamQuantityDifferent>>) = {ConflictItem(IpamValid)}
    /\ BatchPublication(<<IpamValid, IpamMissingSubject>>) = {Item(IpamMissingSubject)}
    /\ BatchPublication(<<IpamMissingSubject, IpamValid>>) = {Item(IpamMissingSubject)}
    /\ BatchPublication(<<IpamValid, IpamValid>>) = {Item(IpamValid)}
    /\ BatchPublication(<<EndpointMissingInterval>>) = {Item(EndpointMissingInterval)}
    /\ BatchPublication(<<EndpointValid>>) = {Item(EndpointValid)}
    /\ BatchPublication(<<EndpointValid, EndpointMissingInterval>>) = {ConflictItem(EndpointValid)}
    /\ BatchPublication(<<EndpointMissingInterval, EndpointValid>>) = {ConflictItem(EndpointMissingInterval)}
    /\ \A item \in BatchPublication(<<EndpointValid, EndpointMissingInterval>>) :
        item.id # EndpointID \/ (item.decision # "priced" /\ item.savings = 0)
    /\ BatchPublication(<<EndpointActiveSameKey>>) = {Item(EndpointActiveSameKey)}
    /\ BatchPublication(<<EndpointValid, EndpointOtherAccount>>) =
        {Item(EndpointValid), Item(EndpointOtherAccount)}
    /\ BatchPublication(<<EndpointValid, EndpointActiveSameKey>>) = {NoMatchConflictItem(EndpointValid)}
    /\ BatchPublication(<<EndpointActiveSameKey, EndpointValid>>) = {NoMatchConflictItem(EndpointActiveSameKey)}

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ history = <<IpamValid, IpamValid, EndpointValid>>
    /\ public_result = Result(EndpointValid)
    /\ consumer_result = {Item(IpamValid), Item(EndpointValid)}
    /\ Result(IpamValid).classification = "unpriced"
    /\ Result(IpamValid).savings = 0
    /\ Result(IpamValid).amount = MissingNumber
    /\ Result(EndpointValid).classification = "priced"
    /\ Result(EndpointValid).savings = 1000000
    /\ PositiveIsolation

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ history = <<IpamValid, IpamMissingInterval, IpamMissingScope, IpamValid, EndpointValid, EndpointMissingInterval, EndpointRecovered, EndpointActiveSameKey>>
    /\ Result(history[1]).classification = "unpriced"
    /\ Result(history[4]).classification = "unpriced"
    /\ Result(history[5]).classification = "priced"
    /\ Result(history[2]).classification = "unknown"
    /\ Result(history[3]).classification = "unknown"
    /\ Result(history[6]).classification = "unknown"
    /\ Result(history[8]).classification = "no-match"
    /\ Result(history[8]).savings = 0
    /\ Result(history[8]).remediation = "none"
    /\ consumer_result = BatchPublication(history)
    /\ Result(EndpointRecovered).classification = "priced"
    /\ Item(EndpointRecovered) \in consumer_result
    /\ \A item \in consumer_result :
        item.id # EndpointID \/ Key(EndpointValid) # ItemKey(item) \/
        (item.decision # "priced" /\ item.savings = 0)
    /\ public_result = Result(EndpointActiveSameKey)
    /\ public_result.classification = "no-match"
    /\ public_result.savings = 0
    /\ consumer_result = BatchPublication(history)

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ history = <<EndpointExact, EndpointBelow, EndpointActive, IpamProtected, EndpointValid, EndpointMissingInterval, EndpointMissingScope, EndpointRecovered, EndpointActiveSameKey, EndpointMissingQuantity, EndpointMissingPrice, EndpointBelow, EndpointAbove, IpamProtected, EndpointRetention, EndpointMissingPrice, EndpointLookbackExact, EndpointDurationLookbackExact, EndpointDurationLookbackOutside, EndpointMissingENIList>>
    /\ consumer_result = BatchPublication(history)
    /\ Result(EndpointRecovered).classification = "priced"
    /\ Item(EndpointRecovered) \in consumer_result
    /\ \A item \in consumer_result :
        item.id # EndpointID \/ Key(EndpointValid) # ItemKey(item) \/
        (item.decision # "priced" /\ item.savings = 0)
    /\ Result(history[9]).classification = "no-match"
    /\ Result(history[9]).savings = 0
    /\ public_result = Result(EndpointMissingENIList)
    /\ Result(EndpointMissingENIList).classification = "unknown"
    /\ public_result.classification = "unknown"
    /\ public_result.savings = 0
    /\ public_result.amount = MissingNumber
    /\ public_result.remediation = "none"
    /\ Result(history[19]).classification = "unknown"
    /\ Result(history[19]).savings = 0
    /\ Result(history[19]).amount = MissingNumber
    /\ Result(history[20]).classification = "unknown"
    /\ Result(history[20]).savings = 0
    /\ Result(history[20]).amount = MissingNumber
    /\ Classification(history[10]) = "unknown"
    /\ Classification(history[11]) = "unpriced"
    /\ Classification(history[12]) = "no-match"
    /\ Classification(history[13]) = "priced"
    /\ Classification(history[14]) = "excluded"
    /\ Classification(history[15]) = "excluded"
    /\ Classification(history[16]) = "unpriced"
    /\ Classification(history[17]) = "priced"
    /\ Classification(history[18]) = "priced"
    /\ Classification(history[19]) = "unknown"
    /\ Classification(history[20]) = "unknown"
    /\ Classification(EndpointMissingENIList) = "unknown"
    /\ Classification(EndpointMissingQuantity) = "unknown"
    /\ Classification(EndpointMissingPrice) = "unpriced"
    /\ Classification(EndpointLookbackExact) = "priced"
    /\ Classification(EndpointDurationLookbackExact) = "priced"
    /\ Classification(EndpointDurationLookbackOutside) = "unknown"
    /\ Result(history[17]).savings = 1000000
    /\ Result(history[18]).savings = 720000000
    /\ Result(history[19]).savings = 0
    /\ Result(EndpointLookbackExact).savings = 1000000
    /\ Result(EndpointDurationLookbackExact).savings = 720000000
    /\ Result(EndpointDurationLookbackOutside).savings = 0
    /\ Result(history[10]).savings = 0
    /\ Result(history[11]).savings = 0
    /\ Result(history[10]).amount = MissingNumber
    /\ Result(history[11]).amount = MissingNumber
    /\ Result(history[11]).remediation = "review-delete-orphaned-endpoint"
    /\ Classification(EndpointBelow) = "no-match"
    /\ Classification(EndpointAbove) = "priced"
    /\ Result(EndpointBelow).savings = 0
    /\ Result(EndpointAbove).savings = 1000001
    /\ Result(EndpointMissingENIList).savings = 0
    /\ Result(EndpointMissingQuantity).savings = 0
    /\ Result(EndpointMissingPrice).savings = 0
    /\ Result(EndpointMissingENIList).amount = MissingNumber
    /\ Result(EndpointMissingQuantity).amount = MissingNumber
    /\ Result(EndpointMissingPrice).amount = MissingNumber
    /\ Classification(IpamProtected) = "excluded"
    /\ Classification(EndpointRetention) = "excluded"
    /\ Result(IpamProtected).remediation = "none"
    /\ Result(EndpointRetention).remediation = "none"
    /\ ThresholdEitherSide
    /\ QuantityThresholdEitherSide
    /\ RecoveryAndConflictWitness

NotReachedHappy == Scenario # "happy" \/ ~HappyWitness
NotReachedFailure == Scenario # "failure" \/ ~FailureWitness
NotReachedEdge == Scenario # "edge" \/ ~EdgeWitness
====
