---- MODULE AssessmentAih03 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "adverse", "edge", "presence", "recovery", "capture-only"}
Absent == "absent"
Phases == {"ready", "compared"}
VARIABLES sizeValue, detailValue, extraValue, coverage, captureTime, phase, attempts, output, unknownFields, recovered
vars == <<sizeValue, detailValue, extraValue, coverage, captureTime, phase, attempts, output, unknownFields, recovered>>

BaseSize == IF Scenario = "edge" THEN "8" ELSE "4"
BaseDetail == "large"
BaseExtra == Absent

FieldOrder == <<"size", "detail", "extra">>
PriorFieldOrder == FieldOrder
CurrentFieldOrder == IF Scenario = "edge" THEN <<"extra", "detail", "size">> ELSE PriorFieldOrder
FieldValue(field) ==
    IF field = "size" THEN sizeValue
    ELSE IF field = "detail" THEN detailValue
    ELSE extraValue
FieldBaseValue(field) ==
    IF field = "size" THEN BaseSize
    ELSE IF field = "detail" THEN BaseDetail
    ELSE BaseExtra
FieldCoverage(field) == IF field = "detail" THEN coverage ELSE TRUE
CaptureTimeMonotone == captureTime \in 1..2
SizeRecord(value) == [kind |-> "changed", field |-> "size", prior |-> BaseSize, current |-> value]
UnknownRecord == [kind |-> "unknown", field |-> "detail", prior |-> Absent, current |-> Absent]
AddedRecord(value) == [kind |-> "added", field |-> "extra", prior |-> Absent, current |-> value]
RemovedRecord(value) == [kind |-> "removed", field |-> "detail", prior |-> value, current |-> Absent]
DetailRecord(prior, current) ==
    [kind |-> "changed", field |-> "detail", prior |-> prior, current |-> current]

Init ==
    /\ Scenario \in Scenarios
    /\ sizeValue = IF Scenario = "capture-only" THEN "4" ELSE "8"
    /\ detailValue = IF Scenario \in {"adverse", "recovery"} THEN "xlarge" ELSE IF Scenario = "presence" THEN Absent ELSE "large"
    /\ extraValue = IF Scenario = "presence" THEN "zone-a" ELSE Absent
    /\ coverage = TRUE
    /\ captureTime = 1
    /\ phase = "ready"
    /\ attempts = 0
    /\ output = <<>>
    /\ unknownFields = <<>>
    /\ recovered = FALSE

FieldResult(field) ==
    IF ~FieldCoverage(field) THEN UnknownRecord
    ELSE IF FieldValue(field) = Absent /\ FieldBaseValue(field) # Absent THEN
        RemovedRecord(FieldBaseValue(field))
    ELSE IF FieldValue(field) # Absent /\ FieldBaseValue(field) = Absent THEN
        AddedRecord(FieldValue(field))
    ELSE IF FieldValue(field) # FieldBaseValue(field) THEN
        IF field = "size" THEN SizeRecord(FieldValue(field))
        ELSE DetailRecord(FieldBaseValue(field), FieldValue(field))
    ELSE "none"

HasField(order, field) ==
    \E index \in 1..Len(order) : order[index] = field
FieldHasDelta(field) ==
    IF ~FieldCoverage(field) THEN TRUE
    ELSE IF FieldValue(field) = Absent THEN FieldBaseValue(field) # Absent
    ELSE IF FieldBaseValue(field) = Absent THEN TRUE
    ELSE FieldValue(field) # FieldBaseValue(field)
FieldSequence(order) ==
    (IF HasField(order, "size") /\ FieldHasDelta("size")
        THEN <<FieldResult("size")>> ELSE <<>>) \o
    (IF HasField(order, "detail") /\ FieldHasDelta("detail")
        THEN <<FieldResult("detail")>> ELSE <<>>) \o
    (IF HasField(order, "extra") /\ FieldHasDelta("extra")
        THEN <<FieldResult("extra")>> ELSE <<>>)

Expected ==
    FieldSequence(FieldOrder)

Compare ==
    /\ phase = "ready"
    /\ attempts < 3
    /\ phase' = "compared"
    /\ attempts' = attempts + 1
    /\ output' = Expected
    /\ unknownFields' = IF ~coverage THEN <<"detail">> ELSE <<>>
    /\ captureTime' = IF Scenario = "capture-only" THEN 2 ELSE captureTime
    /\ UNCHANGED <<sizeValue, detailValue, extraValue, coverage, recovered>>

LoseDetail ==
    /\ Scenario \in {"adverse", "recovery"}
    /\ phase = "compared"
    /\ attempts = 1
    /\ output = <<SizeRecord(sizeValue), DetailRecord(BaseDetail, "xlarge")>>
    /\ detailValue' = Absent
    /\ coverage' = FALSE
    /\ phase' = "ready"
    /\ output' = <<>>
    /\ unknownFields' = <<>>
    /\ UNCHANGED <<sizeValue, extraValue, captureTime, attempts, recovered>>

Repair ==
    /\ Scenario = "recovery"
    /\ phase = "compared"
    /\ attempts = 2
    /\ output = <<SizeRecord(sizeValue), UnknownRecord>>
    /\ detailValue' = "xlarge"
    /\ coverage' = TRUE
    /\ phase' = "ready"
    /\ output' = <<>>
    /\ unknownFields' = <<>>
    /\ UNCHANGED <<sizeValue, extraValue, captureTime, attempts, recovered>>

MarkRecovered ==
    /\ Scenario = "recovery"
    /\ phase = "compared"
    /\ attempts = 3
    /\ output = Expected
    /\ ~recovered
    /\ recovered' = TRUE
    /\ UNCHANGED <<sizeValue, detailValue, extraValue, coverage, captureTime, phase, attempts, output, unknownFields>>

Stutter == UNCHANGED vars
Next == Compare \/ LoseDetail \/ Repair \/ MarkRecovered \/ Stutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ sizeValue \in {"4", "8"}
    /\ detailValue \in {"large", "xlarge", Absent}
    /\ extraValue \in {Absent, "zone-a"}
    /\ coverage \in BOOLEAN
    /\ captureTime \in 1..2
    /\ phase \in Phases
    /\ attempts \in 0..3
    /\ output \in Seq({SizeRecord("8"), UnknownRecord,
        AddedRecord("zone-a"), RemovedRecord("large"), DetailRecord("large", "xlarge")})
    /\ Len(output) <= 3
    /\ unknownFields \in Seq({"detail"})
    /\ Len(unknownFields) <= 1
    /\ recovered \in BOOLEAN

FieldRank(field) ==
    IF field = "size" THEN 1 ELSE IF field = "detail" THEN 2 ELSE 3
CanonicalFieldOrder ==
    \A left, right \in 1..Len(output) :
        left < right => FieldRank(output[left].field) < FieldRank(output[right].field)
UnknownDetailNotRemoved ==
    \A index \in 1..Len(output) :
        output[index].field = "detail" /\ ~coverage => output[index].kind = "unknown"
UnknownFieldEvidenceMatches ==
    phase = "compared" =>
        IF coverage THEN unknownFields = <<>> ELSE unknownFields = <<"detail">>
NoUnverifiedRemoval ==
    \A index \in 1..Len(output) : output[index].kind = "removed" => coverage
OutputMatchesCoverage == phase = "compared" => output = Expected
NoStalePublication == phase = "ready" => output = <<>>
TimestampIgnored == \A index \in 1..Len(output) : output[index].field # "captured_at"
ObservationOrderIsSemanticallyIgnored ==
    FieldSequence(PriorFieldOrder) = FieldSequence(CurrentFieldOrder)
    /\ FieldSequence(CurrentFieldOrder) = Expected
PriorTagOrder == <<"Name", "Owner">>
CurrentTagOrder == IF Scenario = "edge" THEN <<"Owner", "Name">> ELSE PriorTagOrder
CanonicalTags(order) ==
    IF Len(order) = 0 THEN <<>>
    ELSE IF order[1] = "Name" THEN <<order[1], order[2]>> ELSE <<order[2], order[1]>>
CanonicalTagOrderIsSemanticallyIgnored ==
    CanonicalTags(PriorTagOrder) = CanonicalTags(CurrentTagOrder)
TagDelta ==
    IF CanonicalTags(PriorTagOrder) = CanonicalTags(CurrentTagOrder) THEN <<>>
    ELSE <<"changed-tag-order" >>
AdverseUnknownWhenPublished ==
    Scenario = "adverse" /\ phase = "compared" /\ attempts = 2 => unknownFields = <<"detail">>

Safety ==
    /\ CanonicalFieldOrder
    /\ UnknownDetailNotRemoved
    /\ UnknownFieldEvidenceMatches
    /\ AdverseUnknownWhenPublished
    /\ NoUnverifiedRemoval
    /\ OutputMatchesCoverage
    /\ NoStalePublication
    /\ TimestampIgnored
    /\ CaptureTimeMonotone
    /\ ObservationOrderIsSemanticallyIgnored
    /\ CanonicalTagOrderIsSemanticallyIgnored

ReachedHappy ==
    Scenario = "happy" /\ phase = "compared" /\ attempts = 1
    /\ output = <<SizeRecord(sizeValue)>>
ReachedAdverse ==
    Scenario = "adverse" /\ phase = "compared" /\ attempts = 2
    /\ output = <<SizeRecord(sizeValue), UnknownRecord>>
    /\ ~coverage
    /\ unknownFields = <<"detail">>
    /\ \E unknownIndex \in 1..Len(output) : output[unknownIndex] = UnknownRecord
    /\ ~(\E removedIndex \in 1..Len(output) : output[removedIndex] = RemovedRecord(BaseDetail))
ReachedPresenceChanges ==
    Scenario = "presence" /\ phase = "compared" /\ attempts = 1
    /\ output = <<SizeRecord(sizeValue), RemovedRecord(BaseDetail), AddedRecord("zone-a")>>
    /\ unknownFields = <<>>
    /\ \E removedIndex \in 1..Len(output) : output[removedIndex] = RemovedRecord(BaseDetail)
    /\ \E addedIndex \in 1..Len(output) : output[addedIndex] = AddedRecord("zone-a")

ReachedEdge ==
    Scenario = "edge" /\ phase = "compared" /\ attempts = 1
    /\ PriorFieldOrder # CurrentFieldOrder
    /\ FieldSequence(PriorFieldOrder) = FieldSequence(CurrentFieldOrder)
    /\ output = <<>>
    /\ PriorTagOrder # CurrentTagOrder
    /\ CanonicalTags(PriorTagOrder) = CanonicalTags(CurrentTagOrder)
    /\ CanonicalTagOrderIsSemanticallyIgnored
    /\ TagDelta = <<>>
ReachedRecovery ==
    Scenario = "recovery" /\ phase = "compared" /\ attempts = 3
    /\ recovered
    /\ coverage
    /\ unknownFields = <<>>
    /\ output = <<SizeRecord(sizeValue), DetailRecord("large", "xlarge")>>
ReachedCaptureOnly ==
    Scenario = "capture-only" /\ phase = "compared" /\ attempts = 1
    /\ captureTime = 2
    /\ FieldValue("size") = FieldBaseValue("size")
    /\ FieldValue("detail") = FieldBaseValue("detail")
    /\ FieldValue("extra") = FieldBaseValue("extra")
    /\ output = <<>>
NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedEdge == ~ReachedEdge
NotReachedPresenceChanges == ~ReachedPresenceChanges
NotReachedRecovery == ~ReachedRecovery
NotReachedCaptureOnly == ~ReachedCaptureOnly
====
