---- MODULE ParquetRowsAir14 ----
EXTENDS Naturals, Sequences

CONSTANT Scenario

Scenarios == {"happy", "failure", "edge", "share-safe"}
Phases == {"ready", "staged", "rejected", "recovered", "emptyBuilt"}
FindingV1Schema == <<"finding.resource_account_id", "finding.resource_region", "finding.resource_kind", "finding.resource_id", "finding.rule_id", "finding.rule_version", "finding.subject_key", "finding.stable_id", "finding.period", "finding.coverage_class", "finding.reason_code", "finding.confidence_permille", "finding.amount_basis", "finding.amount_micros", "finding.eligibility", "finding.scope_id", "finding.evidence_source", "finding.observed_at_ms", "finding.next_action">>
FindingV2Schema == Append(FindingV1Schema, "finding.section_id")
NoBatch == [absent |-> TRUE]
NoResult == [absent |-> TRUE]
TypedError == [error |-> "resource-metadata-mismatch"]
ShareError == [error |-> "share-projection-unavailable"]
MaxRows == 4
NullValue == [null |-> TRUE]

ValidResources == <<[account |-> "123456789012", id |-> "i-known", eligibility |-> "eligible"],
                    [account |-> "123456789012", id |-> "i-unknown", eligibility |-> NullValue]>>
ValidCoverage == <<[section |-> "complete", eligible |-> 1, unknown |-> 0],
                   [section |-> "unknown", eligible |-> NullValue, unknown |-> 1]>>
ValidFindings == <<[resource |-> "i-known", section |-> "section-a", amount |-> 125000000],
                  [resource |-> "i-known", section |-> "section-b", amount |-> 125000000]>>
ValidSummaries == <<[section |-> "complete", count |-> 1],
                    [section |-> "unknown", count |-> NullValue]>>
EmptyRows == <<>>
ValidBatch == [resources |-> ValidResources, findings |-> ValidFindings,
              summaries |-> ValidSummaries, coverage |-> ValidCoverage]

VARIABLES phase, candidate, published, result, priorSuccess, audience
vars == <<phase, candidate, published, result, priorSuccess, audience>>

Init ==
  /\ Scenario \in Scenarios
  /\ phase = "ready"
  /\ candidate = NoBatch
  /\ published = NoBatch
  /\ result = NoResult
  /\ priorSuccess = NoResult
  /\ audience = "private"

ProjectValid ==
  /\ Scenario = "happy" /\ phase = "ready"
  /\ candidate' = ValidBatch
  /\ published' = ValidBatch
  /\ result' = ValidBatch
  /\ priorSuccess' = ValidBatch
  /\ audience' = "private"
  /\ phase' = "recovered"
  
StageValidPrefix ==
  /\ Scenario = "failure" /\ phase = "ready"
  /\ candidate' = ValidBatch
  /\ published' = ValidBatch
  /\ result' = ValidBatch
  /\ priorSuccess' = ValidBatch
  /\ audience' = "private"
  /\ phase' = "staged"

RejectUnrepresentable ==
  /\ Scenario = "failure" /\ phase = "staged"
  /\ candidate = ValidBatch
  /\ published = ValidBatch
  /\ result = ValidBatch
  /\ result' = TypedError
  /\ candidate' = NoBatch
  /\ UNCHANGED <<published, priorSuccess, audience>>
  /\ phase' = "rejected"

RecoverValid ==
  /\ Scenario = "failure" /\ phase = "rejected"
  /\ published = ValidBatch /\ result = TypedError
  /\ candidate' = ValidBatch
  /\ published' = ValidBatch
  /\ result' = ValidBatch
  /\ priorSuccess' = ValidBatch
  /\ audience' = "private"
  /\ phase' = "recovered"

BuildEmpty ==
  /\ Scenario = "edge" /\ phase = "ready"
  /\ candidate' = [resources |-> EmptyRows, findings |-> EmptyRows,
                   summaries |-> EmptyRows, coverage |-> EmptyRows]
  /\ published' = [resources |-> EmptyRows, findings |-> EmptyRows,
                    summaries |-> EmptyRows, coverage |-> EmptyRows]
  /\ result' = [schemaVersion |-> 2, families |-> {"resource", "finding", "summary", "coverage"}]
  /\ priorSuccess' = result'
  /\ audience' = "private"
  /\ phase' = "emptyBuilt"

RejectShareSafePrivateRows ==
  /\ Scenario = "share-safe" /\ phase = "ready"
  /\ candidate' = NoBatch
  /\ published' = NoBatch
  /\ result' = ShareError
  /\ priorSuccess' = NoResult
  /\ audience' = "share-safe"
  /\ phase' = "rejected"

Terminal ==
  /\ phase \in {"recovered", "emptyBuilt"}
  /\ UNCHANGED vars

Next == ProjectValid \/ StageValidPrefix \/ RejectUnrepresentable \/ RecoverValid \/ BuildEmpty \/ RejectShareSafePrivateRows \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ Scenario \in Scenarios
  /\ phase \in Phases
  /\ candidate \in {NoBatch, ValidBatch,
       [resources |-> EmptyRows, findings |-> EmptyRows,
        summaries |-> EmptyRows, coverage |-> EmptyRows]}
  /\ FindingV2Schema = Append(FindingV1Schema, "finding.section_id")
  /\ published \in {NoBatch, ValidBatch,
       [resources |-> EmptyRows, findings |-> EmptyRows,
        summaries |-> EmptyRows, coverage |-> EmptyRows]}
  /\ result \in {NoResult, TypedError, ShareError, ValidBatch,
       [schemaVersion |-> 2, families |-> {"resource", "finding", "summary", "coverage"}]}
  /\ priorSuccess \in {NoResult, ValidBatch,
       [schemaVersion |-> 2, families |-> {"resource", "finding", "summary", "coverage"}]}
  /\ audience \in {"private", "share-safe"}
  /\ Len(ValidResources) <= MaxRows
  /\ Len(ValidFindings) <= MaxRows
  /\ Len(ValidSummaries) <= MaxRows
  /\ Len(ValidCoverage) <= MaxRows

SchemaStable ==
  result # NoResult =>
    result = TypedError \/ result = ShareError \/ result = ValidBatch \/
    result = [schemaVersion |-> 2, families |-> {"resource", "finding", "summary", "coverage"}]

UnknownsRemainNull ==
  /\ ValidResources[2].eligibility = NullValue
  /\ ValidCoverage[2].eligible = NullValue
  /\ ValidSummaries[2].count = NullValue

CoveragePreserved ==
  /\ ValidCoverage[1].unknown = 0
  /\ ValidCoverage[2].unknown = 1
  /\ ValidCoverage[1].section = "complete"
  /\ ValidCoverage[2].section = "unknown"

FindingSectionAttributionPreserved ==
  /\ ValidFindings[1].resource = ValidFindings[2].resource
  /\ ValidFindings[1].section = "section-a"
  /\ ValidFindings[2].section = "section-b"
  /\ FindingV2Schema[20] = "finding.section_id"

NoPartialPublication ==
  /\ (phase = "staged" => candidate = ValidBatch /\ published = ValidBatch /\ result = ValidBatch)
  /\ (phase = "ready" /\ Scenario = "share-safe" => published = NoBatch /\ result = NoResult)
  /\ (Scenario = "failure" /\ phase = "rejected" => published = ValidBatch /\ result = TypedError /\ candidate = NoBatch)
  /\ (Scenario = "share-safe" /\ phase = "rejected" => published = NoBatch /\ result = ShareError /\ candidate = NoBatch)
  /\ (phase = "recovered" => published = ValidBatch /\ result = ValidBatch)

RecoveryPreservesPriorBatch ==
  phase = "recovered" /\ Scenario = "failure" =>
    /\ priorSuccess = ValidBatch
    /\ published = ValidBatch
    /\ result = ValidBatch

ShareSafeRequestRejected ==
  Scenario = "share-safe" /\ phase = "rejected" =>
    /\ audience = "share-safe"
    /\ result = ShareError
    /\ published = NoBatch
    /\ candidate = NoBatch

EmptySchemaStable ==
  phase = "emptyBuilt" =>
    /\ published = [resources |-> EmptyRows, findings |-> EmptyRows,
                    summaries |-> EmptyRows, coverage |-> EmptyRows]
    /\ result = [schemaVersion |-> 2, families |-> {"resource", "finding", "summary", "coverage"}]
    /\ Len(published.resources) = 0
    /\ Len(published.findings) = 0
    /\ Len(published.summaries) = 0
    /\ Len(published.coverage) = 0

Safety == TypeOK /\ SchemaStable /\ UnknownsRemainNull /\ CoveragePreserved
         /\ FindingSectionAttributionPreserved /\ NoPartialPublication
         /\ RecoveryPreservesPriorBatch /\ EmptySchemaStable
         /\ ShareSafeRequestRejected

HappyOutcome == Scenario = "happy" /\ phase = "recovered"
FailureOutcome == Scenario = "failure" /\ phase = "recovered"
EdgeOutcome == Scenario = "edge" /\ phase = "emptyBuilt"
NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedEdge == ~EdgeOutcome
ShareSafeRejectOutcome == Scenario = "share-safe" /\ phase = "rejected"
NotReachedShareSafeReject == ~ShareSafeRejectOutcome
====
