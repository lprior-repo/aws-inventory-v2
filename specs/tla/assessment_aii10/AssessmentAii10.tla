------------------------- MODULE AssessmentAii10 -------------------------
EXTENDS Naturals, FiniteSets

CONSTANT Scenario

VARIABLES stage, attempt, sawAdverse, sawComponent, providerScope, candidateScope,
    physicalId, candidateId, resourceType, inventoryType, graphCoverage, evidenceVerified,
    result, published

vars == <<stage, attempt, sawAdverse, sawComponent, providerScope, candidateScope,
    physicalId, candidateId, resourceType, inventoryType, graphCoverage, evidenceVerified,
    result, published>>

Scenarios == {"happy", "failure", "edge", "ambiguous", "duplicate", "partial", "unverified"}
Decision(resource_type, physical_id, provider_scope, candidate_scope,
    candidate_id, graph_coverage, inventory_type, evidence_verified) ==
    IF resource_type = "Group" THEN "non-cloud"
    ELSE IF physical_id = "missing" THEN "missing-id"
    ELSE IF provider_scope = "missing" THEN "missing-provider-scope"
    ELSE IF provider_scope = "ambiguous" THEN "ambiguous"
    ELSE IF candidate_scope = "ambiguous" THEN "ambiguous"
    ELSE IF candidate_scope = "duplicate" THEN "ambiguous"
    ELSE IF candidate_scope # provider_scope /\ graph_coverage = "partial" THEN "incomplete"
    ELSE IF physical_id # candidate_id /\ graph_coverage = "partial" THEN "incomplete"
    ELSE IF candidate_scope # provider_scope THEN "unknown"
    ELSE IF physical_id # candidate_id THEN "unknown"
    ELSE IF resource_type # "aws:s3/bucket:Bucket" THEN "type-mismatch"
    ELSE IF inventory_type # "aws::s3::Bucket" THEN "type-mismatch"
    ELSE IF ~evidence_verified THEN "unverified"
    ELSE "linked"
IsNonCloud(value) == value = "non-cloud"
PublishedFor(value) == IF value = "linked" THEN TRUE ELSE FALSE
Stages == {"input", "terminal"}
Attempts == 0..3
Scopes == {"explicit-account-region", "missing", "ambiguous", "cross-scope", "duplicate"}
Ids == {"bucket-1", "bucket-10", "unknown", "missing"}
Types == {"aws:s3/bucket:Bucket", "aws::s3::Bucket", "aws::ec2::Instance", "Group"}
Coverage == {"complete", "partial"}
Results == {"none", "linked", "unknown", "ambiguous", "type-mismatch", "unverified", "incomplete", "non-cloud", "missing-id", "missing-provider-scope"}

Init ==
    /\ stage = "input"
    /\ attempt = 0
    /\ sawAdverse = FALSE
    /\ sawComponent = FALSE
    /\ providerScope = "missing"
    /\ candidateScope = "cross-scope"
    /\ physicalId = "bucket-1"
    /\ candidateId = "bucket-1"
    /\ resourceType = "aws:s3/bucket:Bucket"
    /\ inventoryType = "aws::s3::Bucket"
    /\ graphCoverage = "complete"
    /\ evidenceVerified = FALSE
    /\ result = "none"
    /\ published = FALSE

Resolve ==
    /\ stage = "input"
    /\ attempt < 3
    /\ attempt' = attempt + 1
    /\ providerScope' = IF (Scenario = "ambiguous" /\ attempt = 0)
        THEN "ambiguous" ELSE "explicit-account-region"
    /\ candidateScope' = IF (Scenario = "edge" /\ attempt = 1)
        THEN "cross-scope" ELSE IF (Scenario = "ambiguous" /\ attempt = 0)
            THEN "ambiguous" ELSE IF (Scenario = "duplicate" /\ attempt = 0)
                THEN "duplicate" ELSE "explicit-account-region"
    /\ physicalId' = IF (Scenario = "edge" /\ attempt = 0)
        THEN "unknown" ELSE IF (Scenario = "failure" /\ attempt = 1)
            THEN "unknown" ELSE "bucket-1"
    /\ candidateId' = IF ((Scenario = "failure" /\ attempt = 1) \/ (Scenario = "partial" /\ attempt = 0))
        THEN "bucket-10" ELSE IF (Scenario = "ambiguous" /\ attempt = 0)
            THEN "bucket-10" ELSE IF (Scenario = "duplicate" /\ attempt = 0)
                THEN "bucket-10" ELSE "bucket-1"
    /\ resourceType' = IF (Scenario = "edge" /\ attempt = 0)
        THEN "Group" ELSE "aws:s3/bucket:Bucket"
    /\ inventoryType' = "aws::s3::Bucket"
    /\ graphCoverage' = IF (Scenario = "partial" /\ attempt = 0)
        THEN "partial" ELSE "complete"
    /\ evidenceVerified' = IF (Scenario = "unverified" /\ attempt = 0)
        THEN FALSE ELSE TRUE
    /\ result' = Decision(
        resourceType', physicalId', providerScope', candidateScope', candidateId',
        graphCoverage', inventoryType', evidenceVerified')
    /\ sawAdverse' = (sawAdverse \/ (result' \in {"unknown", "ambiguous", "incomplete"}))
    /\ sawComponent' = (sawComponent \/ IsNonCloud(result'))
    /\ published' = PublishedFor(result')
    /\ stage' = IF attempt' = 3 THEN "terminal" ELSE "input"

Stop ==
    /\ stage = "terminal"
    /\ UNCHANGED vars

Next == Resolve \/ Stop
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ stage \in Stages
    /\ attempt \in Attempts
    /\ sawAdverse \in BOOLEAN
    /\ sawComponent \in BOOLEAN
    /\ providerScope \in Scopes
    /\ candidateScope \in Scopes
    /\ physicalId \in Ids
    /\ candidateId \in Ids
    /\ resourceType \in Types
    /\ inventoryType \in Types
    /\ graphCoverage \in Coverage
    /\ evidenceVerified \in BOOLEAN
    /\ result \in Results
    /\ published \in BOOLEAN

PublicationIsExact == published =>
    providerScope = "explicit-account-region"
        /\ candidateScope = "explicit-account-region"
        /\ physicalId = candidateId
        /\ resourceType = "aws:s3/bucket:Bucket"
        /\ inventoryType = "aws::s3::Bucket"
        /\ graphCoverage \in Coverage
        /\ evidenceVerified
        /\ result = "linked"

ComponentIsNotCloudIdentity == resourceType = "Group" => result = "non-cloud" /\ ~published
NoUnknownLinks == result \in {"unknown", "ambiguous", "type-mismatch", "unverified", "incomplete", "missing-id", "missing-provider-scope", "non-cloud"} => ~published
NoStalePublication == result # "linked" => ~published
NotReachedHappy == Scenario = "happy" /\ attempt = 1 => result # "linked"
NotReachedFailure == Scenario = "failure" /\ attempt = 2 => result # "unknown"
NotReachedEdge == Scenario = "edge" /\ attempt = 3 /\ sawComponent => result # "linked"
NotReachedAmbiguous == Scenario = "ambiguous" /\ attempt = 1 => result # "ambiguous"
NotReachedDuplicate == Scenario = "duplicate" /\ attempt = 1 => result # "ambiguous"
NotReachedPartial == Scenario = "partial" /\ attempt = 1 => result # "incomplete"
NotReachedUnverified == Scenario = "unverified" /\ attempt = 1 => result # "unverified"

=============================================================================
