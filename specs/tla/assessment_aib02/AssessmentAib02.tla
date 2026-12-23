---- MODULE AssessmentAib02 ----
EXTENDS Integers, Sequences

VARIABLE returns

vars == <<returns>>

Row(number, kind, usage, service, arn, amount) ==
    [rowNumber |-> number, lineItemType |-> kind, usageType |-> usage,
     service |-> service, reservationArn |-> arn, amount |-> amount]

Ec2Row(number, kind, usage, arn, amount) ==
    Row(number, kind, usage, "AmazonEC2", arn, amount)

Reservation(service, resource) == [service |-> service, resource |-> resource]
NoReservation == Reservation("", "")
Ec2Arn == Reservation("ec2", "reserved-instances/b41d1f7f-755b-4808-ae26-835659e08d9e")
TrueUpArn == Reservation("ec2", "reserved-instance-exchange/riex-b41d1f7f-755b-4808-ae26-835659e08d9e")
RdsArn == Reservation("rds", "ri:myreservedinstance")
WildcardArn == [Ec2Arn EXCEPT !.resource = "reserved-instances/*"]

UsageInput == Ec2Row(1, "Usage", "BoxUsage:t3.micro", NoReservation, 12)
CreditInput == Ec2Row(2, "Credit", "BoxUsage:t3.micro", NoReservation, -2)
RefundInput == Ec2Row(3, "Refund", "BoxUsage:t3.micro", NoReservation, -3)
TaxInput == Ec2Row(4, "Tax", "BoxUsage:t3.micro", NoReservation, 5)
FeeInput == Ec2Row(5, "Fee", " RIFee ", NoReservation, 0)
DiscountInput == Ec2Row(6, "Discount", "BoxUsage:t3.micro", NoReservation, -4)
FeeOrdinaryUsageInput == [FeeInput EXCEPT !.usageType = "BoxUsage:t3.micro"]
FeeBoxUsageInput == [FeeOrdinaryUsageInput EXCEPT !.rowNumber = 22]
FeeExactRiUsageInput == [FeeInput EXCEPT !.rowNumber = 23, !.usageType = "RIFee"]
FlatRateSubscriptionInput ==
    Ec2Row(7, "FlatRateSubscription", "BoxUsage:t3.micro", Ec2Arn, 6)
CommitmentInput == Ec2Row(8, "Fee", "BoxUsage:t3.micro", Ec2Arn, 10)
UnknownInput == Ec2Row(9, "UnknownCharge", "RIFee", NoReservation, -5)
MalformedInput == Ec2Row(10, "Fee", "BoxUsage:t3.micro", WildcardArn, 10)
CommitmentFeeInput == Ec2Row(11, "CommitmentFee", "BoxUsage:t3.micro", NoReservation, 2)
RdsCommitmentInput == Row(12, "Fee", "InstanceUsage:db.t3.micro", "AmazonRDS", RdsArn, 3)
MismatchedServiceInput == [RdsCommitmentInput EXCEPT !.rowNumber = 13, !.service = "AmazonEC2"]
ArnServiceCaseInput == [RdsCommitmentInput EXCEPT !.rowNumber = 14, !.reservationArn.service = "RDS"]
RowServiceCaseInput == [RdsCommitmentInput EXCEPT !.rowNumber = 15, !.service = "AmazonRds"]
TrueUpInput == Ec2Row(16, "Fee", "BoxUsage:t3.micro", TrueUpArn, 4)
MissingExchangePrefixInput ==
    [TrueUpInput EXCEPT !.rowNumber = 17,
                        !.reservationArn.resource = "riex-b41d1f7f-755b-4808-ae26-835659e08d9e"]

Ec2AliasInput ==
    [CommitmentInput EXCEPT !.rowNumber = 18,
                            !.service = "Amazon Elastic Compute Cloud - Compute"]
RdsAliasInput ==
    [RdsCommitmentInput EXCEPT !.rowNumber = 19,
                              !.service = "Amazon Relational Database Service"]
TrueUpServiceMismatchInput ==
    [TrueUpInput EXCEPT !.rowNumber = 20, !.service = "AmazonRDS"]
DynamoDbArn == Reservation("dynamodb", "table/orders")
DynamoDbFeeInput ==
    Row(21, "Fee", "BoxUsage:t3.micro", "AmazonDynamoDB", DynamoDbArn, 1)

DynamoCapacity == Row(58, "Fee", "ReadCapacityUnit-Hrs", "AmazonDynamoDB",
    Reservation("dynamodb", "reserved-capacity/438012d3-4052-4cc7-b2e3-8d3372e0e706"), 1)
Discounted == Ec2Row(59, "DiscountedUsage", "BoxUsage:t3.micro", NoReservation, 12)
DiscountedReserved == [Discounted EXCEPT !.rowNumber = 60, !.reservationArn = Ec2Arn]

SingleCall(row) == [adapter |-> "single", rows |-> <<row>>]
BatchCall(rows) == [adapter |-> "batch", rows |-> rows]

VocabularyExamples ==
    << <<"Usage", "usage", "XUsage">>,
       <<"DiscountedUsage", "usage", "XDiscountedUsage">>,
       <<"SavingsPlanCoveredUsage", "usage", "XSavingsPlanCoveredUsage">>,
       <<"Credit", "credit", "XCredit">>,
       <<"Refund", "refund", "XRefund">>,
       <<"Tax", "tax", "XTax">>,
       <<"Fee", "fee", "XFee">>,
       <<"FlatRateSubscription", "fee", "XFlatRateSubscription">>,
       <<"Discount", "discount", "XDiscount">>,
       <<"EdpDiscount", "discount", "XEdpDiscount">>,
       <<"PrivateRateDiscount", "discount", "XPrivateRateDiscount">>,
       <<"BundledDiscount", "discount", "XBundledDiscount">>,
       <<"SavingsPlanNegation", "discount", "XSavingsPlanNegation">>,
       <<"RIFee", "commitment", "XRIFee">>,
       <<"SavingsPlanRecurringFee", "commitment", "XSavingsPlanRecurringFee">>,
       <<"SavingsPlanUpfrontFee", "commitment", "XSavingsPlanUpfrontFee">>,
       <<"CommitmentFee", "commitment", "XCommitmentFee">> >>

VocabularyCalls ==
    [i \in DOMAIN VocabularyExamples |->
        LET example == VocabularyExamples[i]
            last == 23 + 2 * i
        IN BatchCall(<<Ec2Row(last - 1, example[1], "BoxUsage:t3.micro", NoReservation, 1),
                       Ec2Row(last, example[3], "BoxUsage:t3.micro", Ec2Arn, -1)>>)]

UsageCall == BatchCall(<<UsageInput>>)
UnknownCall == BatchCall(<<UnknownInput>>)
CommitmentCall == BatchCall(<<CommitmentInput, CommitmentFeeInput>>)
ReservationCases ==
    <<RdsCommitmentInput, MismatchedServiceInput, RdsCommitmentInput,
      ArnServiceCaseInput, RdsCommitmentInput, RowServiceCaseInput, RdsCommitmentInput,
      Ec2AliasInput, RdsAliasInput, TrueUpInput, TrueUpServiceMismatchInput,
      MissingExchangePrefixInput, TrueUpInput, DynamoDbFeeInput>>

CallsThroughHappy == <<UsageCall, UsageCall>>
CallsThroughFailure == CallsThroughHappy \o <<UnknownCall, UsageCall>>
CallsThroughEdge ==
    CallsThroughFailure
    \o <<BatchCall(<<FlatRateSubscriptionInput, FeeInput, CreditInput, RefundInput,
                     TaxInput, DiscountInput, FeeBoxUsageInput>>),
         CommitmentCall,
         BatchCall(<<CommitmentInput, MalformedInput>>),
         CommitmentCall>>

FeeUsageCalls ==
    <<SingleCall(FeeInput),
      SingleCall(FeeOrdinaryUsageInput),
      BatchCall(<<CommitmentInput, FeeInput>>),
      BatchCall(<<CommitmentInput, FeeOrdinaryUsageInput>>),
      SingleCall(FeeExactRiUsageInput),
      BatchCall(<<CommitmentInput, FeeExactRiUsageInput>>)>>

CUR2Calls == CallsThroughEdge
    \o [i \in DOMAIN ReservationCases |-> SingleCall(ReservationCases[i])]
    \o [i \in DOMAIN ReservationCases |-> BatchCall(<<CommitmentInput, ReservationCases[i]>>)]
    \o VocabularyCalls
    \o <<SingleCall(DynamoCapacity), BatchCall(<<CommitmentInput, DynamoCapacity>>),
         SingleCall(Discounted), SingleCall(DiscountedReserved),
         BatchCall(<<Discounted, DiscountedReserved>>)>>
    \o FeeUsageCalls

ExactServiceMatch(arn, rowService) ==
    CASE arn.resource \in {Ec2Arn.resource, TrueUpArn.resource} ->
           /\ arn.service = "ec2"
           /\ rowService \in {"ec2", "EC2", "AmazonEC2", "Amazon Elastic Compute Cloud",
                              "Amazon Elastic Compute Cloud - Compute"}
      [] arn.resource = RdsArn.resource ->
           /\ arn.service = "rds"
           /\ rowService \in {"rds", "AmazonRDS", "Amazon Relational Database Service"}
      [] OTHER -> FALSE

ReservationEvidence(row) ==
    CASE row.reservationArn = NoReservation -> "absent"
      [] ExactServiceMatch(row.reservationArn, row.service) -> "validated"
      [] OTHER -> "invalid"

AdaptCur2Row(row) ==
    LET evidence == ReservationEvidence(row)
    IN IF evidence = "invalid"
       THEN <<"invalid-reservation", row.rowNumber>>
       ELSE <<"ok", evidence>>

ClassifyCurLine(row, evidence) ==
    CASE row.lineItemType \in {"Usage", "DiscountedUsage", "SavingsPlanCoveredUsage"} -> "usage"
      [] row.lineItemType = "Credit" -> "credit"
      [] row.lineItemType = "Refund" -> "refund"
      [] row.lineItemType = "Tax" -> "tax"
      [] row.lineItemType \in {"Discount", "EdpDiscount", "PrivateRateDiscount",
                               "BundledDiscount", "SavingsPlanNegation"} -> "discount"
      [] row.lineItemType \in {"RIFee", "SavingsPlanRecurringFee", "SavingsPlanUpfrontFee",
                               "CommitmentFee"} -> "commitment"
      [] row.lineItemType = "Fee" -> IF evidence = "validated" THEN "commitment" ELSE "fee"
      [] row.lineItemType \in {"FlatRateSubscription", "FlateRateSubscription"} -> "fee"
      [] OTHER -> "unclassified"

ConsumerReturn(call) ==
    LET rows == call.rows
        adapted == [i \in DOMAIN rows |-> AdaptCur2Row(rows[i])]
        rejected == {i \in DOMAIN rows : adapted[i][1] # "ok"}
    IN IF rejected # {}
       THEN LET first == CHOOSE i \in rejected : \A j \in rejected : i <= j
            IN adapted[first]
            ELSE LET classified == [i \in DOMAIN rows |->
                    <<rows[i].rowNumber, rows[i].lineItemType, rows[i].usageType,
                      ClassifyCurLine(rows[i], adapted[i][2]), rows[i].amount>>]
            IN IF call.adapter = "single"
               THEN <<"ok", classified[1]>>
               ELSE <<"ok", classified>>

ExpectedUnknown ==
    <<"ok", << <<9, "UnknownCharge", "RIFee", "unclassified", -5>> >> >>
ExpectedRiFeeUsage == <<5, "Fee", " RIFee ", "fee", 0>>
ExpectedOrdinaryFeeUsage == <<5, "Fee", "BoxUsage:t3.micro", "fee", 0>>
ExpectedExactRiFeeUsage == <<23, "Fee", "RIFee", "fee", 0>>
ExpectedFeeUsage == <<22, "Fee", "BoxUsage:t3.micro", "fee", 0>>
ExpectedEc2AliasFee == <<18, "Fee", "BoxUsage:t3.micro", "commitment", 10>>
ExpectedRdsAliasFee ==
    <<19, "Fee", "InstanceUsage:db.t3.micro", "commitment", 3>>
ExpectedUsage ==
    <<"ok", << <<1, "Usage", "BoxUsage:t3.micro", "usage", 12>> >> >>
ExpectedEc2Fee == <<8, "Fee", "BoxUsage:t3.micro", "commitment", 10>>
ExpectedRdsFee ==
    <<12, "Fee", "InstanceUsage:db.t3.micro", "commitment", 3>>
ExpectedTrueUpFee == <<16, "Fee", "BoxUsage:t3.micro", "commitment", 4>>
ExpectedCommitment ==
    <<"ok", <<ExpectedEc2Fee,
              <<11, "CommitmentFee", "BoxUsage:t3.micro", "commitment", 2>> >> >>

ExpectedReservationSingles ==
    << <<"ok", ExpectedRdsFee>>,
       <<"invalid-reservation", 13>>,
       <<"ok", ExpectedRdsFee>>,
       <<"invalid-reservation", 14>>,
       <<"ok", ExpectedRdsFee>>,
       <<"invalid-reservation", 15>>,
       <<"ok", ExpectedRdsFee>>,
       <<"ok", ExpectedEc2AliasFee>>,
       <<"ok", ExpectedRdsAliasFee>>,
       <<"ok", ExpectedTrueUpFee>>,
       <<"invalid-reservation", 20>>,
       <<"invalid-reservation", 17>>,
       <<"ok", ExpectedTrueUpFee>>,
       <<"invalid-reservation", 21>> >>

ExpectedReservationBatches ==
    << <<"ok", <<ExpectedEc2Fee, ExpectedRdsFee>> >>,
       <<"invalid-reservation", 13>>,
       <<"ok", <<ExpectedEc2Fee, ExpectedRdsFee>> >>,
       <<"invalid-reservation", 14>>,
       <<"ok", <<ExpectedEc2Fee, ExpectedRdsFee>> >>,
       <<"invalid-reservation", 15>>,
       <<"ok", <<ExpectedEc2Fee, ExpectedRdsFee>> >>,
       <<"ok", <<ExpectedEc2Fee, ExpectedEc2AliasFee>> >>,
       <<"ok", <<ExpectedEc2Fee, ExpectedRdsAliasFee>> >>,
       <<"ok", <<ExpectedEc2Fee, ExpectedTrueUpFee>> >>,
       <<"invalid-reservation", 20>>,
       <<"invalid-reservation", 17>>,
       <<"ok", <<ExpectedEc2Fee, ExpectedTrueUpFee>> >>,
       <<"invalid-reservation", 21>> >>

ExpectedVocabularyReturns ==
    [i \in DOMAIN VocabularyExamples |->
        LET example == VocabularyExamples[i]
            last == 23 + 2 * i
        IN <<"ok", << <<last - 1, example[1], "BoxUsage:t3.micro", example[2], 1>>,
                       <<last, example[3], "BoxUsage:t3.micro", "unclassified", -1>> >> >>]

ExpectedFeeUsageReturns ==
    << <<"ok", ExpectedRiFeeUsage>>,
       <<"ok", ExpectedOrdinaryFeeUsage>>,
       <<"ok", <<ExpectedEc2Fee, ExpectedRiFeeUsage>> >>,
       <<"ok", <<ExpectedEc2Fee, ExpectedOrdinaryFeeUsage>> >>,
       <<"ok", ExpectedExactRiFeeUsage>>,
       <<"ok", <<ExpectedEc2Fee, ExpectedExactRiFeeUsage>> >> >>

ExpectedReturns ==
    << ExpectedUsage,
       ExpectedUsage,
       ExpectedUnknown,
       ExpectedUsage,
       <<"ok", << <<7, "FlatRateSubscription", "BoxUsage:t3.micro", "fee", 6>>,
                   ExpectedRiFeeUsage,
                   <<2, "Credit", "BoxUsage:t3.micro", "credit", -2>>,
                   <<3, "Refund", "BoxUsage:t3.micro", "refund", -3>>,
                   <<4, "Tax", "BoxUsage:t3.micro", "tax", 5>>,
                   <<6, "Discount", "BoxUsage:t3.micro", "discount", -4>>,
                   ExpectedFeeUsage >> >>,
       ExpectedCommitment,
       <<"invalid-reservation", 10>>,
       ExpectedCommitment >>
    \o ExpectedReservationSingles
    \o ExpectedReservationBatches
    \o ExpectedVocabularyReturns
    \o << <<"invalid-reservation", 58>>, <<"invalid-reservation", 58>>,
          <<"ok", <<59, "DiscountedUsage", "BoxUsage:t3.micro", "usage", 12>> >>,
          <<"ok", <<60, "DiscountedUsage", "BoxUsage:t3.micro", "usage", 12>> >>,
          <<"ok", << <<59, "DiscountedUsage", "BoxUsage:t3.micro", "usage", 12>>,
                      <<60, "DiscountedUsage", "BoxUsage:t3.micro", "usage", 12>> >> >> >>
    \o ExpectedFeeUsageReturns

Init == returns = <<>>

ConsumeNext ==
    /\ Len(returns) < Len(CUR2Calls)
    /\ returns' = Append(returns, ConsumerReturn(CUR2Calls[Len(returns) + 1]))

Terminal ==
    /\ Len(returns) = Len(CUR2Calls)
    /\ UNCHANGED vars

Next == ConsumeNext \/ Terminal

Spec == Init /\ [][Next]_vars

Categories == {"usage", "credit", "refund", "tax", "fee", "discount",
               "commitment", "unclassified"}
RowNumbers == 1..60
LineItemTypes == {"UnknownCharge"} \cup
    {VocabularyExamples[i][k] : i \in DOMAIN VocabularyExamples, k \in {1, 3}}
UsageValues == {"BoxUsage:t3.micro", " RIFee ", "RIFee", "InstanceUsage:db.t3.micro"}
ClassifiedRows == RowNumbers \X LineItemTypes \X UsageValues \X Categories \X ((-5)..12)

TypeOK ==
    /\ Len(returns) \in 0..Len(CUR2Calls)
    /\ \A call \in DOMAIN returns :
        LET response == returns[call]
        IN /\ DOMAIN response = 1..2
           /\ IF response[1] = "ok"
              THEN IF CUR2Calls[call].adapter = "single"
                   THEN response[2] \in ClassifiedRows
                   ELSE /\ Len(response[2]) \in 1..7
                        /\ \A i \in DOMAIN response[2] : response[2][i] \in ClassifiedRows
              ELSE /\ response[1] = "invalid-reservation"
                   /\ response[2] \in RowNumbers

ExactReturns ==
    \A call \in DOMAIN returns : returns[call] = ExpectedReturns[call]

ReplayMatches ==
    \A call \in DOMAIN returns :
        \A prior \in 1..(call - 1) :
            CUR2Calls[call] = CUR2Calls[prior] => returns[call] = returns[prior]

ReturnedRows(call, response) ==
    IF call.adapter = "single" THEN <<response[2]>> ELSE response[2]

SourcePreserved ==
    \A callIndex \in DOMAIN returns :
        LET response == returns[callIndex]
        IN response[1] = "ok" =>
            LET source == CUR2Calls[callIndex].rows
                output == ReturnedRows(CUR2Calls[callIndex], response)
            IN /\ Len(output) = Len(source)
               /\ \A i \in DOMAIN source :
                   /\ output[i][1] = source[i].rowNumber
                   /\ output[i][2] = source[i].lineItemType
                   /\ output[i][3] = source[i].usageType
                   /\ output[i][5] = source[i].amount

FeeUsageTextDoesNotPromote ==
    \A callIndex \in (Len(CUR2Calls) - Len(FeeUsageCalls) + 1)..Len(returns) :
        LET call == CUR2Calls[callIndex]
            response == returns[callIndex]
            feeIndex == Len(call.rows)
        IN /\ response[1] = "ok"
           /\ LET rows == ReturnedRows(call, response)
              IN /\ feeIndex \in DOMAIN rows
                 /\ rows[feeIndex][2] = "Fee"
                 /\ rows[feeIndex][3] = call.rows[feeIndex].usageType
                 /\ rows[feeIndex][4] = "fee"

Safety == TypeOK /\ ExactReturns /\ ReplayMatches /\ SourcePreserved
          /\ FeeUsageTextDoesNotPromote

UsageWitness ==
    /\ Len(returns) = Len(CallsThroughHappy)
    /\ CUR2Calls[1] = UsageCall
    /\ CUR2Calls[2] = UsageCall
    /\ returns[1] = ExpectedUsage
    /\ returns[2] = ExpectedUsage
    /\ LET row == ReturnedRows(UsageCall, returns[1])[1]
       IN /\ row[2] = "Usage"
          /\ row[3] = "BoxUsage:t3.micro"
          /\ row[4] = "usage"
    /\ returns[1] = returns[2]
    /\ ExactReturns

UnknownReplayWitness ==
    /\ Len(returns) = Len(CallsThroughFailure)
    /\ returns[2] = ExpectedUsage
    /\ returns[3] = ExpectedUnknown
    /\ returns[4] = ExpectedUsage
    /\ LET row == ReturnedRows(UnknownCall, returns[3])[1]
       IN /\ row[2] = "UnknownCharge"
          /\ row[3] = "RIFee"
          /\ row[4] = "unclassified"
    /\ ExactReturns
    /\ ReplayMatches

EdgeWitness ==
    /\ Len(returns) = Len(CUR2Calls)
    /\ returns[6] = ExpectedCommitment
    /\ returns[5][2][2][2] = "Fee"
    /\ returns[5][2][2][3] = " RIFee "
    /\ returns[5][2][2][4] = "fee"
    /\ returns[7] = <<"invalid-reservation", 10>>
    /\ returns[8] = ExpectedCommitment
    /\ returns[9] = <<"ok", ExpectedRdsFee>>
    /\ returns[16] = <<"ok", ExpectedEc2AliasFee>>
    /\ returns[17] = <<"ok", ExpectedRdsAliasFee>>
    /\ returns[18] = <<"ok", ExpectedTrueUpFee>>
    /\ returns[19] = <<"invalid-reservation", 20>>
    /\ returns[20] = <<"invalid-reservation", 17>>
    /\ returns[21] = <<"ok", ExpectedTrueUpFee>>
    /\ returns[22] = <<"invalid-reservation", 21>>
    /\ returns[30] = <<"ok", <<ExpectedEc2Fee, ExpectedEc2AliasFee>> >>
    /\ returns[31] = <<"ok", <<ExpectedEc2Fee, ExpectedRdsAliasFee>> >>
    /\ returns[32] = <<"ok", <<ExpectedEc2Fee, ExpectedTrueUpFee>> >>
    /\ returns[33] = <<"invalid-reservation", 20>>
    /\ returns[34] = <<"invalid-reservation", 17>>
    /\ returns[35] = <<"ok", <<ExpectedEc2Fee, ExpectedTrueUpFee>> >>
    /\ returns[36] = <<"invalid-reservation", 21>>
    /\ returns[54] = <<"invalid-reservation", 58>>
    /\ returns[55] = <<"invalid-reservation", 58>>
    /\ returns[58][2][1][4] = "usage"
    /\ returns[58][2][2][4] = "usage"
    /\ ExactReturns
    /\ ReplayMatches
    /\ FeeUsageTextDoesNotPromote

NotReachedHappy == ~UsageWitness

NotReachedFailure == ~UnknownReplayWitness

NotReachedEdge == ~EdgeWitness
====
