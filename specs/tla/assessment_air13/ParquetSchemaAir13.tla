---- MODULE ParquetSchemaAir13 ----
EXTENDS Naturals, Sequences

CONSTANT Scenario

Scenarios == {"happy", "failure", "edge"}
Phases == {"ready", "prepared", "rejected", "recovered", "emptyBuilt", "emptyPrepared", "oversizedRejected"}
MetadataPhases == {"ready", "rejected", "recovered"}
NoSchema == [absent |-> TRUE]
NoPlan == [absent |-> TRUE]
ErrorResult == [error |-> "schema-rejected"]
MetadataError == [error |-> "resource-metadata-mismatch"]
MaxColumns == 64
MaxRows == 4096
ResourceBatchAdmitted(count) == count <= MaxRows
BoundaryCheck(count) ==
  /\ count = MaxRows
  /\ ResourceBatchAdmitted(count)
  /\ ~ResourceBatchAdmitted(MaxRows + 1)
ResourceIdentity(id) ==
  [account |-> "123456789012", region |-> "us-east-1",
   kind |-> "AWS::EC2::Instance", id |-> id]
CoveredResource == ResourceIdentity("i-known")
WrongResourceMetadata == ResourceIdentity("i-wrong")
CorrectResourceMetadata == ResourceIdentity("i-known")
ResourceMetadataMatches(resource, metadata) == resource = metadata
NullValue == [null |-> TRUE]

Field(name, physicalType, nullable, unknownCapable) ==
  [name |-> name, physicalType |-> physicalType,
   nullable |-> nullable, unknownCapable |-> unknownCapable]

Columns ==
  <<Field("resource.account_id", "Utf8", TRUE, TRUE),
    Field("resource.region", "Utf8", TRUE, TRUE),
    Field("resource.kind", "Utf8", TRUE, TRUE),
    Field("resource.id", "Utf8", TRUE, TRUE),
    Field("ownership.owner", "Utf8", TRUE, TRUE),
    Field("ownership.status", "Utf8", TRUE, TRUE),
    Field("lifecycle.status", "Utf8", TRUE, TRUE),
    Field("lifecycle.observed_at_ms", "UInt64", TRUE, TRUE),
    Field("resource.eligibility", "Utf8", TRUE, TRUE),
    Field("resource.observed", "Boolean", FALSE, FALSE),
    Field("resource.section_id", "Utf8", FALSE, FALSE),
    Field("finding.resource_account_id", "Utf8", TRUE, TRUE),
    Field("finding.resource_region", "Utf8", TRUE, TRUE),
    Field("finding.resource_kind", "Utf8", TRUE, TRUE),
    Field("finding.resource_id", "Utf8", TRUE, TRUE),
    Field("finding.rule_id", "Binary", FALSE, FALSE),
    Field("finding.rule_version", "Binary", FALSE, FALSE),
    Field("finding.subject_key", "Binary", FALSE, FALSE),
    Field("finding.stable_id", "FixedSizeBinary32", FALSE, FALSE),
    Field("finding.period", "UInt64", FALSE, FALSE),
    Field("finding.coverage_class", "Utf8", FALSE, FALSE),
    Field("finding.reason_code", "Utf8", FALSE, FALSE),
    Field("finding.confidence_permille", "UInt16", FALSE, FALSE),
    Field("finding.amount_basis", "Utf8", FALSE, FALSE),
    Field("finding.amount_micros", "UInt64", TRUE, TRUE),
    Field("finding.eligibility", "Utf8", TRUE, TRUE),
    Field("finding.scope_id", "Binary", TRUE, TRUE),
    Field("finding.evidence_source", "Binary", FALSE, FALSE),
    Field("finding.observed_at_ms", "UInt64", FALSE, FALSE),
    Field("finding.next_action", "Utf8", FALSE, FALSE),
    Field("findings.section_id", "Utf8", FALSE, FALSE),
    Field("findings.count", "UInt32", TRUE, TRUE),
    Field("findings.fresh_count", "UInt32", TRUE, TRUE),
    Field("findings.partial_count", "UInt32", TRUE, TRUE),
    Field("findings.stale_count", "UInt32", TRUE, TRUE),
    Field("findings.no_coverage_count", "UInt32", TRUE, TRUE),
    Field("findings.unreadable_count", "UInt32", TRUE, TRUE),
    Field("coverage.section_id", "Utf8", FALSE, FALSE),
    Field("coverage.eligible_resources", "UInt32", TRUE, TRUE),
    Field("coverage.observed_resources", "UInt32", TRUE, TRUE),
    Field("coverage.default_resources", "UInt32", TRUE, TRUE),
    Field("coverage.observed_default_resources", "UInt32", TRUE, TRUE),
    Field("coverage.unknown_resources", "UInt32", FALSE, FALSE),
    Field("coverage.expected_scopes", "UInt32", TRUE, TRUE),
    Field("coverage.complete_scopes", "UInt32", FALSE, FALSE),
    Field("coverage.partial_scopes", "UInt32", FALSE, FALSE),
    Field("coverage.unavailable_scopes", "UInt32", FALSE, FALSE),
    Field("coverage.unknown_scopes", "UInt32", FALSE, FALSE),
    Field("coverage.observed_at_ms", "UInt64", FALSE, FALSE),
    Field("coverage.complete", "Boolean", TRUE, TRUE),
    Field("coverage.status", "Utf8", TRUE, TRUE)>>

CanonicalSchema == [version |-> 1, columns |-> Columns]
BadColumn == Field("ownership.owner", "Utf8", FALSE, TRUE)
InvalidSchema == [CanonicalSchema EXCEPT !.columns[5] = BadColumn]
SchemaAdmissible(schema) ==
  /\ Len(schema.columns) <= MaxColumns
  /\ \A i \in 1..Len(schema.columns):
       schema.columns[i].unknownCapable => schema.columns[i].nullable
SchemaTyped(schema) ==
  /\ schema.version = 1
  /\ Len(schema.columns) = Len(Columns)
  /\ \A i \in 1..Len(Columns): schema.columns[i] = Columns[i]

KnownSection ==
  [account |-> "123456789012", region |-> "us-east-1",
   kind |-> "AWS::EC2::Instance", id |-> "i-known",
   owner |-> "team-a", lifecycle |-> "active", status |-> "complete",
   findings |-> 2, findingsEvidenceComplete |-> TRUE, fresh |-> 2, partial |-> 0,
   stale |-> 0, noCoverage |-> 0, unreadable |-> 0,
   summaryCount |-> 2, summaryFresh |-> 2, summaryPartial |-> 0,
   summaryStale |-> 0, summaryNoCoverage |-> 0, summaryUnreadable |-> 0,
   eligibleResources |-> 2, observedResources |-> 2, expectedScopes |-> 0]
UnknownSection ==
  [account |-> "123456789012", region |-> "us-east-1",
   kind |-> "AWS::EC2::Instance", id |-> "i-unknown",
   owner |-> NullValue, lifecycle |-> NullValue, status |-> "unknown",
   findings |-> 0, findingsEvidenceComplete |-> FALSE, fresh |-> 0, partial |-> 0,
   stale |-> 0, noCoverage |-> 0, unreadable |-> 0,
   summaryCount |-> NullValue, summaryFresh |-> NullValue, summaryPartial |-> NullValue,
   summaryStale |-> NullValue, summaryNoCoverage |-> NullValue, summaryUnreadable |-> NullValue,
   eligibleResources |-> NullValue, observedResources |-> NullValue,
   expectedScopes |-> NullValue]
PartialSection ==
  [KnownSection EXCEPT
    !.status = "partial",
    !.findings = 1,
    !.findingsEvidenceComplete = FALSE,
    !.fresh = 1,
    !.partial = 0,
    !.stale = 0,
    !.noCoverage = 0,
    !.unreadable = 0,
    !.summaryCount = 1,
    !.summaryFresh = 1,
    !.summaryPartial = NullValue,
    !.summaryStale = NullValue,
    !.summaryNoCoverage = NullValue,
    !.summaryUnreadable = NullValue]
PartialEmptySection ==
  [PartialSection EXCEPT
    !.findings = 0,
    !.fresh = 0,
    !.partial = 0,
    !.stale = 0,
    !.noCoverage = 0,
    !.unreadable = 0,
    !.summaryCount = NullValue,
    !.summaryFresh = NullValue,
    !.summaryPartial = NullValue,
    !.summaryStale = NullValue,
    !.summaryNoCoverage = NullValue,
    !.summaryUnreadable = NullValue]
CompleteEmptySection ==
  [KnownSection EXCEPT
    !.findings = 0,
    !.fresh = 0,
    !.partial = 0,
    !.stale = 0,
    !.noCoverage = 0,
    !.unreadable = 0,
    !.summaryCount = 0,
    !.summaryFresh = 0,
    !.summaryPartial = 0,
    !.summaryStale = 0,
    !.summaryNoCoverage = 0,
    !.summaryUnreadable = 0]
ValidBatch == <<KnownSection, UnknownSection>>
EmptyBatch == <<>>

VARIABLES phase, candidate, result, batch, priorSuccess, resourceCount, metadataPhase, metadataResult, metadataSuccess
vars == <<phase, candidate, result, batch, priorSuccess, resourceCount, metadataPhase, metadataResult, metadataSuccess>>

Init ==
  /\ Scenario \in Scenarios
  /\ phase = "ready"
  /\ candidate = NoSchema
  /\ result = NoPlan
  /\ batch = EmptyBatch
  /\ priorSuccess = NoPlan
  /\ resourceCount \in {MaxRows, MaxRows + 1}
  /\ metadataPhase = "ready"
  /\ metadataResult = NoPlan
  /\ metadataSuccess = FALSE

BuildAndPrepare ==
  /\ Scenario = "happy" /\ phase = "ready"
  /\ SchemaAdmissible(CanonicalSchema) /\ SchemaTyped(CanonicalSchema)
  /\ ResourceBatchAdmitted(resourceCount)
  /\ candidate' = CanonicalSchema /\ result' = CanonicalSchema
  /\ batch' = ValidBatch /\ priorSuccess' = CanonicalSchema
  /\ UNCHANGED <<resourceCount, metadataPhase, metadataResult, metadataSuccess>>
  /\ phase' = "prepared"
FailureBuildAndPrepare ==
  /\ Scenario = "failure" /\ phase = "ready"
  /\ SchemaAdmissible(CanonicalSchema) /\ SchemaTyped(CanonicalSchema)
  /\ ResourceBatchAdmitted(resourceCount)
  /\ candidate' = CanonicalSchema /\ result' = CanonicalSchema
  /\ batch' = ValidBatch /\ priorSuccess' = CanonicalSchema
  /\ UNCHANGED <<resourceCount, metadataPhase, metadataResult, metadataSuccess>>
  /\ phase' = "prepared"
RejectOversizedBatch ==
  /\ Scenario = "failure" /\ phase = "ready" /\ resourceCount = MaxRows + 1
  /\ ~ResourceBatchAdmitted(resourceCount)
  /\ candidate' = NoSchema /\ result' = ErrorResult
  /\ batch' = EmptyBatch /\ priorSuccess' = NoPlan
  /\ UNCHANGED <<resourceCount, metadataPhase, metadataResult, metadataSuccess>>
  /\ phase' = "oversizedRejected"
RejectInvalidSchema ==
  /\ Scenario = "failure" /\ phase = "prepared"
  /\ candidate = CanonicalSchema /\ result = CanonicalSchema
  /\ priorSuccess = CanonicalSchema /\ batch = ValidBatch
  /\ ~SchemaAdmissible(InvalidSchema)
  /\ candidate' = InvalidSchema /\ result' = ErrorResult
  /\ UNCHANGED <<batch, priorSuccess, resourceCount, metadataPhase, metadataResult, metadataSuccess>>
  /\ phase' = "rejected"
RecoverAfterRejection ==
  /\ Scenario = "failure" /\ phase = "rejected"
  /\ candidate = InvalidSchema /\ result = ErrorResult
  /\ priorSuccess = CanonicalSchema /\ batch = ValidBatch
  /\ candidate' = CanonicalSchema /\ result' = CanonicalSchema
  /\ UNCHANGED <<batch, priorSuccess, resourceCount, metadataPhase, metadataResult, metadataSuccess>>
  /\ phase' = "recovered"
FinishRecovery ==
  /\ Scenario = "failure" /\ phase = "recovered"
  /\ UNCHANGED vars
EdgeBuild ==
  /\ Scenario = "edge" /\ phase = "ready"
  /\ SchemaAdmissible(CanonicalSchema) /\ SchemaTyped(CanonicalSchema)
  /\ ResourceBatchAdmitted(resourceCount)
  /\ candidate' = CanonicalSchema /\ result' = NoPlan
  /\ batch' = EmptyBatch /\ priorSuccess' = NoPlan
  /\ UNCHANGED <<resourceCount, metadataPhase, metadataResult, metadataSuccess>>
  /\ phase' = "emptyBuilt"
PrepareEmpty ==
  /\ Scenario = "edge" /\ phase = "emptyBuilt"
  /\ candidate = CanonicalSchema /\ batch = EmptyBatch
  /\ result' = CanonicalSchema /\ priorSuccess' = CanonicalSchema
  /\ UNCHANGED <<candidate, batch, resourceCount, metadataPhase, metadataResult, metadataSuccess>>
  /\ phase' = "emptyPrepared"
Terminal ==
  /\ phase \in {"prepared", "recovered", "emptyPrepared", "oversizedRejected"}
  /\ UNCHANGED vars
MetadataRejectWrongIdentity ==
  /\ metadataPhase = "ready"
  /\ ~ResourceMetadataMatches(CoveredResource, WrongResourceMetadata)
  /\ metadataPhase' = "rejected"
  /\ metadataResult' = MetadataError
  /\ metadataSuccess' = FALSE
  /\ UNCHANGED <<phase, candidate, result, batch, priorSuccess, resourceCount>>
MetadataRecoverCorrectIdentity ==
  /\ metadataPhase = "rejected"
  /\ ResourceMetadataMatches(CoveredResource, CorrectResourceMetadata)
  /\ metadataPhase' = "recovered"
  /\ metadataResult' = CanonicalSchema
  /\ metadataSuccess' = TRUE
  /\ UNCHANGED <<phase, candidate, result, batch, priorSuccess, resourceCount>>
Next == BuildAndPrepare \/ FailureBuildAndPrepare \/ RejectOversizedBatch \/ RejectInvalidSchema
       \/ RecoverAfterRejection \/ FinishRecovery \/ EdgeBuild \/ PrepareEmpty \/ Terminal
       \/ MetadataRejectWrongIdentity \/ MetadataRecoverCorrectIdentity
Spec == Init /\ [][Next]_vars

SummaryCount(section, observedCount) ==
  IF (section.status = "complete" /\ section.findingsEvidenceComplete)
       \/ observedCount > 0
  THEN observedCount
  ELSE NullValue
SectionWellFormed(section) ==
  /\ section.findings >= 0
  /\ section.fresh >= 0
  /\ section.partial >= 0
  /\ section.stale >= 0
  /\ section.noCoverage >= 0
  /\ section.unreadable >= 0
  /\ section.findings = section.fresh + section.partial + section.stale
       + section.noCoverage + section.unreadable
  /\ section.summaryCount = SummaryCount(section, section.findings)
  /\ section.summaryFresh = SummaryCount(section, section.fresh)
  /\ section.summaryPartial = SummaryCount(section, section.partial)
  /\ section.summaryStale = SummaryCount(section, section.stale)
  /\ section.summaryNoCoverage = SummaryCount(section, section.noCoverage)
  /\ section.summaryUnreadable = SummaryCount(section, section.unreadable)
TypeOK ==
  /\ Scenario \in Scenarios
  /\ phase \in Phases
  /\ candidate \in {NoSchema, CanonicalSchema, InvalidSchema}
  /\ result \in {NoPlan, ErrorResult, CanonicalSchema}
  /\ batch \in {EmptyBatch, ValidBatch}
  /\ priorSuccess \in {NoPlan, CanonicalSchema}
  /\ resourceCount \in {MaxRows, MaxRows + 1}
  /\ BoundaryCheck(MaxRows)
  /\ metadataPhase \in MetadataPhases
  /\ metadataResult \in {NoPlan, MetadataError, CanonicalSchema}
  /\ metadataSuccess \in BOOLEAN
  /\ Len(batch) <= MaxRows
  /\ SectionWellFormed(KnownSection)
  /\ SectionWellFormed(UnknownSection)
  /\ SectionWellFormed(PartialSection)
  /\ SectionWellFormed(PartialEmptySection)
  /\ SectionWellFormed(CompleteEmptySection)
ResourceBatchLimit ==
  /\ ResourceBatchAdmitted(MaxRows)
  /\ ~ResourceBatchAdmitted(MaxRows + 1)
  /\ ~ResourceMetadataMatches(CoveredResource, WrongResourceMetadata)
  /\ ResourceMetadataMatches(CoveredResource, CorrectResourceMetadata)
BatchAdmissionContract ==
  /\ (phase \in {"prepared", "rejected", "recovered", "emptyBuilt", "emptyPrepared"} => resourceCount = MaxRows)
  /\ (phase = "oversizedRejected" => resourceCount = MaxRows + 1)
  /\ BoundaryCheck(MaxRows)
  /\ (resourceCount = MaxRows => ResourceBatchAdmitted(resourceCount))
  /\ (resourceCount = MaxRows + 1 => ~ResourceBatchAdmitted(resourceCount))
OversizedBatchRejected ==
  phase = "oversizedRejected" =>
    /\ resourceCount = MaxRows + 1
    /\ result = ErrorResult
    /\ candidate = NoSchema
    /\ batch = EmptyBatch
    /\ priorSuccess = NoPlan
MetadataMismatchRejected ==
  /\ metadataPhase = "rejected"
  /\ metadataResult = MetadataError
  /\ ~metadataSuccess
  /\ ~ResourceMetadataMatches(CoveredResource, WrongResourceMetadata)
MetadataMismatchRecovered ==
  /\ metadataPhase = "recovered"
  /\ metadataResult = CanonicalSchema
  /\ metadataSuccess
  /\ ResourceMetadataMatches(CoveredResource, CorrectResourceMetadata)
MetadataRecoveryContract ==
  /\ (metadataPhase = "rejected" => MetadataMismatchRejected)
  /\ (metadataPhase = "recovered" => MetadataMismatchRecovered)

SchemaContract ==
  /\ SchemaTyped(CanonicalSchema)
  /\ SchemaAdmissible(CanonicalSchema)
  /\ ~SchemaAdmissible(InvalidSchema)
  /\ \A i \in 1..Len(Columns): Columns[i].unknownCapable => Columns[i].nullable
NoSyntheticUnknownZero ==
  /\ UnknownSection.owner = NullValue
  /\ UnknownSection.lifecycle = NullValue
  /\ UnknownSection.eligibleResources = NullValue
  /\ UnknownSection.observedResources = NullValue
  /\ UnknownSection.expectedScopes = NullValue
  /\ UnknownSection.findings = 0
  /\ ~UnknownSection.findingsEvidenceComplete
  /\ UnknownSection.status = "unknown"
  /\ KnownSection.findingsEvidenceComplete
  /\ KnownSection.findings = KnownSection.fresh + KnownSection.partial
       + KnownSection.stale + KnownSection.noCoverage + KnownSection.unreadable
  /\ UnknownSection.findings = UnknownSection.fresh + UnknownSection.partial
       + UnknownSection.stale + UnknownSection.noCoverage + UnknownSection.unreadable
  /\ KnownSection.eligibleResources = KnownSection.observedResources
BatchPreservesDomain ==
  /\ (batch = ValidBatch) =>
    /\ batch[1] = KnownSection /\ batch[2] = UnknownSection
    /\ batch[1].account = batch[2].account
    /\ batch[1].region = batch[2].region
    /\ batch[1].kind = batch[2].kind
    /\ batch[1].id # batch[2].id
    /\ batch[2].findings = 0
    /\ batch[2].findings = batch[2].fresh + batch[2].partial
         + batch[2].stale + batch[2].noCoverage + batch[2].unreadable
    /\ ~batch[2].findingsEvidenceComplete
    /\ batch[2].status = "unknown"

FailureKeepsPriorSuccess ==
  phase \in {"rejected", "recovered"} =>
    /\ (phase = "rejected" => candidate = InvalidSchema)
    /\ (phase = "recovered" => candidate = CanonicalSchema)
    /\ (phase = "rejected" => result = ErrorResult)
    /\ (phase = "recovered" => result = CanonicalSchema)
    /\ priorSuccess = CanonicalSchema
    /\ batch = ValidBatch
EmptyRetainsStableSchema ==
  phase \in {"emptyBuilt", "emptyPrepared"} =>
    /\ candidate = CanonicalSchema /\ batch = EmptyBatch
    /\ result = (IF phase = "emptyBuilt" THEN NoPlan ELSE CanonicalSchema)
    /\ (phase = "emptyBuilt" => priorSuccess = NoPlan)
    /\ (phase = "emptyPrepared" => priorSuccess = CanonicalSchema)
PartialEmptySummaryContract ==
  /\ PartialEmptySection.status = "partial"
  /\ PartialEmptySection.findings = 0
  /\ PartialEmptySection.summaryCount = NullValue
  /\ PartialEmptySection.summaryFresh = NullValue
  /\ PartialEmptySection.summaryPartial = NullValue
  /\ PartialEmptySection.summaryStale = NullValue
  /\ PartialEmptySection.summaryNoCoverage = NullValue
  /\ PartialEmptySection.summaryUnreadable = NullValue
SummaryProjectionContract ==
  /\ SectionWellFormed(KnownSection)
  /\ SectionWellFormed(PartialSection)
  /\ SectionWellFormed(PartialEmptySection)
  /\ SectionWellFormed(UnknownSection)
  /\ SectionWellFormed(CompleteEmptySection)
Safety == TypeOK /\ SchemaContract /\ NoSyntheticUnknownZero
          /\ BatchPreservesDomain /\ FailureKeepsPriorSuccess
          /\ EmptyRetainsStableSchema /\ SummaryProjectionContract
          /\ PartialEmptySummaryContract /\ ResourceBatchLimit
          /\ BatchAdmissionContract /\ OversizedBatchRejected
          /\ MetadataRecoveryContract

HappyOutcome == Scenario = "happy" /\ phase = "prepared"
                /\ result = CanonicalSchema /\ priorSuccess = CanonicalSchema
                /\ batch = ValidBatch
FailureOutcome == Scenario = "failure" /\ phase = "recovered"
                  /\ result = CanonicalSchema /\ priorSuccess = CanonicalSchema
EdgeOutcome == Scenario = "edge" /\ phase = "emptyPrepared"
               /\ result = CanonicalSchema /\ priorSuccess = CanonicalSchema
               /\ batch = EmptyBatch
NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedEdge == ~EdgeOutcome
====
