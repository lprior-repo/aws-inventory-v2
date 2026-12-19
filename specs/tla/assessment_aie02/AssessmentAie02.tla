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
RuleFields == [rule \in Rules |-> {SharedField}]
ListScope == [kind |-> "bucket", operation |-> "ListBuckets"]
DetailScope == [kind |-> "bucket", operation |-> "GetBucketPolicy"]
RuleOperations == [rule \in Rules |-> IF rule = "bucketAlpha" THEN {ListScope} ELSE {DetailScope}]
RuleDetails == {[rule |-> rule, resource |-> EligibleResource,
                  field |-> "shared", operation |-> DetailScope] : rule \in Rules}
RequiredFields == UNION {RuleFields[rule] : rule \in Rules}
RequiredFieldsSequence == <<SharedField>>
RequiredOperations == UNION {RuleOperations[rule] : rule \in Rules}
RequiredOperationsSequence == <<DetailScope, ListScope>>
Scopes == RequiredOperations
CoverageStates == {"pending", "partial", "verified", "unknown"}
PublicationStates == {"pending", "ready", "unknown"}
Stages == {"init", "ready", "partial", "repeated", "adverse", "recovered", "boundary", "terminal"}

CompleteListObservation == [scope |-> ListScope, outcome |-> "complete"]
CompleteDetailObservation == [scope |-> DetailScope, outcome |-> "complete"]
AdverseOutcomes == {"partial", "inaccessible", "unsupported", "failed", "unobserved"}
DetailObservation(outcome) == [scope |-> DetailScope, outcome |-> outcome]
ScopeObservationUniverse == {CompleteListObservation, CompleteDetailObservation}
                            \cup {DetailObservation(outcome) : outcome \in AdverseOutcomes}
FullListBulkRow == [resource |-> EligibleResource, field |-> "shared",
                    source |-> ListScope, status |-> "verified"]
PartialListBulkRow == [resource |-> EligibleResource, field |-> "shared",
                       source |-> ListScope, status |-> "partial"]
FullDetailBulkRow == [resource |-> EligibleResource, field |-> "shared",
                      source |-> DetailScope, status |-> "verified"]
BulkEvidenceUniverse == {FullListBulkRow, PartialListBulkRow, FullDetailBulkRow}
FullBulkEvidence == {FullListBulkRow, FullDetailBulkRow}
PartialBulkEvidence == {PartialListBulkRow}
AdverseCallEvidence == {FullListBulkRow, FullDetailBulkRow}
RecoveryBulkEvidence == {FullListBulkRow, FullDetailBulkRow}
FullBulkScopeEvidence == {CompleteListObservation, CompleteDetailObservation}
PartialDetailScopeEvidence == {CompleteListObservation}
AdverseScopeEvidence(outcome) == {CompleteListObservation, DetailObservation(outcome)}
RecoveryScopeEvidence == {CompleteListObservation, CompleteDetailObservation}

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
EmptyCoverage == [resource \in Resources |-> [field \in {"shared"} |-> "pending"]]

ScopeAssessment(scope, outcome) ==
  IF outcome = "complete"
  THEN [scope |-> scope, state |-> "verified", outcome |-> "complete",
        evidence |-> "complete", reason |-> "none", source |-> "none"]
  ELSE IF outcome \in AdverseOutcomes
       THEN [scope |-> scope, state |-> "unknown", outcome |-> outcome,
             evidence |-> outcome, reason |-> outcome, source |-> scope]
       ELSE [scope |-> scope, state |-> "pending", outcome |-> "none",
             evidence |-> "none", reason |-> "none", source |-> "none"]
ScopeAssessmentFor(scope, evidence) ==
  LET observations == {row \in evidence : row.scope = scope}
  IN IF observations = {} THEN ScopeAssessment(scope, "none")
     ELSE ScopeAssessment(scope, (CHOOSE row \in observations : TRUE).outcome)
ScopeAssessmentsFor(evidence) ==
  [scope \in Scopes |-> ScopeAssessmentFor(scope, evidence)]

BulkRowState(row, scopeEvidence) ==
  LET assessment == ScopeAssessmentFor(row.source, scopeEvidence)
  IN IF assessment.state = "unknown" THEN "unknown"
     ELSE IF assessment.state = "pending" THEN "pending"
          ELSE row.status
BulkAssessmentsFor(bulkEvidence, scopeEvidence) ==
  {[resource |-> row.resource, field |-> row.field, source |-> row.source,
    state |-> BulkRowState(row, scopeEvidence),
    source_evidence |-> ScopeAssessmentFor(row.source, scopeEvidence).evidence] :
      row \in bulkEvidence}
CoverageStateFor(resource, field, bulkEvidence, scopeEvidence) ==
  IF \E row \in bulkEvidence : row.resource = resource /\ row.field = field
      /\ BulkRowState(row, scopeEvidence) = "unknown"
  THEN "unknown"
  ELSE IF \E row \in bulkEvidence : row.resource = resource /\ row.field = field
              /\ BulkRowState(row, scopeEvidence) = "verified"
       THEN "verified"
       ELSE IF \E row \in bulkEvidence : row.resource = resource /\ row.field = field
                   /\ BulkRowState(row, scopeEvidence) = "partial"
            THEN "partial"
            ELSE "pending"
CoverageFor(bulkEvidence, scopeEvidence) ==
  [resource \in Resources |->
    [field \in {"shared"} |-> CoverageStateFor(resource, "shared", bulkEvidence, scopeEvidence)]]
TargetedFor(bulkEvidence, scopeEvidence) ==
  IF CoverageStateFor(EligibleResource, "shared", bulkEvidence, scopeEvidence) = "verified"
  THEN <<>>
  ELSE IF ScopeAssessmentFor(DetailScope, scopeEvidence).state = "unknown"
       THEN <<>>
       ELSE <<TargetedRequest>>
PublicationFor(bulkEvidence, scopeEvidence) ==
  LET requiredStates == {ScopeAssessmentFor(scope, scopeEvidence).state : scope \in RequiredOperations}
      coverageState == CoverageStateFor(EligibleResource, "shared", bulkEvidence, scopeEvidence)
      targeted == TargetedFor(bulkEvidence, scopeEvidence)
      unknown == "unknown" \in requiredStates \/ coverageState = "unknown"
      pending == "pending" \in requiredStates
                   \/ coverageState \in {"pending", "partial"}
                   \/ targeted # <<>>
  IN IF unknown THEN "unknown"
     ELSE IF pending THEN "pending"
          ELSE "ready"
Coverage == [Resources -> [{"shared"} -> CoverageStates]]
CoverageComplete(current) ==
  \A resource \in EligibleResources :
    current[resource]["shared"] = "verified"
DefaultResourcesPending(current) ==
  \A resource \in DefaultResources :
    current[resource]["shared"] = "pending"
ScopeAssessmentRecords ==
  {ScopeAssessment(scope, outcome) : scope \in Scopes,
                                      outcome \in ({"none", "complete"} \cup AdverseOutcomes)}
BulkAssessmentRecords ==
  {[resource |-> row.resource, field |-> row.field, source |-> row.source,
    state |-> state, source_evidence |-> evidence] :
      row \in BulkEvidenceUniverse, state \in CoverageStates,
      evidence \in ({"none", "complete"} \cup AdverseOutcomes)}

RepresentativeFastSweepOperations == {"GetCallerIdentity", "DescribeRegions", "ListBuckets", "DescribeInstances",
                      "ListViews", "ListResources", "GetBucketPolicy", "DescribeInstanceAttribute"}
BootstrapOperations == {"GetCallerIdentity", "DescribeRegions"}
CatalogOperations == RepresentativeFastSweepOperations
EnumerationOperations == CatalogOperations \ BootstrapOperations
OperationService ==
  [operation \in RepresentativeFastSweepOperations |->
    IF operation = "GetCallerIdentity" THEN "sts"
    ELSE IF operation = "DescribeRegions" THEN "ec2"
    ELSE IF operation = "ListBuckets" THEN "s3"
    ELSE IF operation = "DescribeInstances" THEN "ec2"
    ELSE IF operation = "ListViews" THEN "resourceexplorer2"
    ELSE IF operation = "ListResources" THEN "resourceexplorer2"
    ELSE IF operation = "GetBucketPolicy" THEN "s3"
    ELSE "ec2"]
KnownServices == {"sts", "ec2", "s3", "resourceexplorer2"}
OptInOperations == {"ListResources"}
ExpectedDefaultFastSweepRequests == {"GetCallerIdentity", "DescribeRegions", "ListBuckets",
                                    "DescribeInstances", "ListViews", "GetBucketPolicy",
                                    "DescribeInstanceAttribute"}
SelectorAccepted(services) == services \subseteq KnownServices
SelectedCatalogOperations(services, includeListResources) ==
  IF services = {}
  THEN IF includeListResources THEN CatalogOperations
       ELSE CatalogOperations \ OptInOperations
  ELSE BootstrapOperations
       \cup {operation \in EnumerationOperations : OperationService[operation] \in services}
ScheduledFastSweepRequests(services, explicitRegions, includeListResources) ==
  {"GetCallerIdentity"}
  \cup {operation \in EnumerationOperations :
          operation \in SelectedCatalogOperations(services, includeListResources)}
  \cup (IF explicitRegions THEN {} ELSE {"DescribeRegions"})
ServiceSelection(services, explicitRegions, includeListResources) ==
  IF SelectorAccepted(services)
  THEN [state |-> "accepted",
        requests |-> ScheduledFastSweepRequests(services, explicitRegions, includeListResources)]
  ELSE [state |-> "invalid", requests |-> {}]
DefaultSelectedOperations == SelectedCatalogOperations({}, FALSE)
DefaultFastSweepRequests == ServiceSelection({}, FALSE, FALSE).requests
IncludedOptInFastSweepRequests == ServiceSelection({}, FALSE, TRUE).requests
ExplicitRegionFastSweepRequests == ServiceSelection({}, TRUE, FALSE).requests
NamedResourceExplorerRequests == ServiceSelection({"resourceexplorer2"}, FALSE, FALSE).requests
NamedS3Requests == ServiceSelection({"s3"}, FALSE, FALSE).requests
EmptyServiceRequests == ServiceSelection({}, FALSE, FALSE).requests
Ec2ServiceRequests == ServiceSelection({"ec2"}, FALSE, FALSE).requests
InvalidServiceSelection == ServiceSelection({"unknown"}, FALSE, FALSE)
MixedInvalidServiceSelection == ServiceSelection({"s3", "unknown"}, FALSE, FALSE)

VARIABLES stage, attempts, fields, operations, scopeEvidence, bulkEvidence,
          scopeAssessments, bulkAssessments, coverage, targeted, publication,
          lastReadyFields, lastReadyOperations, baselinePlan, fastSweepPlan

vars == <<stage, attempts, fields, operations, scopeEvidence, bulkEvidence,
          scopeAssessments, bulkAssessments, coverage, targeted, publication,
          lastReadyFields, lastReadyOperations, baselinePlan, fastSweepPlan>>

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
  /\ baselinePlan = ExpectedDefaultFastSweepRequests
  /\ fastSweepPlan = ExpectedDefaultFastSweepRequests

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
  /\ UNCHANGED <<baselinePlan, fastSweepPlan>>

FullBulkReady ==
  /\ stage = "init"
  /\ CompileCall("ready", 1, FullBulkScopeEvidence, FullBulkEvidence,
                 RequiredFieldsSequence, RequiredOperationsSequence)

DetailPartial ==
  /\ stage = "ready"
  /\ CompileCall("partial", 2, PartialDetailScopeEvidence, PartialBulkEvidence,
                 lastReadyFields, lastReadyOperations)

RepeatFullBulk ==
  /\ stage = "partial"
  /\ CompileCall("repeated", 3, FullBulkScopeEvidence, FullBulkEvidence,
                 RequiredFieldsSequence, RequiredOperationsSequence)

AdverseAfterReady ==
  /\ stage = "repeated"
  /\ \E outcome \in AdverseOutcomes :
       CompileCall("adverse", 4, AdverseScopeEvidence(outcome), AdverseCallEvidence,
                   lastReadyFields, lastReadyOperations)

Recovery ==
  /\ stage = "adverse"
  /\ CompileCall("recovered", 5, RecoveryScopeEvidence, RecoveryBulkEvidence,
                 RequiredFieldsSequence, RequiredOperationsSequence)

Boundary ==
  /\ stage = "recovered"
  /\ stage' = "boundary"
  /\ fastSweepPlan' = baselinePlan
  /\ UNCHANGED <<attempts, fields, operations, scopeEvidence, bulkEvidence,
                  scopeAssessments, bulkAssessments, coverage, targeted, publication,
                  lastReadyFields, lastReadyOperations, baselinePlan>>

Terminal ==
  \/ /\ stage = "boundary"
     /\ stage' = "terminal"
     /\ UNCHANGED <<attempts, fields, operations, scopeEvidence, bulkEvidence,
                     scopeAssessments, bulkAssessments, coverage, targeted, publication,
                     lastReadyFields, lastReadyOperations, baselinePlan, fastSweepPlan>>
  \/ /\ stage = "terminal"
     /\ UNCHANGED <<stage, attempts, fields, operations, scopeEvidence, bulkEvidence,
                     scopeAssessments, bulkAssessments, coverage, targeted, publication,
                     lastReadyFields, lastReadyOperations, baselinePlan, fastSweepPlan>>

Next == FullBulkReady \/ DetailPartial \/ RepeatFullBulk \/ AdverseAfterReady \/ Recovery \/ Boundary \/ Terminal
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
  /\ baselinePlan \subseteq RepresentativeFastSweepOperations
  /\ fastSweepPlan \subseteq RepresentativeFastSweepOperations

AttemptSemantics ==
  /\ (stage = "init" => attempts = 0)
  /\ (stage = "ready" => attempts = 1)
  /\ (stage = "partial" => attempts = 2)
  /\ (stage = "repeated" => attempts = 3)
  /\ (stage = "adverse" => attempts = 4)
  /\ (stage = "recovered" => attempts = 5)
  /\ (stage \in {"boundary", "terminal"} => attempts = 5)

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
  /\ Cardinality(RequiredFields) = 1
  /\ \A rule \in Rules : SharedField \in RuleFields[rule]
  /\ (stage # "init" => fields = <<SharedField>>)

OperationSemantics ==
  /\ RequiredOperations = UNION {RuleOperations[rule] : rule \in Rules}
  /\ RequiredOperations = {ListScope, DetailScope}
  /\ RequiredOperationsSequence = <<DetailScope, ListScope>>
  /\ (stage # "init" => operations = RequiredOperationsSequence)
  /\ (stage \in {"ready", "partial", "repeated", "adverse", "recovered", "boundary", "terminal"} =>
      DOMAIN scopeAssessments = RequiredOperations)

ScopeEvidenceSemantics ==
  /\ \A scope \in Scopes :
       scopeAssessments[scope] = ScopeAssessmentFor(scope, scopeEvidence)
  /\ \A scope \in Scopes : scopeAssessments[scope].state = "unknown" =>
       /\ scopeAssessments[scope].reason \in AdverseOutcomes
       /\ scopeAssessments[scope].source = scope
       /\ scopeAssessments[scope].evidence = scopeAssessments[scope].reason
       /\ \E observation \in scopeEvidence :
            observation.scope = scope /\ observation.outcome = scopeAssessments[scope].reason

BulkEvidenceSemantics ==
  /\ \A row \in bulkEvidence : row \in BulkEvidenceUniverse
  /\ bulkAssessments = BulkAssessmentsFor(bulkEvidence, scopeEvidence)
  /\ coverage = CoverageFor(bulkEvidence, scopeEvidence)
  /\ DefaultResourcesPending(coverage)
  /\ (stage = "adverse" =>
       /\ [resource |-> EligibleResource, field |-> "shared", source |-> DetailScope,
          state |-> "unknown", source_evidence |-> scopeAssessments[DetailScope].outcome] \in bulkAssessments
       /\ coverage[EligibleResource]["shared"] = "unknown")

DetailPartialSemantics ==
  stage = "partial" =>
    /\ scopeAssessments[DetailScope].state = "pending"
    /\ scopeAssessments[DetailScope].outcome = "none"
    /\ scopeAssessments[DetailScope].evidence = "none"
    /\ bulkEvidence = PartialBulkEvidence
    /\ coverage[EligibleResource]["shared"] = "partial"
    /\ targeted = <<TargetedRequest>>
    /\ TargetedRequest.resource = EligibleResource
    /\ TargetedRequest.field = "shared"
    /\ TargetedRequest.operation = DetailScope
    /\ TargetedRequest.source_rules = <<"bucketAlpha", "bucketBeta">>
    /\ publication = "pending"

FullBulkReadySemantics ==
  stage \in {"ready", "repeated", "recovered", "boundary", "terminal"} =>
    /\ scopeAssessments[ListScope].state = "verified"
    /\ scopeAssessments[ListScope].outcome = "complete"
    /\ scopeAssessments[ListScope].evidence = "complete"
    /\ scopeAssessments[DetailScope].state = "verified"
    /\ scopeAssessments[DetailScope].outcome = "complete"
    /\ scopeAssessments[DetailScope].evidence = "complete"
    /\ bulkEvidence = FullBulkEvidence
    /\ coverage[EligibleResource]["shared"] = "verified"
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
         /\ scopeAssessments[DetailScope] =
              [scope |-> DetailScope, state |-> "unknown", outcome |-> outcome,
               evidence |-> outcome, reason |-> outcome, source |-> DetailScope]
    /\ bulkEvidence = AdverseCallEvidence
    /\ coverage[EligibleResource]["shared"] = "unknown"
    /\ targeted = <<>>
    /\ publication = "unknown"

RecoveryUsesOnlyNewBulk ==
  stage = "recovered" =>
    /\ scopeEvidence = RecoveryScopeEvidence
    /\ scopeAssessments[DetailScope].state = "verified"
    /\ scopeAssessments[DetailScope].evidence = "complete"
    /\ bulkEvidence = RecoveryBulkEvidence
    /\ bulkEvidence = FullBulkEvidence
    /\ \A row \in bulkEvidence : row.status = "verified"
    /\ coverage[EligibleResource]["shared"] = "verified"
    /\ targeted = <<>>
    /\ publication = "ready"

PublicationSemantics ==
  /\ (publication = "ready" =>
       /\ CoverageComplete(coverage)
       /\ targeted = <<>>
       /\ \A scope \in RequiredOperations : scopeAssessments[scope].state = "verified"
       /\ \A row \in bulkEvidence : BulkRowState(row, scopeEvidence) = "verified")
  /\ (publication = "unknown" =>
       /\ targeted = <<>>
       /\ (\E scope \in RequiredOperations : scopeAssessments[scope].state = "unknown"
           \/ coverage[EligibleResource]["shared"] = "unknown"))
  /\ (publication = "pending" /\ stage # "init" => stage = "partial")
  /\ (stage = "adverse" => publication # "ready")

NoStaleSuccessfulPlan ==
  stage = "adverse" =>
    /\ publication = "unknown"
    /\ targeted = <<>>
    /\ fields = RequiredFieldsSequence
    /\ operations = RequiredOperationsSequence
    /\ operations = lastReadyOperations

DefaultPlanPreserved ==
  /\ CatalogOperations = {"GetCallerIdentity", "DescribeRegions", "ListBuckets", "DescribeInstances",
                          "ListViews", "ListResources", "GetBucketPolicy", "DescribeInstanceAttribute"}
  /\ EnumerationOperations = CatalogOperations \ BootstrapOperations
  /\ ExpectedDefaultFastSweepRequests = CatalogOperations \ OptInOperations
  /\ DefaultSelectedOperations = ExpectedDefaultFastSweepRequests
  /\ DefaultFastSweepRequests = ExpectedDefaultFastSweepRequests
  /\ baselinePlan = ExpectedDefaultFastSweepRequests
  /\ fastSweepPlan = baselinePlan
  /\ "ListResources" \notin fastSweepPlan
  /\ "GetCallerIdentity" \in fastSweepPlan
  /\ "DescribeRegions" \in fastSweepPlan
  /\ IncludedOptInFastSweepRequests = CatalogOperations
  /\ ExplicitRegionFastSweepRequests = DefaultFastSweepRequests \ {"DescribeRegions"}
  /\ EmptyServiceRequests = DefaultFastSweepRequests
  /\ NamedResourceExplorerRequests = {"GetCallerIdentity", "DescribeRegions", "ListViews", "ListResources"}
  /\ NamedS3Requests = {"GetCallerIdentity", "DescribeRegions", "ListBuckets", "GetBucketPolicy"}
  /\ Ec2ServiceRequests = {"GetCallerIdentity", "DescribeRegions", "DescribeInstances", "DescribeInstanceAttribute"}
  /\ InvalidServiceSelection = [state |-> "invalid", requests |-> {}]
  /\ MixedInvalidServiceSelection = [state |-> "invalid", requests |-> {}]
  /\ ~SelectorAccepted({"unknown"})
  /\ ~SelectorAccepted({"s3", "unknown"})

ResourceBounds ==
  /\ attempts <= 5
  /\ Len(fields) <= 1
  /\ Len(operations) <= 2
  /\ Len(targeted) <= 1
  /\ Cardinality(bulkAssessments) <= 2

Safety == TypeCorrect /\ AttemptSemantics /\ PlanOutputsMatchInputs /\ FieldUnionSemantics
          /\ OperationSemantics /\ ScopeEvidenceSemantics /\ BulkEvidenceSemantics
          /\ DetailPartialSemantics /\ FullBulkReadySemantics /\ AdverseAtomicity
          /\ RecoveryUsesOnlyNewBulk /\ PublicationSemantics /\ NoStaleSuccessfulPlan
          /\ DefaultPlanPreserved /\ ResourceBounds

HappyOutcome ==
  /\ stage = "ready"
  /\ attempts = 1
  /\ fields = RequiredFieldsSequence
  /\ operations = RequiredOperationsSequence
  /\ coverage[EligibleResource]["shared"] = "verified"
  /\ scopeAssessments[ListScope].state = "verified"
  /\ scopeAssessments[DetailScope].state = "verified"
  /\ targeted = <<>>
  /\ publication = "ready"
  /\ fastSweepPlan = DefaultFastSweepRequests

FailureOutcome ==
  /\ stage = "adverse"
  /\ scopeEvidence = AdverseScopeEvidence("unsupported")
  /\ attempts = 4
  /\ fields = RequiredFieldsSequence
  /\ operations = RequiredOperationsSequence
  /\ operations = lastReadyOperations
  /\ scopeAssessments[DetailScope].state = "unknown"
  /\ targeted = <<>>
  /\ publication = "unknown"
  /\ fastSweepPlan = DefaultFastSweepRequests

RecoveryOutcome == stage = "recovered"
RecoveryWitness ==
  /\ RecoveryOutcome
  /\ attempts = 5
  /\ fields = RequiredFieldsSequence
  /\ operations = RequiredOperationsSequence
  /\ coverage[EligibleResource]["shared"] = "verified"
  /\ bulkEvidence = FullBulkEvidence
  /\ targeted = <<>>
  /\ publication = "ready"
  /\ fastSweepPlan = DefaultFastSweepRequests
NotReachedRecovery == ~RecoveryWitness

EdgeOutcome ==
  /\ stage = "boundary"
  /\ attempts = 5
  /\ fields = RequiredFieldsSequence
  /\ operations = RequiredOperationsSequence
  /\ targeted = <<>>
  /\ publication = "ready"
  /\ bulkEvidence = FullBulkEvidence
  /\ fastSweepPlan = DefaultFastSweepRequests

NotReachedPartial == ~(stage = "partial" /\ attempts = 2
                        /\ targeted = <<TargetedRequest>>
                        /\ publication = "pending")
NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedEdge == ~EdgeOutcome
====
