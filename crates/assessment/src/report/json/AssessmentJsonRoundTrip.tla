---- MODULE AssessmentJsonRoundTrip ----
EXTENDS Naturals, FiniteSets

CONSTANT MaxTransitions

Phases ==
    {"ready", "accepted", "rejected_unknown_green_coverage",
     "recovered_unknown_green_coverage", "rejected_duplicate_current_ids",
     "recovered_duplicate_current_ids", "rejected_finding_order",
     "recovered_finding_order", "rejected_timestamp", "recovered_timestamp",
     "rejected_unreadable_confidence", "recovered_unreadable_confidence",
     "rejected_below", "recovered_below", "rejected_above", "recovered_above",
     "empty", "unknown_coverage"}
SchemaVersions == {0, 1, 2}
CoverageStates == {"reported", "empty", "future_partial", "future_complete"}
FindingOrders == {"none", "canonical", "forged"}
EnvelopeCoverages == {"fresh", "unreadable"}
ConfidenceValues == {999, 1000}
InvalidReports ==
    {"none", "unknown_green_coverage", "duplicate_current_ids",
     "forged_finding_order", "timestamp_out_of_range",
     "unreadable_max_confidence", "schema_below", "schema_above"}
Publications == {"none", "success", "typed_error"}
NoValue == [absent |-> TRUE]

VARIABLES phase, wire, result, invalidReport, publication, transitions
vars == <<phase, wire, result, invalidReport, publication, transitions>>

WireDomain ==
    [coverageState : CoverageStates,
     isGreen : BOOLEAN,
     currentIdsUnique : BOOLEAN,
     historyOverlapsCurrent : BOOLEAN,
     findingOrder : FindingOrders,
     timestampFitsI64 : BOOLEAN,
     envelopeCoverage : EnvelopeCoverages,
     confidencePermille : ConfidenceValues,
     schemaVersion : SchemaVersions]

MakeWire(coverage, green, unique, overlap, order, timestampValid,
         envelope, confidence, version) ==
    [coverageState |-> coverage,
     isGreen |-> green,
     currentIdsUnique |-> unique,
     historyOverlapsCurrent |-> overlap,
     findingOrder |-> order,
     timestampFitsI64 |-> timestampValid,
     envelopeCoverage |-> envelope,
     confidencePermille |-> confidence,
     schemaVersion |-> version]

ValidWire ==
    MakeWire("reported", TRUE, TRUE, TRUE, "canonical", TRUE, "fresh", 999, 1)

Init ==
    /\ phase = "ready"
    /\ wire = NoValue
    /\ result = NoValue
    /\ invalidReport = "none"
    /\ publication = "none"
    /\ transitions = 0

AcceptValidProjection ==
    /\ phase = "ready"
    /\ transitions < MaxTransitions
    /\ phase' = "accepted"
    /\ wire' = ValidWire
    /\ result' = ValidWire
    /\ invalidReport' = "none"
    /\ publication' = "success"
    /\ transitions' = transitions + 1

RejectInput(fromPhase, toPhase, rejection, attemptedWire) ==
    /\ phase = fromPhase
    /\ transitions < MaxTransitions
    /\ phase' = toPhase
    /\ wire' = attemptedWire
    /\ result' = NoValue
    /\ invalidReport' = rejection
    /\ publication' = "typed_error"
    /\ transitions' = transitions + 1

RecoverInput(fromPhase, toPhase) ==
    /\ phase = fromPhase
    /\ transitions < MaxTransitions
    /\ phase' = toPhase
    /\ wire' = ValidWire
    /\ result' = ValidWire
    /\ invalidReport' = "none"
    /\ publication' = "success"
    /\ transitions' = transitions + 1

RejectUnknownGreenCoverage ==
    RejectInput(
        "accepted", "rejected_unknown_green_coverage", "unknown_green_coverage",
        MakeWire("future_complete", TRUE, TRUE, TRUE, "canonical", TRUE, "fresh", 999, 1))
RecoverUnknownGreenCoverage ==
    RecoverInput("rejected_unknown_green_coverage", "recovered_unknown_green_coverage")
RejectDuplicateCurrentIds ==
    RejectInput(
        "recovered_unknown_green_coverage", "rejected_duplicate_current_ids",
        "duplicate_current_ids",
        MakeWire("reported", TRUE, FALSE, TRUE, "canonical", TRUE, "fresh", 999, 1))
RecoverDuplicateCurrentIds ==
    RecoverInput("rejected_duplicate_current_ids", "recovered_duplicate_current_ids")
RejectForgedFindingOrder ==
    RejectInput(
        "recovered_duplicate_current_ids", "rejected_finding_order",
        "forged_finding_order",
        MakeWire("reported", TRUE, TRUE, TRUE, "forged", TRUE, "fresh", 999, 1))
RecoverFindingOrder ==
    RecoverInput("rejected_finding_order", "recovered_finding_order")
RejectOutOfRangeTimestamp ==
    RejectInput(
        "recovered_finding_order", "rejected_timestamp", "timestamp_out_of_range",
        MakeWire("reported", TRUE, TRUE, TRUE, "canonical", FALSE, "fresh", 999, 1))
RecoverTimestamp ==
    RecoverInput("rejected_timestamp", "recovered_timestamp")
RejectUnreadableMaximumConfidence ==
    RejectInput(
        "recovered_timestamp", "rejected_unreadable_confidence",
        "unreadable_max_confidence",
        MakeWire("reported", FALSE, TRUE, TRUE, "canonical", TRUE, "unreadable", 1000, 1))
RecoverUnreadableConfidence ==
    RecoverInput("rejected_unreadable_confidence", "recovered_unreadable_confidence")
RejectBelowSchemaAfterSuccess ==
    RejectInput(
        "recovered_unreadable_confidence", "rejected_below", "schema_below",
        MakeWire("reported", TRUE, TRUE, TRUE, "canonical", TRUE, "fresh", 999, 0))
RecoverBelowSchema == RecoverInput("rejected_below", "recovered_below")
RejectAboveSchemaAfterSuccess ==
    RejectInput(
        "recovered_below", "rejected_above", "schema_above",
        MakeWire("reported", TRUE, TRUE, TRUE, "canonical", TRUE, "fresh", 999, 2))
RecoverAboveSchema == RecoverInput("rejected_above", "recovered_above")
RoundTripEmptyCoverage ==
    /\ phase = "recovered_above"
    /\ transitions < MaxTransitions
    /\ phase' = "empty"
    /\ wire' = MakeWire("empty", FALSE, TRUE, TRUE, "none", TRUE, "fresh", 999, 1)
    /\ result' = wire'
    /\ invalidReport' = "none"
    /\ publication' = "success"
    /\ transitions' = transitions + 1
RoundTripUnknownCoverage ==
    /\ phase = "empty"
    /\ transitions < MaxTransitions
    /\ phase' = "unknown_coverage"
    /\ wire' = MakeWire("future_partial", FALSE, TRUE, TRUE, "none", TRUE, "fresh", 999, 1)
    /\ result' = wire'
    /\ invalidReport' = "none"
    /\ publication' = "success"
    /\ transitions' = transitions + 1

TerminalStutter ==
    /\ phase = "unknown_coverage"
    /\ UNCHANGED vars

Progress ==
    AcceptValidProjection
    \/ RejectUnknownGreenCoverage
    \/ RecoverUnknownGreenCoverage
    \/ RejectDuplicateCurrentIds
    \/ RecoverDuplicateCurrentIds
    \/ RejectForgedFindingOrder
    \/ RecoverFindingOrder
    \/ RejectOutOfRangeTimestamp
    \/ RecoverTimestamp
    \/ RejectUnreadableMaximumConfidence
    \/ RecoverUnreadableConfidence
    \/ RejectBelowSchemaAfterSuccess
    \/ RecoverBelowSchema
    \/ RejectAboveSchemaAfterSuccess
    \/ RecoverAboveSchema
    \/ RoundTripEmptyCoverage
    \/ RoundTripUnknownCoverage

Next == Progress \/ TerminalStutter
Spec == Init /\ [][Next]_vars /\ WF_vars(Progress)

typeOK ==
    /\ phase \in Phases
    /\ (wire = NoValue \/ wire \in WireDomain)
    /\ (result = NoValue \/ result \in WireDomain)
    /\ invalidReport \in InvalidReports
    /\ publication \in Publications
    /\ transitions \in 0..MaxTransitions

AcceptedProjectionIsCanonical ==
    result # NoValue =>
        /\ result.currentIdsUnique
        /\ result.findingOrder \in {"canonical", "none"}
        /\ result.timestampFitsI64
        /\ ~(result.envelopeCoverage = "unreadable" /\ result.confidencePermille = 1000)
        /\ (result.isGreen => result.coverageState = "reported")

RejectedDecodeHasNoStaleSuccess ==
    invalidReport # "none" =>
        /\ publication = "typed_error"
        /\ result = NoValue

CurrentAndHistoricalIdsHaveDistinctRules ==
    phase = "accepted" =>
        /\ result.currentIdsUnique
        /\ result.historyOverlapsCurrent

RejectedCasesAreIsolated ==
    phase \in {"rejected_unknown_green_coverage", "rejected_duplicate_current_ids",
               "rejected_finding_order", "rejected_timestamp",
               "rejected_unreadable_confidence", "rejected_below", "rejected_above"}
        => result = NoValue

SuccessWitness == <> (phase = "accepted" /\ result = ValidWire)
UnknownGreenCoverageRejectedWitness ==
    <> (phase = "rejected_unknown_green_coverage"
        /\ invalidReport = "unknown_green_coverage" /\ result = NoValue)
UnknownGreenCoverageRecoveryWitness ==
    <> (phase = "recovered_unknown_green_coverage" /\ result = ValidWire)
DuplicateCurrentIdsRejectedWitness ==
    <> (phase = "rejected_duplicate_current_ids"
        /\ invalidReport = "duplicate_current_ids" /\ result = NoValue)
DuplicateCurrentIdsRecoveryWitness ==
    <> (phase = "recovered_duplicate_current_ids" /\ result = ValidWire)
ForgedFindingOrderRejectedWitness ==
    <> (phase = "rejected_finding_order"
        /\ invalidReport = "forged_finding_order" /\ result = NoValue)
ForgedFindingOrderRecoveryWitness ==
    <> (phase = "recovered_finding_order" /\ result = ValidWire)
TimestampRejectedWitness ==
    <> (phase = "rejected_timestamp" /\ invalidReport = "timestamp_out_of_range" /\ result = NoValue)
TimestampRecoveryWitness ==
    <> (phase = "recovered_timestamp" /\ result = ValidWire)
UnreadableConfidenceRejectedWitness ==
    <> (phase = "rejected_unreadable_confidence"
        /\ invalidReport = "unreadable_max_confidence" /\ result = NoValue)
UnreadableConfidenceRecoveryWitness ==
    <> (phase = "recovered_unreadable_confidence" /\ result = ValidWire)
RejectedBelowWitness ==
    <> (phase = "rejected_below" /\ invalidReport = "schema_below" /\ result = NoValue)
RejectedBelowRecoveryWitness ==
    <> (phase = "recovered_below" /\ result = ValidWire)
RejectedAboveWitness ==
    <> (phase = "rejected_above" /\ invalidReport = "schema_above" /\ result = NoValue)
RejectedAboveRecoveryWitness ==
    <> (phase = "recovered_above" /\ result = ValidWire)
EmptyCoverageWitness ==
    <> (phase = "empty" /\ result.coverageState = "empty" /\ ~result.isGreen)
UnknownCoverageWitness ==
    <> (phase = "unknown_coverage" /\ result.coverageState = "future_partial" /\ ~result.isGreen)
====
