---- MODULE AssessmentAir12 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "unknownCoverage", "misclaimedGreen"}
SupportedSchemaVersion == 1
UnsupportedSchemaVersion == 2
ExactExtensionNumberLexemes ==
    [ decimal |-> "0.123456789012345678901234567890123456789",
      largeInteger |-> "18446744073709551617",
      exponent |-> "2.5000e-06" ]
EmptyDecoded ==
    [ coverageState |-> "none",
      isGreen |-> FALSE,
      sections |-> <<>>,
      historicalSections |-> <<>>,
      extensions |-> [ values |-> [ hasRejectedSectionsPresent |-> FALSE,
                                    hasRejectedSections |-> FALSE ],
                       raw_extensions |-> [values |-> ExactExtensionNumberLexemes] ] ]
AbsentAssessmentJson ==
    [ kind |-> "absent",
      code |-> "none",
      version |-> 0,
      report |-> EmptyDecoded,
      coverageState |-> "none",
      isGreen |-> FALSE,
      sections |-> <<>>,
      historicalSections |-> <<>>,
      extensions |-> EmptyDecoded.extensions,
      schema_version |-> 0,
      coverage_state |-> "none",
      is_green |-> FALSE,
      has_rejected_sections |-> FALSE,
      future_number_lexemes |-> [kind |-> "absent"] ]
DecodeError(code, version) ==
    [kind |-> "decodeError", code |-> code, version |-> version, report |-> EmptyDecoded,
     coverageState |-> "none", isGreen |-> FALSE, sections |-> <<>>,
     historicalSections |-> <<>>, extensions |-> EmptyDecoded.extensions]
DecodeSuccess(report) ==
    [kind |-> "success", code |-> "none", version |-> SupportedSchemaVersion, report |-> report,
     coverageState |-> report.coverageState, isGreen |-> report.isGreen,
     sections |-> report.sections, historicalSections |-> report.historicalSections,
     extensions |-> report.extensions]
Phases == {"ready", "accepted", "published", "failureCleared", "rejected", "recovered", "emptyEncoded", "emptyDecoded", "emptyPublished", "unknownEncoded", "unknownDecoded", "unknownPublished", "unknownCleared", "greenRejected", "unknownRecovered", "done"}

ProductionSchemaSupported(version) == version = SupportedSchemaVersion
ProductionCoverageCode(sectionCount) == IF sectionCount = 0 THEN "empty" ELSE "reported"
ProductionGreenClaimAllowed(isGreen, sectionCount, rejected, unknownState) ==
    ~isGreen \/ (sectionCount > 0 /\ ~rejected /\ ~unknownState)
ProductionDecoderRootConsistent(isGreen, sectionCount, rejected, unknownState, sectionsGreen) ==
    ProductionGreenClaimAllowed(isGreen, sectionCount, rejected, unknownState)
        /\ (isGreen = (~rejected /\ sectionCount > 0 /\ sectionsGreen))

JSONNull == [isJSONNull |-> TRUE]
PartialEnvelope ==
    [ coverage |-> "partial",
      reason |-> "partial_coverage",
      nextAction |-> "collect_missing",
      observedAtMs |-> 1000,
      confidencePermille |-> 650,
      amountBasis |-> [state |-> "uncertain", usdMicros |-> 17],
      context |-> [eligibility |-> "unknown", scope |-> [state |-> "unknown"]] ]
PartialFinding ==
    [ rank |-> 1,
      resource |-> "resource-a",
      ruleId |-> "aws.ec2.cost",
      ruleVersion |-> "v1",
      subjectKey |-> "resource-a",
      stableId |-> "stable-finding-a",
      period |-> 42,
      evidenceSource |-> "source-a",
      envelope |-> PartialEnvelope,
      provenance |-> <<>> ]
PartialResourceCoverage ==
    [ resource |-> "resource-a", eligibility |-> "unknown", observed |-> FALSE, evidenceSource |-> "source-a" ]
PartialSection ==
    [ id |-> "inventory",
      status |-> "partial",
      observedAtMs |-> 1000,
      isGreen |-> FALSE,
      coverageComplete |-> FALSE,
      eligibleResources |-> JSONNull,
      defaultResources |-> JSONNull,
      unknownResources |-> 1,
      expectedScopes |-> JSONNull,
      completeScopes |-> 0,
      partialScopes |-> 0,
      unavailableScopes |-> 0,
      unknownScopes |-> 0,
      resources |-> <<PartialResourceCoverage>>,
      scopes |-> <<>>,
      explanations |-> <<>>,
      findings |-> <<PartialFinding>>,
      sourceLinks |-> <<[resource |-> "resource-a", evidenceSource |-> "source-a"]>> ]
PartialView ==
    [ isGreen |-> FALSE,
      rejected |-> FALSE,
      sections |-> <<PartialSection>>,
      historicalSections |-> <<>> ]
EmptyView == [isGreen |-> FALSE, rejected |-> FALSE, sections |-> <<>>, historicalSections |-> <<>>]

EncodeAmountBasis(basis) ==
    IF basis.state = "gross" \/ basis.state = "incremental" \/ basis.state = "uncertain"
    THEN [state |-> basis.state, usd_micros |-> basis.usdMicros]
    ELSE [state |-> basis.state]
EncodeEnvelope(envelope) ==
    [ coverage |-> envelope.coverage,
      reason |-> envelope.reason,
      next_action |-> envelope.nextAction,
      observed_at_ms |-> envelope.observedAtMs,
      confidence_permille |-> envelope.confidencePermille,
      amount_basis |-> EncodeAmountBasis(envelope.amountBasis),
      context |-> envelope.context ]
EncodeFinding(finding) ==
    [ rank |-> finding.rank,
      resource |-> finding.resource,
      rule_id |-> finding.ruleId,
      rule_version |-> finding.ruleVersion,
      subject_key |-> finding.subjectKey,
      stable_id |-> finding.stableId,
      period |-> finding.period,
      evidence_source |-> finding.evidenceSource,
      envelope |-> EncodeEnvelope(finding.envelope),
      provenance |-> finding.provenance ]
EncodeResourceCoverage(resource) ==
    [ resource |-> resource.resource,
      eligibility |-> resource.eligibility,
      observed |-> resource.observed,
      evidence_source |-> resource.evidenceSource ]
EncodeSourceLink(link) ==
    [ resource |-> link.resource,
      evidence_source |-> link.evidenceSource ]
EncodeSection(section) ==
    [ id |-> section.id,
      status |-> section.status,
      observed_at_ms |-> section.observedAtMs,
      is_green |-> section.isGreen,
      coverage_complete |-> section.coverageComplete,
      coverage |-> [ eligible_resources |-> section.eligibleResources,
                     default_resources |-> section.defaultResources,
                     unknown_resources |-> section.unknownResources,
                     expected_scopes |-> section.expectedScopes,
                     complete_scopes |-> section.completeScopes,
                     partial_scopes |-> section.partialScopes,
                     unavailable_scopes |-> section.unavailableScopes,
                     unknown_scopes |-> section.unknownScopes,
                     resources |-> [index \in DOMAIN section.resources |-> EncodeResourceCoverage(section.resources[index])],
                     scopes |-> section.scopes,
                     explanations |-> section.explanations ],
      findings |-> [index \in DOMAIN section.findings |-> EncodeFinding(section.findings[index])],
      source_links |-> [index \in DOMAIN section.sourceLinks |-> EncodeSourceLink(section.sourceLinks[index])] ]
EncodeSections(sections) == [index \in DOMAIN sections |-> EncodeSection(sections[index])]
Encode(report) ==
    IF report.rejected
    THEN [ schema_version |-> SupportedSchemaVersion,
           coverage_state |-> ProductionCoverageCode(Len(report.sections)),
           is_green |-> report.isGreen,
           has_rejected_sections |-> TRUE,
           future_number_lexemes |-> ExactExtensionNumberLexemes,
           sections |-> EncodeSections(report.sections),
           historical_sections |-> EncodeSections(report.historicalSections) ]
    ELSE [ schema_version |-> SupportedSchemaVersion,
           coverage_state |-> ProductionCoverageCode(Len(report.sections)),
           is_green |-> report.isGreen,
           future_number_lexemes |-> ExactExtensionNumberLexemes,
           sections |-> EncodeSections(report.sections),
           historical_sections |-> EncodeSections(report.historicalSections) ]
EncodePartial == Encode(PartialView)
EncodeEmpty == Encode(EmptyView)
EmptyWithoutExtensionWire ==
    [field \in DOMAIN EncodeEmpty \ {"future_number_lexemes"} |-> EncodeEmpty[field]]
UnsupportedWire == [EncodePartial EXCEPT !.schema_version = UnsupportedSchemaVersion]
MalformedExtensionWire ==
    [EncodePartial EXCEPT
        !.future_number_lexemes.decimal = "malformed"]
UnknownCoverageWire == [EncodePartial EXCEPT !.coverage_state = "future_partial"]
MisclaimedGreenWire == [UnknownCoverageWire EXCEPT !.is_green = TRUE]

CanonicalizeDenominator(value) ==
    IF value = [state |-> "unknown"] THEN JSONNull ELSE value
CanonicalizeCoverage(coverage) ==
    [coverage EXCEPT
        !.eligible_resources = CanonicalizeDenominator(@),
        !.default_resources = CanonicalizeDenominator(@),
        !.expected_scopes = CanonicalizeDenominator(@)]
DecodeSectionValue(section) ==
    [section EXCEPT !.coverage = CanonicalizeCoverage(@)]
DecodedExtensions(wire) ==
    [ values |-> [ hasRejectedSectionsPresent |-> "has_rejected_sections" \in DOMAIN wire,
                   hasRejectedSections |-> "has_rejected_sections" \in DOMAIN wire /\ wire.has_rejected_sections = TRUE ],
      raw_extensions |-> IF "future_number_lexemes" \in DOMAIN wire
                          THEN [ values |-> wire.future_number_lexemes ]
                          ELSE [key \in {} |-> key] ]
DecodedPartial(wire) ==
    [ coverageState |-> wire.coverage_state,
      isGreen |-> wire.is_green,
      sections |-> [index \in DOMAIN wire.sections |-> DecodeSectionValue(wire.sections[index])],
      historicalSections |-> [index \in DOMAIN wire.historical_sections |-> DecodeSectionValue(wire.historical_sections[index])],
      extensions |-> DecodedExtensions(wire) ]
DecodedEmpty(wire) ==
    [ coverageState |-> "empty",
      isGreen |-> wire.is_green,
      sections |-> <<>>,
      historicalSections |-> <<>>,
      extensions |-> DecodedExtensions(wire) ]
DecodedUnknownCoverage(wire) ==
    [ coverageState |-> wire.coverage_state,
      isGreen |-> wire.is_green,
      sections |-> [index \in DOMAIN wire.sections |-> DecodeSectionValue(wire.sections[index])],
      historicalSections |-> [index \in DOMAIN wire.historical_sections |-> DecodeSectionValue(wire.historical_sections[index])],
      extensions |-> DecodedExtensions(wire) ]
Decode(wire) ==
    IF wire.schema_version # SupportedSchemaVersion
    THEN DecodeError("unsupportedSchemaVersion", wire.schema_version)
    ELSE IF (IF "future_number_lexemes" \in DOMAIN wire
             THEN wire.future_number_lexemes # ExactExtensionNumberLexemes ELSE FALSE)
    THEN DecodeError("invalidAssessment", wire.schema_version)
    ELSE IF wire.coverage_state # ProductionCoverageCode(Len(wire.sections))
        /\ (wire.coverage_state = "empty" \/ wire.coverage_state = "reported")
    THEN DecodeError("invalidCoverageState", wire.schema_version)
    ELSE IF ~ProductionDecoderRootConsistent(
        wire.is_green,
        Len(wire.sections),
        IF "has_rejected_sections" \in DOMAIN wire THEN wire.has_rejected_sections ELSE FALSE,
        wire.coverage_state # "empty" /\ wire.coverage_state # "reported",
        \A index \in DOMAIN wire.sections : wire.sections[index].is_green)
    THEN DecodeError("invalidGreenClaim", wire.schema_version)
    ELSE IF wire.sections = <<>>
        /\ wire.historical_sections = <<>>
        /\ ~wire.is_green
        /\ wire.coverage_state = "empty"
        THEN DecodeSuccess(DecodedEmpty(wire))
    ELSE IF Len(wire.sections) = 1
        /\ wire.sections[1] = EncodeSection(PartialSection)
        /\ ~wire.is_green
        /\ wire.historical_sections = <<>>
        /\ wire.coverage_state = "reported"
        THEN DecodeSuccess(DecodedPartial(wire))
    ELSE IF Len(wire.sections) = 1
        /\ wire.sections[1] = EncodeSection(PartialSection)
        /\ ~wire.is_green
        /\ wire.historical_sections = <<>>
        /\ wire.coverage_state = "future_partial"
        THEN DecodeSuccess(DecodedUnknownCoverage(wire))
    ELSE DecodeError("invalidAssessment", wire.schema_version)

AcceptedResult == Decode(EncodePartial)
EmptyResult == Decode(EncodeEmpty)
UnsupportedError == Decode(UnsupportedWire)

VARIABLES phase, wire, decoded, result, published, history
vars == <<phase, wire, decoded, result, published, history>>
ModelHistoryBound == Len(history) <= 2

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ wire = AbsentAssessmentJson
    /\ decoded = AbsentAssessmentJson
    /\ result = AbsentAssessmentJson
    /\ published = AbsentAssessmentJson
    /\ history = <<>>

ReceivePartial ==
    /\ phase = "ready"
    /\ Scenario \in {"happy", "failure"}
    /\ phase' = "accepted"
    /\ wire' = EncodePartial
    /\ decoded' = AbsentAssessmentJson
    /\ result' = AbsentAssessmentJson
    /\ published' = AbsentAssessmentJson
    /\ UNCHANGED history

DecodePartial ==
    IF phase = "accepted" THEN
        /\ Decode(wire) = AcceptedResult
        /\ phase' = "published"
        /\ decoded' = Decode(wire).report
        /\ result' = Decode(wire)
        /\ published' = wire
        /\ history' = Append(history, Decode(wire))
        /\ UNCHANGED wire
    ELSE FALSE

StartUnknownCoverage ==
    /\ phase = "ready"
    /\ Scenario \in {"unknownCoverage", "misclaimedGreen"}
    /\ phase' = "unknownEncoded"
    /\ wire' = IF Scenario = "misclaimedGreen" THEN MisclaimedGreenWire ELSE UnknownCoverageWire
    /\ decoded' = AbsentAssessmentJson
    /\ result' = AbsentAssessmentJson
    /\ published' = AbsentAssessmentJson
    /\ UNCHANGED history

DecodeUnknownCoverage ==
    IF phase = "unknownEncoded" /\ Scenario = "unknownCoverage" THEN
        /\ Decode(wire) = Decode(UnknownCoverageWire)
        /\ phase' = "unknownDecoded"
        /\ decoded' = Decode(wire).report
        /\ result' = Decode(wire)
        /\ UNCHANGED <<wire, published, history>>
    ELSE FALSE

PublishUnknownCoverage ==
    /\ phase = "unknownDecoded"
    /\ phase' = "unknownPublished"
    /\ published' = wire
    /\ history' = Append(history, result)
    /\ UNCHANGED <<wire, decoded, result>>

ClearUnknownBeforeReplacement ==
    /\ phase = "unknownPublished"
    /\ phase' = "unknownCleared"
    /\ wire' = MisclaimedGreenWire
    /\ decoded' = AbsentAssessmentJson
    /\ result' = AbsentAssessmentJson
    /\ published' = AbsentAssessmentJson
    /\ UNCHANGED history

RejectMisclaimedGreen ==
    IF phase = "unknownCleared" /\ Scenario = "unknownCoverage" THEN
        /\ Decode(wire) = Decode(MisclaimedGreenWire)
        /\ phase' = "greenRejected"
        /\ decoded' = AbsentAssessmentJson
        /\ result' = Decode(wire)
        /\ published' = AbsentAssessmentJson
        /\ UNCHANGED <<wire, history>>
    ELSE FALSE

RecoverUnknownCoverage ==
    /\ phase = "greenRejected"
    /\ phase' = "unknownRecovered"
    /\ wire' = UnknownCoverageWire
    /\ decoded' = Decode(UnknownCoverageWire).report
    /\ result' = Decode(UnknownCoverageWire)
    /\ published' = UnknownCoverageWire
    /\ history' = Append(history, Decode(UnknownCoverageWire))

RejectInitialMisclaimedGreen ==
    IF phase = "unknownEncoded" /\ Scenario = "misclaimedGreen" THEN
        /\ wire = MisclaimedGreenWire
        /\ Decode(wire) = Decode(MisclaimedGreenWire)
        /\ phase' = "greenRejected"
        /\ decoded' = AbsentAssessmentJson
        /\ result' = Decode(wire)
        /\ published' = AbsentAssessmentJson
        /\ UNCHANGED <<wire, history>>
    ELSE FALSE

ClearBeforeReplacement ==
    /\ phase = "published"
    /\ Scenario = "failure"
    /\ phase' = "failureCleared"
    /\ wire' = UnsupportedWire
    /\ decoded' = AbsentAssessmentJson
    /\ result' = AbsentAssessmentJson
    /\ published' = AbsentAssessmentJson
    /\ UNCHANGED history

RejectUnsupportedVersion ==
    IF phase = "failureCleared" THEN
        /\ Decode(wire) = UnsupportedError
        /\ phase' = "rejected"
        /\ decoded' = AbsentAssessmentJson
        /\ result' = Decode(wire)
        /\ published' = AbsentAssessmentJson
        /\ UNCHANGED <<wire, history>>
    ELSE FALSE

RecoverPartial ==
    /\ phase = "rejected"
    /\ phase' = "recovered"
    /\ wire' = EncodePartial
    /\ decoded' = Decode(EncodePartial).report
    /\ result' = Decode(EncodePartial)
    /\ published' = EncodePartial
    /\ history' = Append(history, Decode(EncodePartial))

StartEmpty ==
    /\ phase = "ready"
    /\ Scenario = "edge"
    /\ phase' = "emptyEncoded"
    /\ wire' = EncodeEmpty
    /\ decoded' = AbsentAssessmentJson
    /\ result' = AbsentAssessmentJson
    /\ published' = AbsentAssessmentJson
    /\ UNCHANGED history

DecodeEmpty ==
    IF phase = "emptyEncoded" THEN
        /\ Decode(wire) = EmptyResult
        /\ phase' = "emptyDecoded"
        /\ decoded' = Decode(wire).report
        /\ result' = Decode(wire)
        /\ UNCHANGED <<wire, published, history>>
    ELSE FALSE

PublishEmpty ==
    /\ phase = "emptyDecoded"
    /\ phase' = "emptyPublished"
    /\ published' = wire
    /\ history' = Append(history, Decode(wire))
    /\ UNCHANGED <<wire, decoded, result>>

Finish ==
    /\ phase \in {"published", "recovered", "emptyPublished", "unknownPublished", "unknownRecovered"}
    /\ Scenario = IF phase = "emptyPublished" THEN "edge" ELSE IF phase = "recovered" THEN "failure" ELSE IF phase \in {"unknownPublished", "unknownRecovered"} THEN "unknownCoverage" ELSE "happy"
    /\ phase' = "done"
    /\ UNCHANGED <<wire, decoded, result, published, history>>

Terminal == phase = "done" /\ UNCHANGED vars
Next == ReceivePartial \/ DecodePartial \/ ClearBeforeReplacement \/ RejectUnsupportedVersion \/ RecoverPartial \/ StartEmpty \/ DecodeEmpty \/ PublishEmpty \/ StartUnknownCoverage \/ DecodeUnknownCoverage \/ PublishUnknownCoverage \/ ClearUnknownBeforeReplacement \/ RejectMisclaimedGreen \/ RecoverUnknownCoverage \/ RejectInitialMisclaimedGreen \/ Finish \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in Phases
    /\ wire \in {AbsentAssessmentJson, EncodePartial, EncodeEmpty, UnsupportedWire, MalformedExtensionWire, UnknownCoverageWire, MisclaimedGreenWire}
    /\ decoded \in {AbsentAssessmentJson, DecodedPartial(EncodePartial), DecodedEmpty(EncodeEmpty), Decode(UnknownCoverageWire).report}
    /\ result \in {AbsentAssessmentJson, AcceptedResult, EmptyResult, UnsupportedError, Decode(UnknownCoverageWire), DecodeError("invalidGreenClaim", SupportedSchemaVersion)}
    /\ published \in {AbsentAssessmentJson, EncodePartial, EncodeEmpty, UnknownCoverageWire}
    /\ history \in {<<>>, <<AcceptedResult>>, <<AcceptedResult, AcceptedResult>>, <<EmptyResult>>, <<Decode(UnknownCoverageWire)>>, <<Decode(UnknownCoverageWire), Decode(UnknownCoverageWire)>>}

PartialFieldsPreserved ==
    /\ Decode(EncodePartial) = AcceptedResult
    /\ Decode(EncodePartial).report.sections[1] = EncodeSection(PartialSection)
    /\ Decode(EncodePartial).report.sections[1]["coverage"]["eligible_resources"] = JSONNull
    /\ Decode(EncodePartial).report.sections[1]["coverage"]["expected_scopes"] = JSONNull
    /\ Decode(EncodePartial).report.sections[1]["coverage"]["unknown_resources"] = 1
    /\ Decode(EncodePartial).report.isGreen = PartialView.isGreen
    /\ Decode(EncodePartial).report.extensions.raw_extensions.values = ExactExtensionNumberLexemes

CanonicalRoundTrip ==
    /\ (IF phase \in {"published", "recovered"} THEN
         /\ decoded = DecodedPartial(EncodePartial)
         /\ published = EncodePartial
         /\ published.sections[1].coverage.eligible_resources = JSONNull
         /\ published.sections[1].coverage.expected_scopes = JSONNull
         /\ published.schema_version = SupportedSchemaVersion
         /\ published.coverage_state = "reported"
         /\ published.future_number_lexemes = ExactExtensionNumberLexemes
         /\ decoded.extensions.raw_extensions.values = ExactExtensionNumberLexemes
       ELSE TRUE)
    /\ (IF phase = "emptyPublished" THEN
         /\ decoded = DecodedEmpty(EncodeEmpty)
         /\ published = EncodeEmpty
         /\ published.sections = <<>>
         /\ published.coverage_state = "empty"
         /\ published.future_number_lexemes = ExactExtensionNumberLexemes
         /\ decoded.extensions.raw_extensions.values = ExactExtensionNumberLexemes
       ELSE TRUE)
    /\ (IF phase = "done" /\ Scenario = "happy" THEN
         /\ decoded = DecodedPartial(EncodePartial)
         /\ published = EncodePartial
         /\ result = AcceptedResult
       ELSE TRUE)
    /\ (IF phase = "done" /\ Scenario = "failure" THEN
         /\ decoded = DecodedPartial(EncodePartial)
         /\ published = EncodePartial
         /\ result = AcceptedResult
       ELSE TRUE)
    /\ (IF phase = "done" /\ Scenario = "edge" THEN
         /\ decoded = DecodedEmpty(EncodeEmpty)
         /\ published = EncodeEmpty
         /\ result = EmptyResult
       ELSE TRUE)
    /\ (IF phase \in {"unknownPublished", "unknownRecovered", "done"} /\ Scenario = "unknownCoverage" THEN
         /\ decoded = Decode(UnknownCoverageWire).report
         /\ decoded.coverageState = "future_partial"
         /\ ~decoded.isGreen
         /\ published = UnknownCoverageWire
         /\ result = Decode(UnknownCoverageWire)
         /\ Len(history) \in {1, 2}
       ELSE TRUE)

FailClosedReplacement ==
    /\ (IF phase = "failureCleared" THEN published = AbsentAssessmentJson /\ result = AbsentAssessmentJson ELSE TRUE)
    /\ (IF phase = "rejected" THEN
         /\ result = DecodeError("unsupportedSchemaVersion", UnsupportedSchemaVersion)
         /\ published = AbsentAssessmentJson
         /\ decoded = AbsentAssessmentJson
       ELSE TRUE)
    /\ (IF phase \in {"greenRejected", "unknownCleared"} THEN
         published = AbsentAssessmentJson /\ decoded = AbsentAssessmentJson
       ELSE TRUE)
    /\ (IF phase = "greenRejected" THEN
         result = DecodeError("invalidGreenClaim", SupportedSchemaVersion)
       ELSE TRUE)

NoUnknownOrPartialSuccess ==
    /\ (IF result = AcceptedResult THEN
         /\ result.report.sections[1]["status"] = "partial"
         /\ ~result.report.isGreen
         /\ result.report.sections[1]["coverage"]["eligible_resources"] = JSONNull
         /\ result.report.sections[1]["coverage"]["expected_scopes"] = JSONNull
         /\ result.report.sections[1]["coverage"]["unknown_resources"] = 1
       ELSE TRUE)
    /\ (IF result = EmptyResult THEN
         result.report.sections = <<>> /\ ~result.report.isGreen
       ELSE TRUE)
    /\ (IF phase = "done" /\ Scenario = "failure" THEN
         history = <<AcceptedResult, AcceptedResult>>
       ELSE TRUE)
    /\ (IF result = Decode(UnknownCoverageWire) THEN
         IF result.report.coverageState = "future_partial" THEN ~result.report.isGreen ELSE TRUE
       ELSE TRUE)
    /\ (IF phase = "done" /\ Scenario = "unknownCoverage" THEN
         /\ history \in {<<Decode(UnknownCoverageWire)>>,
                         <<Decode(UnknownCoverageWire), Decode(UnknownCoverageWire)>>}
         /\ \A index \in 1..Len(history) : history[index] = Decode(UnknownCoverageWire)
         /\ published = UnknownCoverageWire
         /\ ~result.report.isGreen
       ELSE TRUE)
    /\ (IF Scenario = "misclaimedGreen" /\ phase = "greenRejected" THEN
         /\ result = DecodeError("invalidGreenClaim", SupportedSchemaVersion)
         /\ published = AbsentAssessmentJson
         /\ decoded = AbsentAssessmentJson
       ELSE TRUE)

MalformedExtensionRejected == Decode(MalformedExtensionWire) = DecodeError("invalidAssessment", SupportedSchemaVersion)
OptionalExtensionAccepted ==
    /\ Decode(EmptyWithoutExtensionWire).kind = "success"
    /\ Decode(EmptyWithoutExtensionWire).report.coverageState = "empty"
    /\ Decode(EmptyWithoutExtensionWire).report.extensions.raw_extensions = [key \in {} |-> key]
Safety == OptionalExtensionAccepted /\ TypeOK /\ ModelHistoryBound /\ PartialFieldsPreserved /\ CanonicalRoundTrip /\ FailClosedReplacement /\ NoUnknownOrPartialSuccess /\ MalformedExtensionRejected

ReachedHappy == IF Scenario = "happy" THEN phase = "done" /\ result = AcceptedResult /\ published = EncodePartial /\ history = <<AcceptedResult>> ELSE FALSE
ReachedFailureAndRecovery == IF Scenario = "failure" THEN phase = "done" /\ result = AcceptedResult /\ published = EncodePartial /\ history = <<AcceptedResult, AcceptedResult>> ELSE FALSE
ReachedEdge == IF Scenario = "edge" THEN phase = "done" /\ result = EmptyResult /\ published = EncodeEmpty /\ history = <<EmptyResult>> ELSE FALSE
ReachedUnknownCoverage == IF Scenario = "unknownCoverage" /\ phase = "done" THEN result = Decode(UnknownCoverageWire) /\ result.report.coverageState = "future_partial" /\ ~result.report.isGreen /\ published = UnknownCoverageWire /\ history = <<Decode(UnknownCoverageWire), Decode(UnknownCoverageWire)>> ELSE FALSE
ReachedMisclaimedGreen == IF Scenario = "misclaimedGreen" /\ phase = "greenRejected" THEN result = DecodeError("invalidGreenClaim", SupportedSchemaVersion) /\ published = AbsentAssessmentJson /\ decoded = AbsentAssessmentJson ELSE FALSE
NotReachedUnknownCoverage == ~ReachedUnknownCoverage
NotReachedMisclaimedGreen == ~ReachedMisclaimedGreen
NotReachedHappy == ~ReachedHappy
NotReachedFailureAndRecovery == ~ReachedFailureAndRecovery
NotReachedEdge == ~ReachedEdge
====
