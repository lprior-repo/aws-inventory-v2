---- MODULE AssessmentAib11 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge"}
ASSUME Scenario \in Scenarios

NoReservation == "none"
NoUtilization == <<>>
MaxUtilization == <<100000, 0>>
AboveMax == <<100000, 1>>
ValidReservationArn == "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123"
MalformedReservationArn ==
    "arn:aws:ec2:us-east-1:123456789012:reserved-instances/not-valid"

CommitmentFeeRow ==
    [line_item_type |-> "SavingsPlanRecurringFee",
     row_number |-> 983,
     payment_option |-> "No Upfront",
     reservation_arn |-> NoReservation,
     region |-> "us-east-1",
     service |-> "ec2",
     amount_scaled |-> "12500000000",
     currency |-> "USD"]

RiFeeRow ==
    [CommitmentFeeRow EXCEPT !.line_item_type = "RIFee"]

UpfrontFeeRow ==
    [CommitmentFeeRow EXCEPT !.line_item_type = "SavingsPlanUpfrontFee"]

ReservedFeeRow ==
    [CommitmentFeeRow EXCEPT
        !.line_item_type = "Fee",
        !.reservation_arn = ValidReservationArn]

MalformedReservedFeeRow ==
    [ReservedFeeRow EXCEPT !.reservation_arn = MalformedReservationArn]

CoveredUsageRow ==
    [line_item_type |-> "SavingsPlanCoveredUsage",
     row_number |-> 981,
     payment_option |-> "none",
     reservation_arn |-> NoReservation,
     region |-> "us-east-1",
     service |-> "ec2",
     amount_scaled |-> "0",
     currency |-> "USD"]

UnusedCommitmentRow ==
    [CommitmentFeeRow EXCEPT !.payment_option = "All Upfront", !.amount_scaled = "2500000000"]

NegationRow ==
    [CoveredUsageRow EXCEPT !.line_item_type = "SavingsPlanNegation", !.amount_scaled = "-2500000000"]

UnknownCommitmentRow ==
    [line_item_type |-> "CommitmentFeeX",
     row_number |-> 982,
     payment_option |-> "none",
     reservation_arn |-> NoReservation,
     region |-> "us-east-1",
     service |-> "ec2",
     amount_scaled |-> "25000000000",
     currency |-> "USD"]

Cur2Fields == {"row_number", "line_item_type", "payment_option", "reservation_arn", "region", "service",
               "amount_scaled", "currency"}

UsageKinds == {"Usage", "DiscountedUsage", "SavingsPlanCoveredUsage"}
CreditKinds == {"Credit"}
RefundKinds == {"Refund"}
TaxKinds == {"Tax"}
FeeKinds == {"Fee", "FlatRateSubscription", "FlateRateSubscription"}
DiscountKinds == {"Discount", "EdpDiscount", "PrivateRateDiscount",
                 "BundledDiscount", "SavingsPlanNegation"}
CommitmentKinds == {"RIFee", "SavingsPlanRecurringFee", "SavingsPlanUpfrontFee",
                    "CommitmentFee", "Fee"}

Cur2Row(row) ==
    /\ DOMAIN row = Cur2Fields
    /\ row.row_number \in 981..983
    /\ row.line_item_type \in UsageKinds \cup CreditKinds \cup RefundKinds
                             \cup TaxKinds \cup FeeKinds \cup DiscountKinds
                             \cup CommitmentKinds \cup {"CommitmentFeeX"}
    /\ row.reservation_arn \in {NoReservation, ValidReservationArn,
                                 MalformedReservationArn}
    /\ row.region = "us-east-1"
    /\ row.service = "ec2"
    /\ row.payment_option \in {"none", "No Upfront", "Partial Upfront", "All Upfront", "Unknown"}
    /\ row.amount_scaled \in {"-2500000000", "0", "2500000000", "12500000000", "25000000000"}
    /\ row.currency = "USD"

ValidReservationEvidence(row) ==
    row.reservation_arn = NoReservation
    \/ (row.reservation_arn = ValidReservationArn
        /\ row.region = "us-east-1"
        /\ row.service = "ec2")

ChargeCategory(row) ==
    CASE row.line_item_type \in UsageKinds -> "Usage"
      [] row.line_item_type \in CreditKinds -> "Credit"
      [] row.line_item_type \in RefundKinds -> "Refund"
      [] row.line_item_type \in TaxKinds -> "Tax"
      [] row.line_item_type \in FeeKinds /\ row.line_item_type = "Fee"
           /\ row.reservation_arn # NoReservation -> "Commitment"
      [] row.line_item_type \in FeeKinds -> "Fee"
      [] row.line_item_type \in DiscountKinds -> "Discount"
      [] row.line_item_type \in CommitmentKinds -> "Commitment"
      [] OTHER -> "Unclassified"

ClassifyCurLine(row) == ChargeCategory(row)

ClassifyCommitmentComponent(row, category) ==
    IF row.line_item_type = "SavingsPlanRecurringFee" /\ category = "Commitment"
       /\ row.payment_option = "All Upfront"
    THEN "UnusedCommitment"
    ELSE IF row.line_item_type = "SavingsPlanRecurringFee"
            /\ row.payment_option \notin {"No Upfront", "Partial Upfront"}
    THEN "Unclassified"
    ELSE IF row.line_item_type \in CommitmentKinds /\ category = "Commitment"
    THEN "CommitmentFee"
    ELSE IF row.line_item_type \in {"SavingsPlanCoveredUsage", "DiscountedUsage"} /\ category = "Usage"
    THEN "CoveredUsage"
    ELSE IF row.line_item_type = "SavingsPlanNegation" /\ category = "Discount"
    THEN "CoveredUsageOffset"
    ELSE "Unclassified"

UtilizationEvidence(metadata) ==
    IF metadata = NoUtilization THEN NoUtilization
    ELSE IF (metadata[1] > 0 \/ (metadata[1] = 0 /\ metadata[2] > 0))
            /\ (metadata[1] < MaxUtilization[1] \/ metadata = MaxUtilization)
         THEN metadata ELSE NoUtilization

Call(row, metadata, expected) ==
    [row |-> row,
     utilization_metadata |-> metadata,
     expected |-> expected]

Assessment(component, amount_scaled, currency, utilization) ==
    [component |-> component,
     amount_scaled |-> amount_scaled,
     currency |-> currency,
     utilization |-> utilization]

Outcome(status, reason, evidence) ==
    [status |-> status,
     reason |-> reason,
     rejected_identity |-> <<>>,
     evidence |-> evidence]

Rejected(reason, evidence, rowNumber, kind) ==
    [Outcome("NonSuccess", reason, evidence) EXCEPT !.rejected_identity = <<rowNumber, kind>>]

ExpectedCommitmentFeeEvidence ==
    Assessment("CommitmentFee", "12500000000", "USD", NoUtilization)
ExpectedCoveredUsageEvidence ==
    Assessment("CoveredUsage", "0", "USD", NoUtilization)
ExpectedUnusedCommitmentEvidence ==
    Assessment("UnusedCommitment", "2500000000", "USD", NoUtilization)
ExpectedUnknownCommitmentEvidence ==
    Assessment("Unclassified", "25000000000", "USD", NoUtilization)
ExpectedMalformedReservationEvidence ==
    Assessment("Unclassified", "12500000000", "USD", NoUtilization)
ExpectedKnownOneEvidence ==
    Assessment("CommitmentFee", "12500000000", "USD", <<0, 1>>)
ExpectedKnownMaximumEvidence ==
    Assessment("CommitmentFee", "12500000000", "USD", MaxUtilization)

ExpectedCommitmentFee == Outcome("Success", "None", ExpectedCommitmentFeeEvidence)
ExpectedCoveredUsage == Outcome("Success", "None", ExpectedCoveredUsageEvidence)
ExpectedUnusedCommitment == Outcome("Success", "None", ExpectedUnusedCommitmentEvidence)
ExpectedOffset == Outcome("Success", "None", Assessment("CoveredUsageOffset", "-2500000000", "USD", NoUtilization))
ExpectedUnknownCommitment ==
    Rejected("UnclassifiedCommitment", ExpectedUnknownCommitmentEvidence, 982, "CommitmentFeeX")
ExpectedAmbiguousFee ==
    Rejected("UnclassifiedCommitment", ExpectedMalformedReservationEvidence, 983, "SavingsPlanRecurringFee")
ExpectedMalformedReservation ==
    Rejected("InvalidReservationArn", ExpectedMalformedReservationEvidence, 983, "Fee")
ExpectedKnownOne == Outcome("Success", "None", ExpectedKnownOneEvidence)
ExpectedKnownMaximum == Outcome("Success", "None", ExpectedKnownMaximumEvidence)

AssessCommitmentCharge(call) ==
    LET row == call.row
        category == ClassifyCurLine(row)
        component == IF ValidReservationEvidence(row)
                     THEN ClassifyCommitmentComponent(row, category)
                     ELSE "Unclassified"
        evidence == Assessment(component,
                               row.amount_scaled,
                               row.currency,
                               IF component = "Unclassified" THEN NoUtilization
                               ELSE UtilizationEvidence(call.utilization_metadata))
    IN IF ~ValidReservationEvidence(row)
       THEN Rejected("InvalidReservationArn", evidence, row.row_number, row.line_item_type)
       ELSE IF component = "Unclassified"
            THEN Rejected("UnclassifiedCommitment", evidence, row.row_number, row.line_item_type)
            ELSE Outcome("Success", "None", evidence)

FeeCall == Call(CommitmentFeeRow, NoUtilization, ExpectedCommitmentFee)
RiFeeCall == Call(RiFeeRow, NoUtilization, ExpectedCommitmentFee)
UpfrontFeeCall == Call(UpfrontFeeRow, NoUtilization, ExpectedCommitmentFee)
ReservedFeeCall == Call(ReservedFeeRow, NoUtilization, ExpectedCommitmentFee)
MalformedReservationCall ==
    Call(MalformedReservedFeeRow, NoUtilization, ExpectedMalformedReservation)
CoveredUsageCall == Call(CoveredUsageRow, NoUtilization, ExpectedCoveredUsage)
UnusedCommitmentCall == Call(UnusedCommitmentRow, NoUtilization, ExpectedUnusedCommitment)
UnknownCommitmentCall == Call(UnknownCommitmentRow, NoUtilization, ExpectedUnknownCommitment)

HappyCalls == <<FeeCall, CoveredUsageCall, UnusedCommitmentCall,
                RiFeeCall, UpfrontFeeCall, ReservedFeeCall,
                FeeCall, CoveredUsageCall, UnusedCommitmentCall,
                Call(NegationRow, NoUtilization, ExpectedOffset)>>
FailureCalls == <<FeeCall, UnknownCommitmentCall,
                  MalformedReservationCall, FeeCall>>
EdgeCalls == <<FeeCall,
               Call(CommitmentFeeRow, <<-1, 99999>>, ExpectedCommitmentFee),
               Call(CommitmentFeeRow, <<0, 0>>, ExpectedCommitmentFee),
               Call(CommitmentFeeRow, <<0, 1>>, ExpectedKnownOne),
               Call(CommitmentFeeRow, MaxUtilization, ExpectedKnownMaximum),
               Call(CommitmentFeeRow, AboveMax, ExpectedCommitmentFee),
               Call([CommitmentFeeRow EXCEPT !.payment_option = "none"], <<0, 1>>, ExpectedAmbiguousFee),
               Call([CommitmentFeeRow EXCEPT !.payment_option = "Unknown"], MaxUtilization, ExpectedAmbiguousFee),
               Call([CommitmentFeeRow EXCEPT !.payment_option = "Partial Upfront"], NoUtilization, ExpectedCommitmentFee)>>

Calls == CASE Scenario = "happy" -> HappyCalls
           [] Scenario = "failure" -> FailureCalls
           [] OTHER -> EdgeCalls

ExpectedOutcomes == {ExpectedCommitmentFee, ExpectedCoveredUsage,
                     ExpectedUnusedCommitment, ExpectedOffset, ExpectedUnknownCommitment,
                     ExpectedMalformedReservation, ExpectedAmbiguousFee, ExpectedKnownOne,
                     ExpectedKnownMaximum}
VARIABLES phase, results, published
vars == <<phase, results, published>>

Init ==
    /\ phase = 0
    /\ results = <<>>
    /\ published = <<>>

Advance ==
    /\ phase < Len(Calls)
    /\ LET outcome == AssessCommitmentCharge(Calls[phase + 1])
       IN /\ results' = Append(results, outcome)
          /\ published' = IF outcome.status = "Success"
                          THEN Append(published, outcome)
                          ELSE published
    /\ phase' = phase + 1

Terminal ==
    /\ phase = Len(Calls)
    /\ UNCHANGED vars

Next == Advance \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in 0..Len(Calls)
    /\ results \in Seq(ExpectedOutcomes)
    /\ published \in Seq(ExpectedOutcomes)
    /\ Len(results) = phase
    /\ \A i \in 1..Len(Calls) :
         /\ Cur2Row(Calls[i].row)
         /\ Calls[i].utilization_metadata \in
              {NoUtilization, <<-1, 99999>>, <<0, 0>>, <<0, 1>>, MaxUtilization, AboveMax}
         /\ Calls[i].expected \in ExpectedOutcomes

AssessmentMatchesFixtures ==
    \A i \in 1..phase : results[i] = Calls[i].expected

Contains(sequence, value) ==
    \E i \in 1..Len(sequence) : sequence[i] = value

PublishedMatchesSuccessfulResults ==
    published = SelectSeq(results, LAMBDA result: result.status = "Success")

AmountAndUtilizationPreserved ==
    \A i \in 1..phase :
        /\ results[i].evidence.amount_scaled = Calls[i].row.amount_scaled
        /\ results[i].evidence.currency = Calls[i].row.currency
        /\ results[i].evidence.utilization =
              IF results[i].status = "Success"
              THEN UtilizationEvidence(Calls[i].utilization_metadata)
              ELSE NoUtilization

ThreeComponentsRemainDistinct ==
    Scenario = "happy" /\ phase >= 3 =>
        /\ results[1].status = "Success"
        /\ results[2].status = "Success"
        /\ results[3].status = "Success"
        /\ results[1].evidence.component = "CommitmentFee"
        /\ results[2].evidence.component = "CoveredUsage"
        /\ results[3].evidence.component = "UnusedCommitment"
        /\ results[1].evidence.component # results[2].evidence.component
        /\ results[1].evidence.component # results[3].evidence.component
        /\ results[2].evidence.component # results[3].evidence.component

UnknownCommitmentIsUnclassified ==
    \A i \in 1..phase :
        Calls[i].row.line_item_type = "CommitmentFeeX" =>
            /\ ClassifyCurLine(Calls[i].row) = "Unclassified"
            /\ results[i].status = "NonSuccess"
            /\ results[i].reason = "UnclassifiedCommitment"
            /\ results[i].evidence.component = "Unclassified"
            /\ results[i].evidence.amount_scaled = "25000000000"
            /\ ~Contains(published, results[i])

MalformedReservationIsRejected ==
    \A i \in 1..phase :
        Calls[i].row.reservation_arn = MalformedReservationArn =>
            /\ ~ValidReservationEvidence(Calls[i].row)
            /\ results[i].status = "NonSuccess"
            /\ results[i].reason = "InvalidReservationArn"
            /\ results[i].evidence.component = "Unclassified"
            /\ results[i].evidence.amount_scaled = Calls[i].row.amount_scaled
            /\ ~Contains(published, results[i])

FailureSequenceHasNoStaleAssessment ==
    Scenario = "failure" /\ phase = 4 =>
        /\ results[1] = ExpectedCommitmentFee
        /\ results[2] = ExpectedUnknownCommitment
        /\ results[3] = ExpectedMalformedReservation
        /\ results[4] = ExpectedCommitmentFee
        /\ results[1] = results[4]
        /\ results[2].status = "NonSuccess"
        /\ results[2].evidence.component = "Unclassified"
        /\ ~Contains(published, results[2])
        /\ results[3].status = "NonSuccess"
        /\ ~Contains(published, results[3])
        /\ published = <<ExpectedCommitmentFee, ExpectedCommitmentFee>>

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = 10
    /\ Len(results) = 10
    /\ results[10] = ExpectedOffset
    /\ results[1] = ExpectedCommitmentFee
    /\ results[2] = ExpectedCoveredUsage
    /\ results[3] = ExpectedUnusedCommitment
    /\ results[4] = ExpectedCommitmentFee
    /\ results[5] = ExpectedCommitmentFee
    /\ results[6] = ExpectedCommitmentFee
    /\ results[7] = results[1]
    /\ results[8] = results[2]
    /\ results[9] = results[3]
    /\ results[1].evidence.component # results[2].evidence.component
    /\ results[1].evidence.component # results[3].evidence.component
    /\ results[2].evidence.component # results[3].evidence.component
    /\ results[1].evidence.amount_scaled = "12500000000"
    /\ results[2].evidence.amount_scaled = "0"
    /\ results[3].evidence.amount_scaled = "2500000000"
    /\ results[4].evidence.component = "CommitmentFee"
    /\ results[5].evidence.component = "CommitmentFee"
    /\ results[6].evidence.component = "CommitmentFee"

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = 4
    /\ Len(results) = 4
    /\ results[1] = ExpectedCommitmentFee
    /\ results[2] = ExpectedUnknownCommitment
    /\ results[2].status = "NonSuccess"
    /\ results[2].evidence.component = "Unclassified"
    /\ results[2].evidence.amount_scaled = "25000000000"
    /\ results[3] = ExpectedMalformedReservation
    /\ results[3].status = "NonSuccess"
    /\ results[3].reason = "InvalidReservationArn"
    /\ results[4] = ExpectedCommitmentFee
    /\ results[4] = results[1]
    /\ results[2] # results[4]
    /\ ~Contains(published, results[2])
    /\ ~Contains(published, results[3])
    /\ published = <<ExpectedCommitmentFee, ExpectedCommitmentFee>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = 9
    /\ Len(results) = 9
    /\ results[7] = ExpectedAmbiguousFee
    /\ results[8] = ExpectedAmbiguousFee
    /\ Calls[7].utilization_metadata = <<0, 1>>
    /\ Calls[8].utilization_metadata = MaxUtilization
    /\ results[7].evidence.utilization = NoUtilization
    /\ results[8].evidence.utilization = NoUtilization
    /\ \A i \in {7, 8} : results[i].rejected_identity = <<983, "SavingsPlanRecurringFee">>
    /\ results[9] = ExpectedCommitmentFee
    /\ ~Contains(published, ExpectedAmbiguousFee)
    /\ Calls[3].utilization_metadata = <<0, 0>>
    /\ results[1] = ExpectedCommitmentFee
    /\ results[2] = ExpectedCommitmentFee
    /\ results[3] = ExpectedCommitmentFee
    /\ results[4] = ExpectedKnownOne
    /\ results[5] = ExpectedKnownMaximum
    /\ results[6] = ExpectedCommitmentFee
    /\ results[3].evidence.amount_scaled = "12500000000"
    /\ results[3].evidence.utilization = NoUtilization
    /\ results[2].evidence.utilization = NoUtilization
    /\ results[4].evidence.utilization = <<0, 1>>
    /\ results[5].evidence.utilization = MaxUtilization
    /\ results[6].evidence.utilization = NoUtilization

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
====