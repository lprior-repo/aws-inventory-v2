---- MODULE AssessmentAib18 ----
EXTENDS Integers, Sequences

CONSTANT Scenario
Scenarios == {"happy", "adverse", "edge"}
VARIABLES phase, published

Amounts == {-3, -2, -1, 0, 1, 4, 7, 10, 25}
Evidences == {"shared-tag", "exclusive-tag", "", "none", "unknown", "partial-shared", "partial-owner"}
Resources == {"i-shared", "i-owned", "i-none", "i-unknown", "i-empty", "i-zero", ""}
MaxRows == 4

Row(resource_id, evidence, amount) ==
    [resource_id |-> resource_id, evidence |-> evidence, amount |-> amount]

Classify(row) ==
    IF row.evidence = "shared-tag" THEN "shared"
    ELSE IF row.evidence = "exclusive-tag" THEN "exclusive"
    ELSE IF row.evidence = "none" THEN "unallocated"
    ELSE "unknown"

RECURSIVE SumSeq(_)
SumSeq(sequence) ==
    IF Len(sequence) = 0 THEN 0 ELSE sequence[1] + SumSeq(Tail(sequence))

TotalByClass(rows, cls) ==
    SumSeq([i \in DOMAIN rows |-> IF Classify(rows[i]) = cls THEN rows[i].amount ELSE 0])

UnverifiedEvidenceTotal(rows) ==
    SumSeq([i \in DOMAIN rows |-> IF rows[i].evidence \in {"", "unknown", "partial-shared", "partial-owner"}
        THEN rows[i].amount ELSE 0])

Computation(rows) ==
    [shared_total |-> TotalByClass(rows, "shared"),
     exclusive_total |-> TotalByClass(rows, "exclusive"),
     unallocated_total |-> TotalByClass(rows, "unallocated"),
     unknown_total |-> TotalByClass(rows, "unknown"),
     classified |-> [i \in DOMAIN rows |-> Classify(rows[i])],
     line_count |-> Len(rows),
     reconciled_net |-> SumSeq([i \in DOMAIN rows |-> rows[i].amount])]

HappyRows == <<Row("i-shared", "shared-tag", 10),
                Row("i-shared", "shared-tag", -3)>>
AdverseRows == <<Row("i-shared", "exclusive-tag", 25),
                  Row("i-owned", "shared-tag", 10),
                  Row("i-unknown", "partial-owner", 4)>>
EdgeRows == <<Row("i-none", "none", 10),
               Row("", "none", 7),
               Row("i-empty", "", -2),
               Row("i-zero", "shared-tag", 0)>>

PublicationInputs == CASE Scenario = "happy" -> <<HappyRows>>
                    [] Scenario = "adverse" -> <<HappyRows, AdverseRows>>
                    [] OTHER -> <<EdgeRows>>

InputRows ==
    IF Scenario = "adverse" /\ phase = "ready" THEN HappyRows
    ELSE CASE Scenario = "happy" -> HappyRows
         [] Scenario = "adverse" -> AdverseRows
         [] OTHER -> EdgeRows

vars == <<phase, published>>
Init == /\ phase = "ready" /\ published = <<>>
Publish ==
    /\ phase = "ready"
    /\ phase' = IF Scenario = "adverse" THEN "accepted" ELSE "done"
    /\ published' = Append(published, Computation(InputRows))
PublishAdverse ==
    /\ Scenario = "adverse"
    /\ phase = "accepted"
    /\ phase' = "done"
    /\ published' = Append(published, Computation(AdverseRows))
Terminal == phase = "done" /\ UNCHANGED vars
Next == Publish \/ PublishAdverse \/ Terminal
Spec == Init /\ [][Next]_vars

ValidRow(row) ==
    /\ row.resource_id \in Resources
    /\ row.evidence \in Evidences
    /\ row.amount \in Amounts
    /\ (row.resource_id = "" => row.evidence = "none")

ValidInput(rows) ==
    /\ Len(rows) <= MaxRows
    /\ \A i \in DOMAIN rows : ValidRow(rows[i])

ExpectedPublished ==
    IF Scenario = "happy" THEN
        IF phase = "ready" THEN <<>> ELSE <<Computation(HappyRows)>>
    ELSE IF Scenario = "adverse" THEN
        IF phase = "ready" THEN <<>>
        ELSE IF phase = "accepted" THEN <<Computation(HappyRows)>>
        ELSE <<Computation(HappyRows), Computation(AdverseRows)>>
    ELSE IF phase = "ready" THEN <<>> ELSE <<Computation(EdgeRows)>>

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in IF Scenario = "adverse" THEN {"ready", "accepted", "done"}
                     ELSE {"ready", "done"}
    /\ published = ExpectedPublished
    /\ ValidInput(InputRows)

SharedBucketIsSharedTaggedOnly ==
    \A i \in DOMAIN published :
        published[i].shared_total = TotalByClass(PublicationInputs[i], "shared")

ExclusiveBucketIsOwnerOnly ==
    \A i \in DOMAIN published :
        published[i].exclusive_total = TotalByClass(PublicationInputs[i], "exclusive")

UnallocatedBucketIsNoEvidenceOnly ==
    \A i \in DOMAIN published :
        published[i].unallocated_total = TotalByClass(PublicationInputs[i], "unallocated")

UnknownBucketIsIncompleteOnly ==
    \A i \in DOMAIN published :
        published[i].unknown_total = TotalByClass(PublicationInputs[i], "unknown")

PublishedConservation ==
    \A i \in DOMAIN published :
        /\ published[i].shared_total + published[i].exclusive_total
            + published[i].unallocated_total + published[i].unknown_total
            = published[i].reconciled_net
        /\ published[i].reconciled_net =
            SumSeq([j \in DOMAIN PublicationInputs[i] |-> PublicationInputs[i][j].amount])
        /\ published[i].line_count = Len(PublicationInputs[i])

CompleteEvidenceHasOnlyPositiveOwnerStates ==
    \A i \in DOMAIN published :
        \A j \in DOMAIN PublicationInputs[i] :
            (PublicationInputs[i][j].evidence \in {"shared-tag", "exclusive-tag"}) <=>
                (Classify(PublicationInputs[i][j]) \in {"shared", "exclusive"})

NoPartialEvidencePublishedAsSuccess ==
    \A i \in DOMAIN published :
        published[i].unknown_total = UnverifiedEvidenceTotal(PublicationInputs[i])

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ Len(published) = 1
    /\ published[1].shared_total = 7
    /\ published[1].exclusive_total = 0
    /\ published[1].unallocated_total = 0
    /\ published[1].unknown_total = 0
    /\ published[1].line_count = 2
    /\ published[1].reconciled_net = 7
    /\ published[1].classified[1] = "shared"
    /\ published[1].classified[2] = "shared"

AdverseWitness ==
    /\ Scenario = "adverse"
    /\ phase = "done"
    /\ Len(published) = 2
    /\ published[1].shared_total = 7
    /\ published[1].exclusive_total = 0
    /\ published[2].classified[1] = "exclusive"
    /\ published[2].classified[2] = "shared"
    /\ published[2].classified[3] = "unknown"
    /\ published[2].exclusive_total = 25
    /\ published[2].shared_total = 10
    /\ published[2].shared_total # published[1].shared_total
    /\ published[2].unknown_total = 4
    /\ published[2].reconciled_net = 39
    /\ published[2].shared_total = 10

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ Len(published) = 1
    /\ published[1].unknown_total = UnverifiedEvidenceTotal(EdgeRows)
    /\ published[1].classified[1] = "unallocated"
    /\ published[1].classified[2] = "unallocated"
    /\ published[1].classified[3] = "unknown"
    /\ published[1].classified[4] = "shared"
    /\ published[1].unallocated_total = 17
    /\ published[1].unknown_total = -2
    /\ published[1].shared_total = 0
    /\ published[1].exclusive_total = 0
    /\ published[1].reconciled_net = 15

NotReachedHappy == ~HappyWitness
NotReachedAdverse == ~AdverseWitness
NotReachedEdge == ~EdgeWitness
====