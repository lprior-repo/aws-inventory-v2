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
FeeInput == Ec2Row(5, "Fee", "RIFee", NoReservation, 0)
DiscountInput == Ec2Row(6, "Discount", "BoxUsage:t3.micro", NoReservation, -4)
FlatRateSubscriptionInput ==
    Ec2Row(7, "FlatRateSubscription", "BoxUsage:t3.micro", Ec2Arn, 6)
CommitmentInput == Ec2Row(8, "Fee", "BoxUsage:t3.micro", Ec2Arn, 10)
UnknownInput == Ec2Row(9, "UnknownCharge", "BoxUsage:t3.micro", NoReservation, -5)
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

SingleCall(row) == [adapter |-> "single", rows |-> <<row>>]
BatchCall(rows) == [adapter |-> "batch", rows |-> rows]

UsageCall == BatchCall(<<UsageInput>>)
CommitmentCall == BatchCall(<<CommitmentInput, CommitmentFeeInput>>)
ReservationCases ==
    <<RdsCommitmentInput, MismatchedServiceInput, RdsCommitmentInput,
      ArnServiceCaseInput, RdsCommitmentInput, RowServiceCaseInput, RdsCommitmentInput,
      TrueUpInput, MissingExchangePrefixInput, TrueUpInput>>

CallsThroughHappy == <<UsageCall, UsageCall>>
CallsThroughFailure == CallsThroughHappy \o <<BatchCall(<<UnknownInput>>), UsageCall>>
CallsThroughEdge ==
    CallsThroughFailure
    \o <<BatchCall(<<FlatRateSubscriptionInput, FeeInput, CreditInput, RefundInput,
                     TaxInput, DiscountInput>>),
         CommitmentCall>>

CUR2Calls ==
    CallsThroughEdge
    \o <<BatchCall(<<CommitmentInput, MalformedInput>>), CommitmentCall>>
    \o [i \in DOMAIN ReservationCases |-> SingleCall(ReservationCases[i])]
    \o [i \in DOMAIN ReservationCases |-> BatchCall(<<CommitmentInput, ReservationCases[i]>>)]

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

ClassifyCurLine(kind, evidence) ==
    CASE kind = "Usage" -> "usage"
      [] kind = "Credit" -> "credit"
      [] kind = "Refund" -> "refund"
      [] kind = "Tax" -> "tax"
      [] kind = "Discount" -> "discount"
      [] kind = "CommitmentFee" -> "commitment"
      [] kind = "Fee" -> IF evidence = "validated" THEN "commitment" ELSE "fee"
      [] kind = "FlatRateSubscription" -> "fee"
      [] OTHER -> "unclassified"

ConsumerReturn(call) ==
    LET rows == call.rows
        adapted == [i \in DOMAIN rows |-> AdaptCur2Row(rows[i])]
        rejected == {i \in DOMAIN rows : adapted[i][1] # "ok"}
    IN IF rejected # {}
       THEN LET first == CHOOSE i \in rejected : \A j \in rejected : i <= j
            IN adapted[first]
       ELSE LET classified == [i \in DOMAIN rows |->
                    <<rows[i].rowNumber, ClassifyCurLine(rows[i].lineItemType, adapted[i][2]),
                      rows[i].amount>>]
            IN IF call.adapter = "single"
               THEN <<"ok", classified[1]>>
               ELSE <<"ok", classified>>

ExpectedUsage == <<"ok", << <<1, "usage", 12>> >> >>
ExpectedEc2Fee == <<8, "commitment", 10>>
ExpectedRdsFee == <<12, "commitment", 3>>
ExpectedTrueUpFee == <<16, "commitment", 4>>
ExpectedCommitment == <<"ok", <<ExpectedEc2Fee, <<11, "commitment", 2>> >> >>

ExpectedReservationReplay(rds, trueUp) ==
    <<rds, <<"invalid-reservation", 13>>,
      rds, <<"invalid-reservation", 14>>,
      rds, <<"invalid-reservation", 15>>,
      rds, trueUp, <<"invalid-reservation", 17>>, trueUp>>

ExpectedReturns ==
    << ExpectedUsage,
       ExpectedUsage,
       <<"ok", << <<9, "unclassified", -5>> >> >>,
       ExpectedUsage,
       <<"ok", << <<7, "fee", 6>>, <<5, "fee", 0>>, <<2, "credit", -2>>,
                   <<3, "refund", -3>>, <<4, "tax", 5>>, <<6, "discount", -4>> >> >>,
       ExpectedCommitment,
       <<"invalid-reservation", 10>>,
       ExpectedCommitment >>
    \o ExpectedReservationReplay(<<"ok", ExpectedRdsFee>>, <<"ok", ExpectedTrueUpFee>>)
    \o ExpectedReservationReplay(<<"ok", <<ExpectedEc2Fee, ExpectedRdsFee>> >>,
                                  <<"ok", <<ExpectedEc2Fee, ExpectedTrueUpFee>> >>)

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
RowNumbers == 1..17
ClassifiedRows == RowNumbers \X Categories \X ((-5)..12)

TypeOK ==
    /\ Len(returns) \in 0..Len(CUR2Calls)
    /\ \A call \in DOMAIN returns :
        LET response == returns[call]
        IN /\ DOMAIN response = 1..2
           /\ IF response[1] = "ok"
              THEN IF CUR2Calls[call].adapter = "single"
                   THEN response[2] \in ClassifiedRows
                   ELSE /\ Len(response[2]) \in 1..6
                        /\ \A i \in DOMAIN response[2] : response[2][i] \in ClassifiedRows
              ELSE /\ response[1] = "invalid-reservation"
                   /\ response[2] \in RowNumbers

ExactReturns ==
    \A call \in DOMAIN returns : returns[call] = ExpectedReturns[call]

ReplayMatches ==
    \A call \in DOMAIN returns :
        \A prior \in 1..(call - 1) :
            CUR2Calls[call] = CUR2Calls[prior] => returns[call] = returns[prior]

Safety == TypeOK /\ ExactReturns /\ ReplayMatches

NotReachedHappy == ~(Len(returns) = Len(CallsThroughHappy) /\ ExactReturns /\ ReplayMatches)

NotReachedFailure == ~(Len(returns) = Len(CallsThroughFailure) /\ ExactReturns /\ ReplayMatches)

NotReachedEdge == ~(Len(returns) = Len(CallsThroughEdge) /\ ExactReturns)
====
