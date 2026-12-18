---- MODULE AssessmentAie02 ----
EXTENDS Naturals, Sequences, FiniteSets

Kinds == {"bucket"}
Rules == {"bucketAlpha", "bucketBeta"}
EligibleResource == "bucketEligible"
DefaultResource == "bucketDefault"
Resources == {EligibleResource, DefaultResource}
EligibleResources == {EligibleResource}
DefaultResources == {DefaultResource}
SharedField == [kind |-> "bucket", field |-> "shared"]
RuleSpecificField == [kind |-> "bucket", field |-> "bucketBetaOnly"]
RuleFields == [rule \in Rules |->
  IF rule = "bucketAlpha" THEN {SharedField}
  ELSE {SharedField, RuleSpecificField}]
ListScope == [kind |-> "bucket", operation |-> "ListBuckets"]
RuleSpecificScope == [kind |-> "bucket", operation |-> "GetBucketAcl"]
DetailScope == [kind |-> "bucket", operation |-> "GetBucketPolicy"]
RuleOperations == [rule \in Rules |->
  IF rule = "bucketAlpha" THEN {ListScope}
  ELSE {ListScope, RuleSpecificScope}]
RuleDetails == {[rule |-> rule, resource |-> EligibleResource,
                  field |-> "shared", operation |-> DetailScope] : rule \in Rules}
RequiredFields == UNION {RuleFields[rule] : rule \in Rules}
RequiredFieldsSequence == <<SharedField, RuleSpecificField>>
RequiredOperations == UNION {RuleOperations[rule] : rule \in Rules}
RequiredOperationsSequence == <<ListScope, RuleSpecificScope>>
DetailNeeds == {DetailScope}
FieldNames == {"shared", "bucketBetaOnly"}
Scopes == RequiredOperations \cup DetailNeeds
CoverageStates == {"pending", "partial", "verified", "unknown"}
PublicationStates == {"pending", "ready", "unknown"}
Stages == {"init", "ready", "partial", "partial-unsupported", "partial-unsupported-from-ready", "partial-bulk-unsupported-detail", "repeated", "adverse",
          "recovered", "conflict", "bulk-status-conflict", "covered-unsupported", "missing", "terminal"}

CompleteListObservation == [scope |-> ListScope, outcome |-> "complete"]
CompleteRuleSpecificObservation == [scope |-> RuleSpecificScope, outcome |-> "complete"]
CompleteDetailObservation == [scope |-> DetailScope, outcome |-> "complete"]
AdverseOutcomes == {"partial", "inaccessible", "unsupported", "failed", "unobserved"}
DetailObservation(outcome) == [scope |-> DetailScope, outcome |-> outcome]
RuleSpecificObservation(outcome) == [scope |-> RuleSpecificScope, outcome |-> outcome]
ScopeObservationUniverse == {CompleteListObservation, CompleteRuleSpecificObservation,
                             CompleteDetailObservation}
                            \cup {RuleSpecificObservation(outcome) : outcome \in AdverseOutcomes}
                            \cup {DetailObservation(outcome) : outcome \in AdverseOutcomes}
FullListBulkRow == [resource |-> EligibleResource, field |-> "shared",
                    source |-> ListScope, status |-> "verified"]
PartialListBulkRow == [resource |-> EligibleResource, field |-> "shared",
                       source |-> ListScope, status |-> "partial"]
FullRuleSpecificBulkRow == [resource |-> EligibleResource, field |-> "bucketBetaOnly",
                            source |-> RuleSpecificScope, status |-> "verified"]
FullDetailBulkRow == [resource |-> EligibleResource, field |-> "shared",
                     source |-> DetailScope, status |-> "verified"]
BulkEvidenceUniverse == {FullListBulkRow, PartialListBulkRow,
                         FullRuleSpecificBulkRow, FullDetailBulkRow}
FullBulkEvidence == {FullListBulkRow, FullRuleSpecificBulkRow}
PartialBulkEvidence == {PartialListBulkRow, FullRuleSpecificBulkRow}
AdverseCallEvidence == {FullListBulkRow, FullRuleSpecificBulkRow}
RecoveryBulkEvidence == {FullListBulkRow, FullRuleSpecificBulkRow}
FullBulkScopeEvidence == {CompleteListObservation, CompleteRuleSpecificObservation}
PartialDetailScopeEvidence == {CompleteListObservation, CompleteRuleSpecificObservation}
PartialUnsupportedDetailScopeEvidence == {CompleteListObservation, CompleteRuleSpecificObservation,
                                            DetailObservation("unsupported")}
AdverseScopeEvidence(outcome) == {CompleteListObservation,
                                  RuleSpecificObservation(outcome)}
ConflictingDetailScopeEvidence == {CompleteListObservation, CompleteRuleSpecificObservation,
                                   CompleteDetailObservation, DetailObservation("unsupported")}
CoveredUnsupportedDetailScopeEvidence == {CompleteListObservation,
                                          CompleteRuleSpecificObservation,
                                          DetailObservation("unsupported")}
RecoveryScopeEvidence == {CompleteListObservation, CompleteRuleSpecificObservation}

BulkStatusConflictEvidence == {CompleteListObservation, CompleteRuleSpecificObservation}

TargetedRequest == [resource |-> EligibleResource, field |-> "shared",
                    operation |-> DetailScope,
                    source_rules |-> <<"bucketAlpha", "bucketBeta">>]
TargetedSequences == {<<>>, <<TargetedRequest>>}
EmptyFields == <<>>
EmptyOperations == <<>>
EmptyBulkAssessments == {}
EmptyScopes == [scope \in Scopes |-> [scope |-> scope, state |-> "pending",
                                      outcome |-> "none", evidence |-> "none",
                                      reason |-> "none", source |-> "none"]]
EmptyCoverage == [resource \in Resources |-> [field \in FieldNames |-> "pending"]]

ScopeAssessment(scope, outcome) ==
  IF outcome = "complete"
  THEN [scope |-> scope, state |-> "verified", outcome |-> "complete",
        evidence |-> "complete", reason |-> "none", source |-> "none"]
  ELSE IF outcome \in AdverseOutcomes
       THEN [scope |-> scope, state |-> "unknown", outcome |-> outcome,
             evidence |-> outcome, reason |-> outcome, source |-> scope]
       ELSE IF outcome = "conflict"
            THEN [scope |-> scope, state |-> "unknown", outcome |-> "conflict",
                  evidence |-> "conflict", reason |-> "conflict", source |-> scope]
            ELSE [scope |-> scope, state |-> "pending", outcome |-> "none",
                  evidence |-> "none", reason |-> "none", source |-> "none"]
ScopeOutcomes(scope, evidence) ==
  {row.outcome : row \in {item \in evidence : item.scope = scope}}
ScopeConflict(scope, evidence) == Cardinality(ScopeOutcomes(scope, evidence)) > 1
ScopeAssessmentFor(scope, evidence) ==
  LET observations == {row \in evidence : row.scope = scope}
      outcomes == ScopeOutcomes(scope, evidence)
  IN IF observations = {} THEN ScopeAssessment(scope, "none")
     ELSE IF outcomes = {"complete"} THEN ScopeAssessment(scope, "complete")
          ELSE IF Cardinality(outcomes) = 1
               THEN ScopeAssessment(scope, (CHOOSE outcome \in outcomes : TRUE))
               ELSE ScopeAssessment(scope, "conflict")
ScopeAssessmentsFor(evidence) ==
  [scope \in Scopes |-> ScopeAssessmentFor(scope, evidence)]

BulkGroup(row) ==
  [resource |-> row.resource, field |-> row.field, source |-> row.source]
BulkGroupRows(group, bulkEvidence) ==
  {row \in bulkEvidence : row.resource = group.resource
                           /\ row.field = group.field
                           /\ row.source = group.source}
BulkGroups(bulkEvidence) == {BulkGroup(row) : row \in bulkEvidence}
BulkGroupStatusConflict(group, bulkEvidence) ==
  Cardinality({row.status : row \in BulkGroupRows(group, bulkEvidence)}) > 1
BulkGroupState(group, bulkEvidence, scopeEvidence) ==
  LET rows == BulkGroupRows(group, bulkEvidence)
      assessment == ScopeAssessmentFor(group.source, scopeEvidence)
  IN IF BulkGroupStatusConflict(group, bulkEvidence)
        \/ assessment.state = "unknown"
     THEN "unknown"
     ELSE IF assessment.state = "pending" THEN "pending"
          ELSE (CHOOSE row \in rows : TRUE).status
BulkRowState(row, bulkEvidence, scopeEvidence) ==
  BulkGroupState(BulkGroup(row), bulkEvidence, scopeEvidence)
OldCoverageStateFor(resource, field, bulkEvidence, scopeEvidence) ==
  IF \E row \in bulkEvidence : row.resource = resource /\ row.field = field
      /\ ScopeAssessmentFor(row.source, scopeEvidence).state = "unknown"
  THEN "unknown"
  ELSE IF \E row \in bulkEvidence : row.resource = resource /\ row.field = field
              /\ ScopeAssessmentFor(row.source, scopeEvidence).state = "verified"
              /\ row.status = "verified"
       THEN "verified"
       ELSE IF \E row \in bulkEvidence : row.resource = resource /\ row.field = field
                   /\ ScopeAssessmentFor(row.source, scopeEvidence).state = "verified"
                   /\ row.status = "partial"
            THEN "partial"
            ELSE "pending"
BulkAssessmentsFor(bulkEvidence, scopeEvidence) ==
  {[resource |-> group.resource, field |-> group.field, source |-> group.source,
    state |-> BulkGroupState(group, bulkEvidence, scopeEvidence),
    source_evidence |-> ScopeAssessmentFor(group.source, scopeEvidence).evidence,
    status_conflict |-> BulkGroupStatusConflict(group, bulkEvidence)] :
      group \in BulkGroups(bulkEvidence)}
CoverageStateFor(resource, field, bulkEvidence, scopeEvidence) ==
  IF \E group \in BulkGroups(bulkEvidence) : group.resource = resource
      /\ group.field = field
      /\ BulkGroupState(group, bulkEvidence, scopeEvidence) = "unknown"
  THEN "unknown"
  ELSE IF \E group \in BulkGroups(bulkEvidence) : group.resource = resource
              /\ group.field = field
              /\ BulkGroupState(group, bulkEvidence, scopeEvidence) = "verified"
       THEN "verified"
       ELSE IF \E group \in BulkGroups(bulkEvidence) : group.resource = resource
                   /\ group.field = field
                   /\ BulkGroupState(group, bulkEvidence, scopeEvidence) = "partial"
            THEN "partial"
            ELSE "pending"
CoverageFor(bulkEvidence, scopeEvidence) ==
  [resource \in Resources |->
    [field \in FieldNames |-> CoverageStateFor(resource, field, bulkEvidence, scopeEvidence)]]
TargetedFor(bulkEvidence, scopeEvidence) ==
  IF CoverageStateFor(EligibleResource, "shared", bulkEvidence, scopeEvidence) = "verified"
  THEN <<>>
  ELSE IF ScopeAssessmentFor(DetailScope, scopeEvidence).state = "unknown"
       THEN <<>>
       ELSE <<TargetedRequest>>
PublicationFor(bulkEvidence, scopeEvidence) ==
  LET requiredStates == {ScopeAssessmentFor(scope, scopeEvidence).state : scope \in RequiredOperations}
      coverageStates == {CoverageStateFor(EligibleResource, field, bulkEvidence, scopeEvidence) :
                         field \in FieldNames}
      targeted == TargetedFor(bulkEvidence, scopeEvidence)
      detailBlocked == ScopeAssessmentFor(DetailScope, scopeEvidence).state = "unknown"
                       /\ CoverageStateFor(EligibleResource, "shared", bulkEvidence,
                                           scopeEvidence) # "verified"
      unknown == "unknown" \in requiredStates \/ "unknown" \in coverageStates \/ detailBlocked
      pending == "pending" \in requiredStates
                   \/ \E state \in coverageStates : state \in {"pending", "partial"}
                   \/ targeted # <<>>
  IN IF unknown THEN "unknown"
     ELSE IF pending THEN "pending"
          ELSE "ready"
Coverage == [Resources -> [FieldNames -> CoverageStates]]
CoverageComplete(current) ==
  \A resource \in EligibleResources :
    \A field \in FieldNames : current[resource][field] = "verified"
DefaultResourcesPending(current) ==
  \A resource \in DefaultResources :
    \A field \in FieldNames : current[resource][field] = "pending"
ScopeAssessmentRecords ==
  {ScopeAssessment(scope, outcome) : scope \in Scopes,
                                      outcome \in ({"none", "complete", "conflict"} \cup AdverseOutcomes)}
BulkAssessmentRecords ==
  {[resource |-> group.resource, field |-> group.field, source |-> group.source,
    state |-> state, source_evidence |-> evidence, status_conflict |-> statusConflict] :
      group \in BulkGroups(BulkEvidenceUniverse), state \in CoverageStates,
      evidence \in ({"none", "complete", "conflict"} \cup AdverseOutcomes),
      statusConflict \in BOOLEAN}


VARIABLES stage, attempts, fields, operations, scopeEvidence, bulkEvidence,
          scopeAssessments, bulkAssessments, coverage, targeted, publication,
          lastReadyFields, lastReadyOperations

vars == <<stage, attempts, fields, operations, scopeEvidence, bulkEvidence,
          scopeAssessments, bulkAssessments, coverage, targeted, publication,
          lastReadyFields, lastReadyOperations>>

Init ==
  /\ stage = "init"
  /\ attempts = 0
  /\ fields = EmptyFields
  /\ operations = EmptyOperations
  /\ scopeEvidence = {}
  /\ bulkEvidence = {}
  /\ scopeAssessments = EmptyScopes
  /\ bulkAssessments = EmptyBulkAssessments
  /\ coverage = EmptyCoverage
  /\ targeted = <<>>
  /\ publication = "pending"
  /\ lastReadyFields = EmptyFields
  /\ lastReadyOperations = EmptyOperations

CompileCall(nextStage, nextAttempts, nextScopeEvidence, nextBulkEvidence,
            nextLastReadyFields, nextLastReadyOperations) ==
  /\ stage' = nextStage
  /\ attempts' = nextAttempts
  /\ fields' = RequiredFieldsSequence
  /\ operations' = RequiredOperationsSequence
  /\ scopeEvidence' = nextScopeEvidence
  /\ bulkEvidence' = nextBulkEvidence
  /\ scopeAssessments' = ScopeAssessmentsFor(nextScopeEvidence)
  /\ bulkAssessments' = BulkAssessmentsFor(nextBulkEvidence, nextScopeEvidence)
  /\ coverage' = CoverageFor(nextBulkEvidence, nextScopeEvidence)
  /\ targeted' = TargetedFor(nextBulkEvidence, nextScopeEvidence)
  /\ publication' = PublicationFor(nextBulkEvidence, nextScopeEvidence)
  /\ lastReadyFields' = nextLastReadyFields
  /\ lastReadyOperations' = nextLastReadyOperations


FullBulkReady ==
  /\ stage = "init"
  /\ CompileCall("ready", 1, FullBulkScopeEvidence, FullBulkEvidence,
                 RequiredFieldsSequence, RequiredOperationsSequence)


PartialBulkUnsupportedDetail ==
  /\ stage = "init"
  /\ CompileCall("partial-bulk-unsupported-detail", 1,
                 PartialUnsupportedDetailScopeEvidence, PartialBulkEvidence,
                 RequiredFieldsSequence, RequiredOperationsSequence)


DetailPartial ==
  /\ stage = "ready"
  /\ CompileCall("partial", 2, PartialDetailScopeEvidence, PartialBulkEvidence,
                 lastReadyFields, lastReadyOperations)

PartialUnsupportedDetail ==
  /\ stage = "partial"
  /\ CompileCall("partial-unsupported", 3, PartialUnsupportedDetailScopeEvidence,
                 PartialBulkEvidence, lastReadyFields, lastReadyOperations)

PartialUnsupportedDetailFromReady ==
  /\ stage = "ready"
  /\ CompileCall("partial-unsupported-from-ready", 2, PartialUnsupportedDetailScopeEvidence,
                 PartialBulkEvidence, lastReadyFields, lastReadyOperations)

PartialUnsupportedDetailFromReadyWitness ==
  /\ stage = "partial-unsupported-from-ready"
  /\ attempts = 2
  /\ fields = lastReadyFields
  /\ operations = lastReadyOperations
  /\ scopeEvidence = PartialUnsupportedDetailScopeEvidence
  /\ bulkEvidence = PartialBulkEvidence
  /\ \A scope \in RequiredOperations : scopeAssessments[scope].state = "verified"
  /\ scopeAssessments[DetailScope].state = "unknown"
  /\ scopeAssessments[DetailScope].outcome = "unsupported"
  /\ scopeAssessments[DetailScope].reason = "unsupported"
  /\ coverage[EligibleResource]["shared"] = "partial"
  /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
  /\ targeted = <<>>
  /\ publication = "unknown"

RepeatFullBulk ==
  /\ stage = "partial"
  /\ CompileCall("repeated", 3, FullBulkScopeEvidence, FullBulkEvidence,
                 RequiredFieldsSequence, RequiredOperationsSequence)

AdverseAfterReady ==
  /\ stage = "repeated"
  /\ \E outcome \in AdverseOutcomes :
       CompileCall("adverse", 4, AdverseScopeEvidence(outcome), AdverseCallEvidence,
                   lastReadyFields, lastReadyOperations)

ConflictingEvidence ==
  /\ stage = "init"
  /\ CompileCall("conflict", 1, ConflictingDetailScopeEvidence,
                 {FullListBulkRow, FullRuleSpecificBulkRow, FullDetailBulkRow},
                 RequiredFieldsSequence, RequiredOperationsSequence)

ConflictingBulkStatuses ==
  /\ stage = "init"
  /\ CompileCall("bulk-status-conflict", 1, BulkStatusConflictEvidence,
                 {FullListBulkRow, PartialListBulkRow, FullRuleSpecificBulkRow},
                 RequiredFieldsSequence, RequiredOperationsSequence)

CoveredDespiteUnsupportedDetail ==
  /\ stage = "init"
  /\ CompileCall("covered-unsupported", 1, CoveredUnsupportedDetailScopeEvidence,
                 {FullListBulkRow, FullRuleSpecificBulkRow},
                 RequiredFieldsSequence, RequiredOperationsSequence)

MissingEvidence ==
  /\ stage = "init"
  /\ CompileCall("missing", 1, {}, {},
                 RequiredFieldsSequence, RequiredOperationsSequence)

Recovery ==
  /\ stage = "adverse"
  /\ CompileCall("recovered", 5, RecoveryScopeEvidence, RecoveryBulkEvidence,
                 RequiredFieldsSequence, RequiredOperationsSequence)

Terminal ==
  \/ /\ stage \in {"recovered", "terminal"}
     /\ stage' = "terminal"
     /\ UNCHANGED <<attempts, fields, operations, scopeEvidence, bulkEvidence,
                     scopeAssessments, bulkAssessments, coverage, targeted, publication,
                     lastReadyFields, lastReadyOperations>>
  \/   /\ stage \in {"conflict", "bulk-status-conflict", "covered-unsupported", "missing", "partial-unsupported",
                     "partial-unsupported-from-ready", "partial-bulk-unsupported-detail"}
     /\ UNCHANGED <<stage, attempts, fields, operations, scopeEvidence, bulkEvidence,
                     scopeAssessments, bulkAssessments, coverage, targeted, publication,
                     lastReadyFields, lastReadyOperations>>

Next == FullBulkReady \/ PartialBulkUnsupportedDetail \/ DetailPartial \/ PartialUnsupportedDetail \/ RepeatFullBulk
        \/ PartialUnsupportedDetailFromReady \/ AdverseAfterReady \/ Recovery \/ ConflictingEvidence
        \/ ConflictingBulkStatuses \/ CoveredDespiteUnsupportedDetail \/ MissingEvidence \/ Terminal
Spec == Init /\ [][Next]_vars

TypeCorrect ==
  /\ stage \in Stages
  /\ attempts \in 0..5
  /\ fields \in {EmptyFields, RequiredFieldsSequence}
  /\ operations \in {EmptyOperations, RequiredOperationsSequence}
  /\ scopeEvidence \subseteq ScopeObservationUniverse
  /\ bulkEvidence \subseteq BulkEvidenceUniverse
  /\ scopeAssessments \in [Scopes -> ScopeAssessmentRecords]
  /\ bulkAssessments \subseteq BulkAssessmentRecords
  /\ coverage \in Coverage
  /\ targeted \in TargetedSequences
  /\ publication \in PublicationStates
  /\ lastReadyFields \in {EmptyFields, RequiredFieldsSequence}
  /\ lastReadyOperations \in {EmptyOperations, RequiredOperationsSequence}

AttemptSemantics ==
  /\ (stage = "init" => attempts = 0)
  /\ (stage \in {"ready", "missing"} => attempts = 1)
  /\ (stage = "partial" => attempts = 2)
  /\ (stage = "partial-unsupported" => attempts = 3)
  /\ (stage = "partial-bulk-unsupported-detail" => attempts = 1)
  /\ (stage = "partial-unsupported-from-ready" => attempts = 2)
  /\ (stage = "repeated" => attempts = 3)
  /\ (stage = "adverse" => attempts = 4)
  /\ (stage = "recovered" => attempts = 5)
  /\ (stage \in {"conflict", "bulk-status-conflict", "covered-unsupported"} => attempts = 1)
  /\ (stage = "terminal" => attempts \in {1, 2, 3, 5})

PlanOutputsMatchInputs ==
  stage # "init" =>
    /\ fields = RequiredFieldsSequence
    /\ operations = RequiredOperationsSequence
    /\ scopeAssessments = ScopeAssessmentsFor(scopeEvidence)
    /\ bulkAssessments = BulkAssessmentsFor(bulkEvidence, scopeEvidence)
    /\ coverage = CoverageFor(bulkEvidence, scopeEvidence)
    /\ targeted = TargetedFor(bulkEvidence, scopeEvidence)
    /\ publication = PublicationFor(bulkEvidence, scopeEvidence)

FieldUnionSemantics ==
  /\ RequiredFields = UNION {RuleFields[rule] : rule \in Rules}
  /\ RequiredFields = {SharedField, RuleSpecificField}
  /\ Cardinality(RequiredFields) = 2
  /\ \A rule \in Rules : SharedField \in RuleFields[rule]
  /\ RuleSpecificField \in RuleFields["bucketBeta"]
  /\ RuleSpecificField \notin RuleFields["bucketAlpha"]
  /\ (stage # "init" => fields = <<SharedField, RuleSpecificField>>)

CompleteRequiredRuleUnion ==
  /\ RequiredFields = {SharedField, RuleSpecificField}
  /\ RequiredOperations = {ListScope, RuleSpecificScope}
  /\ (stage # "init" =>
       /\ fields = <<SharedField, RuleSpecificField>>
       /\ operations = <<ListScope, RuleSpecificScope>>)

OperationSemantics ==
  /\ RequiredOperations = UNION {RuleOperations[rule] : rule \in Rules}
  /\ RequiredOperations = {ListScope, RuleSpecificScope}
  /\ RequiredOperationsSequence = <<ListScope, RuleSpecificScope>>
  /\ \A rule \in Rules : ListScope \in RuleOperations[rule]
  /\ RuleSpecificScope \in RuleOperations["bucketBeta"]
  /\ RuleSpecificScope \notin RuleOperations["bucketAlpha"]
  /\ DetailScope \notin RequiredOperations
  /\ DetailScope \in DetailNeeds
  /\ (stage # "init" => operations = RequiredOperationsSequence)
  /\ (stage \in {"ready", "partial", "partial-unsupported", "partial-unsupported-from-ready",
                 "partial-bulk-unsupported-detail", "repeated", "adverse", "recovered",
                 "conflict", "covered-unsupported", "missing", "terminal"} =>
      DOMAIN scopeAssessments = Scopes)

ScopeEvidenceSemantics ==
  /\ \A scope \in Scopes :
       scopeAssessments[scope] = ScopeAssessmentFor(scope, scopeEvidence)
  /\ \A scope \in Scopes : scopeAssessments[scope].state = "unknown" =>
       /\ scopeAssessments[scope].reason \in (AdverseOutcomes \cup {"conflict"})
       /\ scopeAssessments[scope].source = scope
       /\ scopeAssessments[scope].evidence = scopeAssessments[scope].reason
       /\ (scopeAssessments[scope].reason = "conflict" =>
            ScopeConflict(scope, scopeEvidence))
       /\ (scopeAssessments[scope].reason \in AdverseOutcomes =>
            \E observation \in scopeEvidence :
              observation.scope = scope /\ observation.outcome = scopeAssessments[scope].reason)

ConflictingScopeCannotPublishBulkEvidence ==
  \A scope \in Scopes :
    (ScopeConflict(scope, scopeEvidence)
     /\ \E row \in bulkEvidence :
          row.source = scope /\ row.resource = EligibleResource /\ row.field = "shared")
    =>
      /\ scopeAssessments[scope].state = "unknown"
      /\ scopeAssessments[scope].reason = "conflict"
      /\ coverage[EligibleResource]["shared"] = "unknown"
      /\ publication = "unknown"

BulkStatusConflictCannotPublishBulkEvidence ==
  \A group \in BulkGroups(bulkEvidence) :
    (BulkGroupStatusConflict(group, bulkEvidence)
     /\ group.resource = EligibleResource /\ group.field = "shared")
    =>
      /\ BulkGroupState(group, bulkEvidence, scopeEvidence) = "unknown"
      /\ coverage[EligibleResource]["shared"] = "unknown"
      /\ publication = "unknown"

ConflictPreservesIndependentFieldCoverage ==
  stage = "conflict" =>
    /\ ScopeConflict(DetailScope, scopeEvidence)
    /\ scopeAssessments[DetailScope].state = "unknown"
    /\ scopeAssessments[DetailScope].reason = "conflict"
    /\ coverage[EligibleResource]["shared"] = "unknown"
    /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
    /\ publication = "unknown"

BulkStatusConflictPreservesIndependentFieldCoverage ==
  stage = "bulk-status-conflict" =>
    /\ BulkGroupStatusConflict(BulkGroup(FullListBulkRow), bulkEvidence)
    /\ FullListBulkRow \in bulkEvidence
    /\ PartialListBulkRow \in bulkEvidence
    /\ scopeAssessments[ListScope].state = "verified"
    /\ bulkAssessments =
         {[resource |-> EligibleResource, field |-> "shared", source |-> ListScope,
           state |-> "unknown", source_evidence |-> "complete", status_conflict |-> TRUE],
          [resource |-> EligibleResource, field |-> "bucketBetaOnly", source |-> RuleSpecificScope,
           state |-> "verified", source_evidence |-> "complete", status_conflict |-> FALSE]}
    /\ coverage[EligibleResource]["shared"] = "unknown"
    /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
    /\ targeted = <<TargetedRequest>>
    /\ publication = "unknown"

BulkStatusConflictDiffersFromAnyVerifiedSelection ==
  stage = "bulk-status-conflict" =>
    /\ OldCoverageStateFor(EligibleResource, "shared", bulkEvidence, scopeEvidence) = "verified"
    /\ CoverageStateFor(EligibleResource, "shared", bulkEvidence, scopeEvidence) = "unknown"
    /\ targeted = <<TargetedRequest>>
    /\ publication = "unknown"

RequiredUnsupportedEvidenceRemainsUnknown ==
  \A scope \in RequiredOperations :
    scopeAssessments[scope].outcome = "unsupported" =>
      /\ scopeAssessments[scope].state = "unknown"
      /\ publication = "unknown"
      /\ \A row \in bulkEvidence :
           row.source = scope => BulkRowState(row, bulkEvidence, scopeEvidence) = "unknown"

UnneededUnsupportedDetailPreservesCoveredPublication ==
  /\ DetailScope \notin RequiredOperations
  /\ (scopeAssessments[DetailScope].state = "unknown"
      /\ scopeAssessments[DetailScope].reason = "unsupported"
      /\ (\A scope \in RequiredOperations : scopeAssessments[scope].state = "verified")
      /\ CoverageComplete(coverage)
      /\ targeted = <<>>
      /\ (\E row \in bulkEvidence :
             row.source = ListScope /\ row.resource = EligibleResource
             /\ row.field = "shared" /\ BulkRowState(row, bulkEvidence, scopeEvidence) = "verified")
      /\ (\E row \in bulkEvidence :
             row.source = RuleSpecificScope /\ row.resource = EligibleResource
             /\ row.field = "bucketBetaOnly" /\ BulkRowState(row, bulkEvidence, scopeEvidence) = "verified")
     => publication = "ready")

UnsupportedUncoveredDetailRemainsUnknown ==
  (scopeAssessments[DetailScope].outcome = "unsupported"
   /\ CoverageStateFor(EligibleResource, "shared", bulkEvidence, scopeEvidence) # "verified")
  => /\ scopeAssessments[DetailScope].state = "unknown"
     /\ targeted = <<>>
     /\ publication = "unknown"

BulkEvidenceSemantics ==
  /\ \A row \in bulkEvidence : row \in BulkEvidenceUniverse
  /\ bulkAssessments = BulkAssessmentsFor(bulkEvidence, scopeEvidence)
  /\ coverage = CoverageFor(bulkEvidence, scopeEvidence)
  /\ DefaultResourcesPending(coverage)
  /\ (stage = "adverse" =>
       /\ [resource |-> EligibleResource, field |-> "bucketBetaOnly", source |-> RuleSpecificScope,
          state |-> "unknown", source_evidence |-> scopeAssessments[RuleSpecificScope].outcome,
          status_conflict |-> FALSE] \in bulkAssessments
       /\ coverage[EligibleResource]["shared"] = "verified"
       /\ coverage[EligibleResource]["bucketBetaOnly"] = "unknown")

DetailPartialSemantics ==
  stage = "partial" =>
    /\ scopeAssessments[RuleSpecificScope].state = "verified"
    /\ scopeAssessments[DetailScope].state = "pending"
    /\ scopeAssessments[DetailScope].outcome = "none"
    /\ scopeAssessments[DetailScope].evidence = "none"
    /\ bulkEvidence = PartialBulkEvidence
    /\ coverage[EligibleResource]["shared"] = "partial"
    /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
    /\ targeted = <<TargetedRequest>>
    /\ TargetedRequest.resource = EligibleResource
    /\ TargetedRequest.field = "shared"
    /\ TargetedRequest.operation = DetailScope
    /\ TargetedRequest.source_rules = <<"bucketAlpha", "bucketBeta">>
    /\ publication = "pending"

PartialUnsupportedDetailSemantics ==
  stage \in {"partial-unsupported", "partial-unsupported-from-ready"} =>
    /\ \A scope \in RequiredOperations : scopeAssessments[scope].state = "verified"
    /\ scopeAssessments[DetailScope].state = "unknown"
    /\ scopeAssessments[DetailScope].outcome = "unsupported"
    /\ scopeAssessments[DetailScope].reason = "unsupported"
    /\ bulkEvidence = PartialBulkEvidence
    /\ coverage[EligibleResource]["shared"] = "partial"
    /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
    /\ targeted = <<>>
    /\ publication = "unknown"

PartialBulkUnsupportedDetailSemantics ==
  stage = "partial-bulk-unsupported-detail" =>
    /\ attempts = 1
    /\ scopeEvidence = PartialUnsupportedDetailScopeEvidence
    /\ bulkEvidence = PartialBulkEvidence
    /\ \A scope \in RequiredOperations : scopeAssessments[scope].state = "verified"
    /\ scopeAssessments[DetailScope].state = "unknown"
    /\ scopeAssessments[DetailScope].outcome = "unsupported"
    /\ scopeAssessments[DetailScope].reason = "unsupported"
    /\ coverage[EligibleResource]["shared"] = "partial"
    /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
    /\ targeted = <<>>
    /\ publication = "unknown"

PartialBulkUnsupportedDetailSafety ==
  (DetailObservation("unsupported") \in scopeEvidence
   /\ PartialListBulkRow \in bulkEvidence
   /\ BulkRowState(PartialListBulkRow, bulkEvidence, scopeEvidence) = "partial"
   /\ \A scope \in RequiredOperations :
        ScopeAssessmentFor(scope, scopeEvidence).state = "verified") =>
    /\ scopeAssessments[DetailScope].state = "unknown"
    /\ coverage[EligibleResource]["shared"] # "verified"
    /\ targeted = <<>>
    /\ publication = "unknown"

FullBulkReadySemantics ==
  (stage \in {"ready", "repeated", "recovered"}
   \/ (stage = "terminal" /\ attempts = 5)) =>
    /\ scopeAssessments[ListScope].state = "verified"
    /\ scopeAssessments[ListScope].outcome = "complete"
    /\ scopeAssessments[ListScope].evidence = "complete"
    /\ scopeAssessments[RuleSpecificScope].state = "verified"
    /\ scopeAssessments[RuleSpecificScope].evidence = "complete"
    /\ scopeAssessments[DetailScope].state = "pending"
    /\ scopeAssessments[DetailScope].outcome = "none"
    /\ scopeAssessments[DetailScope].evidence = "none"
    /\ bulkEvidence = FullBulkEvidence
    /\ coverage[EligibleResource]["shared"] = "verified"
    /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
    /\ targeted = <<>>
    /\ publication = "ready"

AdverseAtomicity ==
  stage = "adverse" =>
    /\ fields = RequiredFieldsSequence
    /\ operations = RequiredOperationsSequence
    /\ fields = lastReadyFields
    /\ operations = lastReadyOperations
    /\ \E outcome \in AdverseOutcomes :
         /\ scopeEvidence = AdverseScopeEvidence(outcome)
         /\ scopeAssessments[RuleSpecificScope] =
              [scope |-> RuleSpecificScope, state |-> "unknown", outcome |-> outcome,
               evidence |-> outcome, reason |-> outcome, source |-> RuleSpecificScope]
         /\ scopeAssessments[DetailScope].state = "pending"
         /\ bulkEvidence = AdverseCallEvidence
         /\ coverage[EligibleResource]["shared"] = "verified"
         /\ coverage[EligibleResource]["bucketBetaOnly"] = "unknown"
         /\ targeted = <<>>
         /\ publication = "unknown"

RecoveryUsesOnlyNewBulk ==
  stage = "recovered" =>
    /\ scopeEvidence = RecoveryScopeEvidence
    /\ scopeAssessments[RuleSpecificScope].state = "verified"
    /\ scopeAssessments[DetailScope].state = "pending"
    /\ bulkEvidence = RecoveryBulkEvidence
    /\ bulkEvidence = FullBulkEvidence
    /\ \A row \in bulkEvidence : row.status = "verified"
    /\ coverage[EligibleResource]["shared"] = "verified"
    /\ targeted = <<>>
    /\ publication = "ready"

MissingEvidenceRemainsUnverified ==
  stage = "missing" =>
    /\ scopeEvidence = {}
    /\ bulkEvidence = {}
    /\ \A scope \in RequiredOperations : scopeAssessments[scope].state = "pending"
    /\ \A field \in FieldNames : coverage[EligibleResource][field] = "pending"
    /\ targeted = <<TargetedRequest>>
    /\ publication = "pending"

PublicationSemantics ==
  /\ (publication = "ready" =>
       /\ CoverageComplete(coverage)
       /\ targeted = <<>>
       /\ \A scope \in RequiredOperations : scopeAssessments[scope].state = "verified"
       /\ \A row \in bulkEvidence : BulkRowState(row, bulkEvidence, scopeEvidence) = "verified")
  /\ (publication = "unknown" =>
       /\ (\E scope \in RequiredOperations : scopeAssessments[scope].state = "unknown"
           \/ \E field \in FieldNames : coverage[EligibleResource][field] = "unknown"
           \/ (scopeAssessments[DetailScope].state = "unknown"
               /\ coverage[EligibleResource]["shared"] # "verified")))
  /\ (publication = "pending" /\ stage # "init" /\ stage # "terminal" =>
       stage \in {"partial", "missing"})
  /\ (stage = "adverse" => publication # "ready")

NoStaleSuccessfulPlan ==
  stage = "adverse" =>
    /\ publication = "unknown"
    /\ targeted = <<>>
    /\ fields = RequiredFieldsSequence
    /\ operations = RequiredOperationsSequence
    /\ operations = lastReadyOperations

ResourceBounds ==
  /\ attempts <= 5
  /\ Len(fields) <= 2
  /\ Len(operations) <= 2
  /\ Len(targeted) <= 1
  /\ Cardinality(bulkAssessments) <= 3

Safety == TypeCorrect /\ AttemptSemantics /\ PlanOutputsMatchInputs /\ FieldUnionSemantics
          /\ CompleteRequiredRuleUnion /\ OperationSemantics
          /\ ScopeEvidenceSemantics /\ BulkEvidenceSemantics
          /\ ConflictingScopeCannotPublishBulkEvidence
          /\ ConflictPreservesIndependentFieldCoverage
          /\ BulkStatusConflictCannotPublishBulkEvidence
          /\ BulkStatusConflictPreservesIndependentFieldCoverage
          /\ BulkStatusConflictDiffersFromAnyVerifiedSelection
          /\ RequiredUnsupportedEvidenceRemainsUnknown
          /\ PartialBulkUnsupportedDetailSafety
          /\ UnneededUnsupportedDetailPreservesCoveredPublication
          /\ UnsupportedUncoveredDetailRemainsUnknown
          /\ MissingEvidenceRemainsUnverified
          /\ DetailPartialSemantics /\ PartialUnsupportedDetailSemantics
          /\ PartialBulkUnsupportedDetailSemantics
          /\ FullBulkReadySemantics /\ AdverseAtomicity
          /\ RecoveryUsesOnlyNewBulk /\ PublicationSemantics /\ NoStaleSuccessfulPlan
          /\ ResourceBounds

HappyOutcome ==
  /\ stage = "ready"
  /\ attempts = 1
  /\ fields = <<SharedField, RuleSpecificField>>
  /\ operations = <<ListScope, RuleSpecificScope>>
  /\ RequiredFields = {SharedField, RuleSpecificField}
  /\ RequiredOperations = {ListScope, RuleSpecificScope}
  /\ coverage[EligibleResource]["shared"] = "verified"
  /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
  /\ scopeAssessments[ListScope].state = "verified"
  /\ scopeAssessments[RuleSpecificScope].state = "verified"
  /\ scopeAssessments[DetailScope].state = "pending"
  /\ scopeAssessments[DetailScope].outcome = "none"
  /\ scopeEvidence = FullBulkScopeEvidence
  /\ bulkEvidence = FullBulkEvidence
  /\ targeted = <<>>
  /\ publication = "ready"

FailureOutcome ==
  /\ stage = "adverse"
  /\ scopeEvidence = AdverseScopeEvidence("unsupported")
  /\ attempts = 4
  /\ fields = RequiredFieldsSequence
  /\ operations = RequiredOperationsSequence
  /\ operations = lastReadyOperations
  /\ scopeAssessments[RuleSpecificScope].state = "unknown"
  /\ scopeAssessments[RuleSpecificScope].reason = "unsupported"
  /\ scopeAssessments[DetailScope].state = "pending"
  /\ coverage[EligibleResource]["shared"] = "verified"
  /\ coverage[EligibleResource]["bucketBetaOnly"] = "unknown"
  /\ targeted = <<>>
  /\ publication = "unknown"

RecoveryOutcome == stage = "recovered"
RecoveryWitness ==
  /\ RecoveryOutcome
  /\ attempts = 5
  /\ fields = RequiredFieldsSequence
  /\ operations = RequiredOperationsSequence
  /\ coverage[EligibleResource]["shared"] = "verified"
  /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
  /\ bulkEvidence = FullBulkEvidence
  /\ targeted = <<>>
  /\ publication = "ready"
NotReachedRecovery == ~RecoveryWitness

ConflictWitness ==
  /\ stage = "conflict"
  /\ scopeEvidence = ConflictingDetailScopeEvidence
  /\ ScopeConflict(DetailScope, scopeEvidence)
  /\ scopeAssessments[DetailScope].state = "unknown"
  /\ scopeAssessments[DetailScope].reason = "conflict"
  /\ bulkEvidence = {FullListBulkRow, FullRuleSpecificBulkRow, FullDetailBulkRow}
  /\ coverage[EligibleResource]["shared"] = "unknown"
  /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
  /\ publication = "unknown"
NotReachedConflictWitness == ~ConflictWitness

BulkStatusConflictWitness ==
  /\ stage = "bulk-status-conflict"
  /\ scopeEvidence = BulkStatusConflictEvidence
  /\ bulkEvidence = {FullListBulkRow, PartialListBulkRow, FullRuleSpecificBulkRow}
  /\ BulkGroupStatusConflict(BulkGroup(FullListBulkRow), bulkEvidence)
  /\ scopeAssessments[ListScope].state = "verified"
  /\ bulkAssessments =
       {[resource |-> EligibleResource, field |-> "shared", source |-> ListScope,
         state |-> "unknown", source_evidence |-> "complete", status_conflict |-> TRUE],
        [resource |-> EligibleResource, field |-> "bucketBetaOnly", source |-> RuleSpecificScope,
         state |-> "verified", source_evidence |-> "complete", status_conflict |-> FALSE]}
  /\ coverage[EligibleResource]["shared"] = "unknown"
  /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
  /\ targeted = <<TargetedRequest>>
  /\ publication = "unknown"
NotReachedBulkStatusConflictWitness == ~BulkStatusConflictWitness

CoveredUnsupportedDetailWitness ==
  /\ stage = "covered-unsupported"
  /\ scopeEvidence = CoveredUnsupportedDetailScopeEvidence
  /\ RequiredOperations = {ListScope, RuleSpecificScope}
  /\ DetailScope \notin RequiredOperations
  /\ scopeAssessments[DetailScope].state = "unknown"
  /\ scopeAssessments[DetailScope].reason = "unsupported"
  /\ scopeAssessments[ListScope].state = "verified"
  /\ scopeAssessments[RuleSpecificScope].state = "verified"
  /\ bulkEvidence = {FullListBulkRow, FullRuleSpecificBulkRow}
  /\ coverage[EligibleResource]["shared"] = "verified"
  /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
  /\ targeted = <<>>
  /\ publication = "ready"
  /\ UnneededUnsupportedDetailPreservesCoveredPublication
NotReachedCoveredUnsupportedDetail == ~CoveredUnsupportedDetailWitness

MissingEvidenceWitness ==
  /\ stage = "missing"
  /\ MissingEvidenceRemainsUnverified
NotReachedMissingEvidence == ~MissingEvidenceWitness

PartialBulkUnsupportedDetailWitness ==
  /\ stage = "partial-bulk-unsupported-detail"
  /\ attempts = 1
  /\ scopeEvidence = PartialUnsupportedDetailScopeEvidence
  /\ bulkEvidence = PartialBulkEvidence
  /\ \A scope \in RequiredOperations : scopeAssessments[scope].state = "verified"
  /\ scopeAssessments[DetailScope].state = "unknown"
  /\ scopeAssessments[DetailScope].outcome = "unsupported"
  /\ scopeAssessments[DetailScope].reason = "unsupported"
  /\ coverage[EligibleResource]["shared"] = "partial"
  /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
  /\ targeted = <<>>
  /\ publication = "unknown"

PartialUnsupportedDetailWitness ==
  /\ stage = "partial-unsupported"
  /\ attempts = 3
  /\ scopeEvidence = PartialUnsupportedDetailScopeEvidence
  /\ bulkEvidence = PartialBulkEvidence
  /\ \A scope \in RequiredOperations : scopeAssessments[scope].state = "verified"
  /\ scopeAssessments[DetailScope].state = "unknown"
  /\ scopeAssessments[DetailScope].outcome = "unsupported"
  /\ scopeAssessments[DetailScope].reason = "unsupported"
  /\ coverage[EligibleResource]["shared"] = "partial"
  /\ coverage[EligibleResource]["bucketBetaOnly"] = "verified"
  /\ targeted = <<>>
  /\ publication = "unknown"

NotReachedPartialUnsupportedDetail == ~PartialUnsupportedDetailWitness
NotReachedPartialBulkUnsupportedDetail == ~PartialBulkUnsupportedDetailWitness
NotReachedPartialUnsupportedDetailFromReady == ~PartialUnsupportedDetailFromReadyWitness


NotReachedPartial == ~(stage = "partial" /\ attempts = 2
                        /\ targeted = <<TargetedRequest>>
                        /\ publication = "pending")
NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome

====
