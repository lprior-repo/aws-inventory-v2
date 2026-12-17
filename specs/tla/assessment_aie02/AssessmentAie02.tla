---- MODULE AssessmentAie02 ----
EXTENDS Naturals, Sequences, FiniteSets

Fields == {"shared", "detail", "instance"}
Kinds == {"bucket", "instanceKind"}
Rules == {"bucketAlpha", "bucketBeta", "instanceRule"}
Resources == {"bucketEligible", "bucketDefault", "instanceEligible", "instanceDefault"}
EligibleResources == {"bucketEligible", "instanceEligible"}
DefaultResources == Resources \ EligibleResources
SupportedFields == Fields
CoverageStates == {"pending", "partial", "verified", "unknown"}
PublicationStates == {"pending", "ready", "unknown"}
Stages == {"init", "partial", "accepted", "repeated", "adverse", "recovered", "boundary", "terminal"}
NoResource == "noResource"

SelectedRules == Rules
RuleKind == [rule \in Rules |-> IF rule \in {"bucketAlpha", "bucketBeta"}
                              THEN "bucket" ELSE "instanceKind"]
ResourceKind == [resource \in Resources |-> IF resource \in {"bucketEligible", "bucketDefault"}
                                      THEN "bucket" ELSE "instanceKind"]
RuleFields == [rule \in Rules |-> IF rule \in {"bucketAlpha", "bucketBeta"}
                           THEN {"shared"} ELSE {"instance", "detail"}]
BulkOperation == [kind \in Kinds |-> IF kind = "bucket"
                             THEN "ListBuckets" ELSE "DescribeInstances"]
DetailOperation == [kind \in Kinds |-> IF kind = "bucket"
                               THEN "GetBucketPolicy" ELSE "DescribeInstanceAttribute"]
BulkFields == [kind \in Kinds |-> IF kind = "bucket"
                          THEN {"shared"} ELSE {"instance"}]
PartialBulkFields == [kind \in Kinds |-> IF kind = "bucket" THEN {} ELSE {"instance"}]

EligibleRules(kind) == {rule \in SelectedRules : RuleKind[rule] = kind}
RequiredFieldsByKind ==
  [kind \in Kinds |-> UNION {RuleFields[rule] : rule \in EligibleRules(kind)}]
RequiredFields == UNION {RuleFields[rule] : rule \in SelectedRules}
FallbackFieldsByKind ==
  [kind \in Kinds |-> (RequiredFieldsByKind[kind] \ BulkFields[kind])
                         \cup PartialBulkFields[kind]]
RequiredRequestKeys ==
  {[kind |-> kind, operation |-> BulkOperation[kind]] : kind \in Kinds}
CandidateDetailRequestKeys ==
  {[kind |-> kind, operation |-> DetailOperation[kind]] : kind \in Kinds}
SelectedFallbackKinds ==
  {kind \in Kinds : FallbackFieldsByKind[kind] # {}}
SelectedFallbackRequestKeys ==
  {[kind |-> kind, operation |-> DetailOperation[kind]] : kind \in SelectedFallbackKinds}
ExpectedFallbackKinds ==
  {kind \in Kinds : ((RequiredFieldsByKind[kind] \ BulkFields[kind])
                         \cup PartialBulkFields[kind]) # {}}
ExpectedRequestKeys ==
  RequiredRequestKeys
    \cup {[kind |-> kind, operation |-> DetailOperation[kind]] : kind \in ExpectedFallbackKinds}
ExpectedBulkOperationFieldUnion ==
  {[kind |-> kind, operation |-> BulkOperation[kind], field |-> field] :
      kind \in Kinds, field \in RequiredFieldsByKind[kind] \cap BulkFields[kind]}
ExpectedFallbackOperationFieldUnion ==
  {[kind |-> kind, operation |-> DetailOperation[kind], field |-> field] :
      kind \in Kinds,
      field \in ((RequiredFieldsByKind[kind] \ BulkFields[kind])
                 \cup PartialBulkFields[kind])}
ExpectedOperationFieldUnion ==
  ExpectedBulkOperationFieldUnion \cup ExpectedFallbackOperationFieldUnion
SuppressedDetailRequestKeys == CandidateDetailRequestKeys \ SelectedFallbackRequestKeys
UnsupportedOperations == {"legacyApi"}
UnsupportedScopes == {[kind |-> "bucket", operation |-> "legacyApi"]}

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
Operations == RepresentativeFastSweepOperations \cup UnsupportedOperations

BulkRequests ==
  [kind \in Kinds |-> [kind |-> kind,
                        operation |-> BulkOperation[kind],
                        fields |-> RequiredFieldsByKind[kind] \cap BulkFields[kind],
                        resource |-> NoResource]]
DetailRequests ==
  [kind \in Kinds |-> [kind |-> kind,
                        operation |-> DetailOperation[kind],
                        fields |-> FallbackFieldsByKind[kind],
                        resource |-> IF kind = "bucket" THEN "bucketEligible" ELSE "instanceEligible"]]
BaseRequests == <<BulkRequests["bucket"], BulkRequests["instanceKind"]>>
AfterBucketFallback ==
  IF "bucket" \in SelectedFallbackKinds
  THEN Append(BaseRequests, DetailRequests["bucket"])
  ELSE BaseRequests
PlannedRequests ==
  IF "instanceKind" \in SelectedFallbackKinds
  THEN Append(AfterBucketFallback, DetailRequests["instanceKind"])
  ELSE AfterBucketFallback

AdverseRequests ==
  <<[kind |-> "bucket", operation |-> "ListBuckets", fields |-> {"shared"}, resource |-> NoResource],
    [kind |-> "bucket", operation |-> "legacyApi", fields |-> {}, resource |-> NoResource]>>
EmptyRequests == <<>>
PartialBulkEvidence ==
  {[resource |-> "instanceEligible", field |-> "instance",
    source |-> "DescribeInstances", status |-> "partial"]}
VerifiedBulkEvidence ==
  {[resource |-> "bucketEligible", field |-> "shared",
    source |-> "ListBuckets", status |-> "verified"]}
AllBulkEvidence == PartialBulkEvidence \cup VerifiedBulkEvidence
TargetedDetailEvidence ==
  {[resource |-> "instanceEligible", field |-> field,
    source |-> "DescribeInstanceAttribute", status |-> "verified"] : field \in {"instance", "detail"}}
EvidenceRecords == PartialBulkEvidence \cup TargetedDetailEvidence

OperationsOf(requests) == [index \in 1..Len(requests) |-> requests[index].operation]
OperationSet(requests) == {requests[index].operation : index \in 1..Len(requests)}
ScopeKeys(requests) ==
  {[kind |-> requests[index].kind, operation |-> requests[index].operation] : index \in 1..Len(requests)}
RequestKeys(requests) ==
  {[kind |-> requests[index].kind, operation |-> requests[index].operation] : index \in 1..Len(requests)}
RequestedOperationFieldUnion(requests) ==
  {[kind |-> requests[index].kind, operation |-> requests[index].operation, field |-> field] :
      index \in 1..Len(requests), field \in requests[index].fields}
RequestedFields(requests) == UNION {requests[index].fields : index \in 1..Len(requests)}
RequestedFieldsForKind(requests, kind) ==
  UNION {requests[index].fields : index \in {i \in 1..Len(requests) : requests[i].kind = kind}}
SharedRequestCount(requests, kind) ==
  Cardinality({index \in 1..Len(requests) : requests[index].kind = kind /\ "shared" \in requests[index].fields})
FieldsComplete(requests) ==
  \A kind \in Kinds : RequiredFieldsByKind[kind] \subseteq RequestedFieldsForKind(requests, kind)
Coverage == [Resources -> [Fields -> CoverageStates]]
CoverageComplete(current) ==
  \A resource \in EligibleResources :
    \A field \in RequiredFieldsByKind[ResourceKind[resource]] : current[resource][field] = "verified"
VerifiedInstanceDetailRows(evidence) ==
  {row \in evidence : row.resource = "instanceEligible" /\ row.status = "verified"}
DetailFieldsComplete(evidence) ==
  {row.field : row \in VerifiedInstanceDetailRows(evidence)}
    = RequiredFieldsByKind["instanceKind"]
DefaultResourcesPending(current) ==
  \A resource \in DefaultResources :
    \A field \in Fields : current[resource][field] = "pending"
BulkCoverageState(resource, field, bulkEvidence) ==
  IF \E row \in bulkEvidence : row.resource = resource /\ row.field = field /\ row.status = "verified"
  THEN "verified"
  ELSE IF \E row \in bulkEvidence : row.resource = resource /\ row.field = field /\ row.status = "partial"
       THEN "partial"
       ELSE "pending"
ResolvedCoverage(resource, field, bulkEvidence, detailEvidence) ==
  IF \E row \in detailEvidence : row.resource = resource /\ row.field = field
  THEN "verified"
  ELSE BulkCoverageState(resource, field, bulkEvidence)
CoverageMatchesEvidence(current, bulkEvidence, detailEvidence) ==
  \A resource \in Resources :
    \A field \in Fields :
      current[resource][field] = ResolvedCoverage(resource, field, bulkEvidence, detailEvidence)

Request == [kind: Kinds, operation: Operations, fields: SUBSET Fields, resource: Resources \cup {NoResource}]
BoundedLog(log, alphabet) ==
  /\ Len(log) \in 0..3
  /\ DOMAIN log = 1..Len(log)
  /\ \A i \in DOMAIN log : log[i] \in alphabet

VARIABLES stage, attempts, reqLog, opLog, result, published, unknown, priorPublished,
          coverage, bulkEvidence, detailEvidence, publication, baselinePlan, fastSweepPlan

vars == <<stage, attempts, reqLog, opLog, result, published, unknown, priorPublished,
          coverage, bulkEvidence, detailEvidence, publication, baselinePlan, fastSweepPlan>>

Init ==
  /\ stage = "init"
  /\ attempts = 0
  /\ reqLog = EmptyRequests
  /\ opLog = <<>>
  /\ result = {}
  /\ published = {}
  /\ unknown = {}
  /\ priorPublished = {}
  /\ coverage = [resource \in Resources |-> [field \in Fields |-> "pending"]]
  /\ bulkEvidence = {}
  /\ detailEvidence = {}
  /\ publication = "pending"
  /\ baselinePlan = ExpectedDefaultFastSweepRequests
  /\ fastSweepPlan = ExpectedDefaultFastSweepRequests

BulkObserved ==
  /\ stage = "init"
  /\ stage' = "partial"
  /\ attempts' = 1
  /\ reqLog' = BaseRequests
  /\ opLog' = OperationsOf(BaseRequests)
  /\ result' = {}
  /\ published' = published
  /\ unknown' = {}
  /\ priorPublished' = published
  /\ coverage' = [coverage EXCEPT !["bucketEligible"]["shared"] = "verified",
                                  !["instanceEligible"]["instance"] = "partial"]
  /\ bulkEvidence' = AllBulkEvidence
  /\ detailEvidence' = detailEvidence
  /\ publication' = "pending"
  /\ baselinePlan' = baselinePlan
  /\ fastSweepPlan' = fastSweepPlan

DetailCompleted ==
  /\ stage = "partial"
  /\ coverage["instanceEligible"]["instance"] = "partial"
  /\ "instanceKind" \in SelectedFallbackKinds
  /\ DetailFieldsComplete(TargetedDetailEvidence)
  /\ stage' = "accepted"
  /\ attempts' = attempts
  /\ reqLog' = PlannedRequests
  /\ opLog' = OperationsOf(PlannedRequests)
  /\ result' = RequiredFields
  /\ published' = published \cup RequiredFields
  /\ unknown' = {}
  /\ priorPublished' = published
  /\ coverage' = [coverage EXCEPT !["instanceEligible"]["instance"] = "verified",
                                  !["instanceEligible"]["detail"] = "verified"]
  /\ bulkEvidence' = bulkEvidence
  /\ detailEvidence' = TargetedDetailEvidence
  /\ publication' = "ready"
  /\ baselinePlan' = baselinePlan
  /\ fastSweepPlan' = fastSweepPlan

RepeatAccepted ==
  /\ stage = "accepted"
  /\ CoverageComplete(coverage)
  /\ stage' = "repeated"
  /\ attempts' = 2
  /\ reqLog' = PlannedRequests
  /\ opLog' = OperationsOf(PlannedRequests)
  /\ result' = RequiredFields
  /\ priorPublished' = published
  /\ published' = published \cup RequiredFields
  /\ unknown' = {}
  /\ coverage' = coverage
  /\ bulkEvidence' = bulkEvidence
  /\ detailEvidence' = detailEvidence
  /\ publication' = "ready"
  /\ baselinePlan' = baselinePlan
  /\ fastSweepPlan' = fastSweepPlan

Adverse ==
  /\ stage = "repeated"
  /\ stage' = "adverse"
  /\ attempts' = 3
  /\ reqLog' = AdverseRequests
  /\ opLog' = OperationsOf(AdverseRequests)
  /\ result' = {}
  /\ priorPublished' = published
  /\ published' = published
  /\ unknown' = UnsupportedScopes
  /\ coverage' = coverage
  /\ bulkEvidence' = bulkEvidence
  /\ detailEvidence' = detailEvidence
  /\ publication' = "unknown"
  /\ baselinePlan' = baselinePlan
  /\ fastSweepPlan' = fastSweepPlan

Recovery ==
  /\ stage = "adverse"
  /\ CoverageComplete(coverage)
  /\ stage' = "recovered"
  /\ attempts' = 4
  /\ reqLog' = PlannedRequests
  /\ opLog' = OperationsOf(PlannedRequests)
  /\ result' = RequiredFields
  /\ priorPublished' = published
  /\ published' = published \cup RequiredFields
  /\ unknown' = {}
  /\ coverage' = coverage
  /\ bulkEvidence' = bulkEvidence
  /\ detailEvidence' = detailEvidence
  /\ publication' = "ready"
  /\ baselinePlan' = baselinePlan
  /\ fastSweepPlan' = fastSweepPlan

Boundary ==
  /\ stage = "recovered"
  /\ stage' = "boundary"
  /\ attempts' = attempts
  /\ reqLog' = EmptyRequests
  /\ opLog' = <<>>
  /\ result' = {}
  /\ priorPublished' = published
  /\ published' = published
  /\ unknown' = {}
  /\ coverage' = coverage
  /\ bulkEvidence' = bulkEvidence
  /\ detailEvidence' = detailEvidence
  /\ publication' = "pending"
  /\ baselinePlan' = baselinePlan
  /\ fastSweepPlan' = baselinePlan

Terminal ==
  \/ /\ stage = "boundary"
     /\ stage' = "terminal"
     /\ UNCHANGED <<attempts, reqLog, opLog, result, published, unknown, priorPublished,
                     coverage, bulkEvidence, detailEvidence, publication, baselinePlan, fastSweepPlan>>
  \/ /\ stage = "terminal"
     /\ UNCHANGED <<stage, attempts, reqLog, opLog, result, published, unknown, priorPublished,
                     coverage, bulkEvidence, detailEvidence, publication, baselinePlan, fastSweepPlan>>

Next == BulkObserved \/ DetailCompleted \/ RepeatAccepted \/ Adverse \/ Recovery \/ Boundary \/ Terminal
Spec == Init /\ [][Next]_vars

TypeCorrect ==
  /\ stage \in Stages
  /\ attempts \in 0..5
  /\ BoundedLog(reqLog, Request)
  /\ BoundedLog(opLog, Operations)
  /\ result \in SUBSET Fields
  /\ published \in SUBSET Fields
  /\ unknown \subseteq UnsupportedScopes
  /\ priorPublished \in SUBSET Fields
  /\ coverage \in Coverage
  /\ bulkEvidence \subseteq AllBulkEvidence
  /\ detailEvidence \subseteq TargetedDetailEvidence
  /\ publication \in PublicationStates
  /\ baselinePlan \subseteq RepresentativeFastSweepOperations
  /\ fastSweepPlan \subseteq RepresentativeFastSweepOperations

Retention ==
  /\ priorPublished \subseteq published

AttemptSemantics ==
  /\ (stage = "init" => attempts = 0)
  /\ (stage = "partial" => attempts = 1)
  /\ (stage = "accepted" => attempts = 1)
  /\ (stage = "repeated" => attempts = 2)
  /\ (stage = "adverse" => attempts = 3)
  /\ (stage = "recovered" => attempts = 4)
  /\ (stage = "boundary" => attempts = 4)
  /\ (stage = "terminal" => attempts = 4)
  /\ (stage \in {"accepted", "repeated", "recovered"} => result = RequiredFields)
  /\ (stage \in {"accepted", "repeated", "recovered"} => published = RequiredFields)

Rejection ==
  /\ published \subseteq SupportedFields
  /\ unknown \subseteq UnsupportedScopes
  /\ unknown \subseteq ScopeKeys(reqLog)

NoStaleResult ==
  /\ result \subseteq published
  /\ (stage \in {"partial", "adverse", "boundary", "terminal"} => result = {})
  /\ (stage = "adverse" => published = priorPublished)
  /\ (stage = "adverse" => publication = "unknown")

PublicationSemantics ==
  /\ (stage \in {"init", "partial", "boundary", "terminal"} => publication = "pending")
  /\ (stage \in {"accepted", "repeated", "recovered"} => publication = "ready")
  /\ (stage = "adverse" => publication = "unknown")
  /\ (stage \in {"partial", "repeated", "adverse", "recovered", "boundary", "terminal"} => published = priorPublished)
  /\ (stage \in {"partial", "accepted"} => priorPublished = {})
  /\ (stage \in {"repeated", "adverse", "recovered", "boundary", "terminal"} => priorPublished = RequiredFields)

PartialEvidenceRetained ==
  /\ (stage = "partial" => bulkEvidence = AllBulkEvidence)
  /\ (stage \in {"accepted", "repeated", "adverse", "recovered", "boundary", "terminal"} =>
      bulkEvidence = AllBulkEvidence)
  /\ (stage = "partial" => detailEvidence = {})
  /\ (stage \in {"accepted", "repeated", "adverse", "recovered", "boundary", "terminal"} =>
      detailEvidence = TargetedDetailEvidence)
  /\ (detailEvidence # {} => bulkEvidence # {})
  /\ CoverageMatchesEvidence(coverage, bulkEvidence, detailEvidence)
  /\ (stage \in {"accepted", "repeated", "adverse", "recovered", "boundary", "terminal"} =>
      \E bulkRow \in bulkEvidence :
        \E detailRow \in detailEvidence :
          /\ bulkRow.resource = detailRow.resource
          /\ bulkRow.field = detailRow.field
          /\ bulkRow.status = "partial"
          /\ detailRow.status = "verified"
          /\ coverage[bulkRow.resource][bulkRow.field] = "verified")

OperationSemantics ==
  /\ (stage = "init" =>
       /\ reqLog = EmptyRequests
       /\ opLog = <<>>)
  /\ (stage = "partial" =>
       /\ reqLog = BaseRequests
       /\ opLog = OperationsOf(reqLog)
       /\ RequestKeys(reqLog) = RequiredRequestKeys
       /\ RequestKeys(reqLog) \cap SuppressedDetailRequestKeys = {}
       /\ Len(reqLog) = Cardinality(RequestKeys(reqLog))
       /\ RequestedOperationFieldUnion(reqLog) = ExpectedBulkOperationFieldUnion
       /\ SharedRequestCount(reqLog, "bucket") = 1
       /\ coverage["bucketEligible"]["shared"] = "verified"
       /\ coverage["instanceEligible"]["instance"] = "partial"
       /\ coverage["instanceEligible"]["detail"] = "pending"
       /\ DefaultResourcesPending(coverage)
       /\ published = {}
       /\ publication = "pending")
  /\ (stage \in {"accepted", "repeated", "recovered"} =>
       /\ reqLog = PlannedRequests
       /\ opLog = OperationsOf(reqLog)
       /\ RequestKeys(reqLog) = RequiredRequestKeys \cup SelectedFallbackRequestKeys
       /\ RequestKeys(reqLog) = ExpectedRequestKeys
       /\ RequestKeys(reqLog) \cap SuppressedDetailRequestKeys = {}
       /\ RequestKeys(reqLog) \cap CandidateDetailRequestKeys = SelectedFallbackRequestKeys
       /\ Len(reqLog) = Cardinality(RequestKeys(reqLog))
       /\ FieldsComplete(reqLog)
       /\ RequestedOperationFieldUnion(reqLog) = ExpectedOperationFieldUnion
       /\ SharedRequestCount(reqLog, "bucket") = 1
       /\ CoverageComplete(coverage)
       /\ DefaultResourcesPending(coverage)
       /\ CoverageMatchesEvidence(coverage, bulkEvidence, detailEvidence)
       /\ detailEvidence = TargetedDetailEvidence
       /\ publication = "ready")
  /\ (stage = "adverse" =>
       /\ reqLog = AdverseRequests
       /\ opLog = OperationsOf(reqLog))
  /\ (stage \in {"boundary", "terminal"} =>
       /\ reqLog = EmptyRequests
       /\ opLog = <<>>)
KindIsolation ==
  stage \in {"accepted", "repeated", "recovered"} =>
    /\ RequestedFieldsForKind(reqLog, "bucket") = {"shared"}
    /\ RequestedFieldsForKind(reqLog, "instanceKind") = {"instance", "detail"}

AdverseAtomicity ==
  stage = "adverse" =>
  /\ unknown = UnsupportedScopes
  /\ result = {}
    /\ published = priorPublished
    /\ "legacyApi" \in OperationSet(reqLog)
    /\ UnsupportedScopes \subseteq ScopeKeys(reqLog)
    /\ publication = "unknown"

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
  /\ Len(reqLog) <= 3
  /\ Len(opLog) <= 3
  /\ Cardinality(result) <= 3
  /\ Cardinality(published) <= 3

PublicationBackedByCoverage ==
  /\ (publication = "ready" =>
       /\ CoverageComplete(coverage)
       /\ result = RequiredFields
       /\ published = RequiredFields
       /\ unknown = {})
  /\ (publication = "unknown" => unknown # {} /\ result = {})

Safety == TypeCorrect /\ AttemptSemantics /\ Retention /\ Rejection /\ NoStaleResult /\ PublicationSemantics /\ PartialEvidenceRetained /\ OperationSemantics /\ KindIsolation /\ AdverseAtomicity /\ DefaultPlanPreserved /\ PublicationBackedByCoverage /\ ResourceBounds

HappyOutcome ==
  /\ stage = "repeated"
  /\ attempts = 2
  /\ reqLog = PlannedRequests
  /\ opLog = OperationsOf(PlannedRequests)
  /\ result = RequiredFields
  /\ published = RequiredFields
  /\ unknown = {}
  /\ publication = "ready"
  /\ priorPublished = RequiredFields
  /\ CoverageComplete(coverage)
  /\ bulkEvidence = AllBulkEvidence
  /\ detailEvidence = TargetedDetailEvidence
  /\ fastSweepPlan = DefaultFastSweepRequests

FailureOutcome ==
  /\ stage = "adverse"
  /\ attempts = 3
  /\ reqLog = AdverseRequests
  /\ opLog = OperationsOf(AdverseRequests)
  /\ result = {}
  /\ published = RequiredFields
  /\ unknown = UnsupportedScopes
  /\ publication = "unknown"
  /\ priorPublished = RequiredFields
  /\ fastSweepPlan = DefaultFastSweepRequests

RecoveryOutcome ==
  /\ stage = "recovered"

RecoveryWitness == RecoveryOutcome
  /\ attempts = 4
  /\ reqLog = PlannedRequests
  /\ opLog = OperationsOf(PlannedRequests)
  /\ result = RequiredFields
  /\ published = RequiredFields
  /\ unknown = {}
  /\ publication = "ready"
  /\ priorPublished = RequiredFields
  /\ CoverageComplete(coverage)
  /\ bulkEvidence = AllBulkEvidence
  /\ detailEvidence = TargetedDetailEvidence
  /\ fastSweepPlan = DefaultFastSweepRequests

NotReachedRecovery == ~RecoveryWitness

EdgeOutcome ==
  /\ stage = "boundary"
  /\ attempts = 4
  /\ reqLog = EmptyRequests
  /\ opLog = <<>>
  /\ result = {}
  /\ published = RequiredFields
  /\ unknown = {}
  /\ publication = "pending"
  /\ priorPublished = RequiredFields
  /\ bulkEvidence = AllBulkEvidence
  /\ detailEvidence = TargetedDetailEvidence
  /\ fastSweepPlan = DefaultFastSweepRequests

NotReachedHappy == ~HappyOutcome
NotReachedFailure == ~FailureOutcome
NotReachedEdge == ~EdgeOutcome
====
