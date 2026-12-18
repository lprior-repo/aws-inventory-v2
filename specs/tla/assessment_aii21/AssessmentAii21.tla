---- MODULE AssessmentAii21 ----
EXTENDS Naturals

CONSTANTS MaxAttempts, ParserFault, EffectFault
ASSUME /\ MaxAttempts \in Nat \ {0}
       /\ ParserFault \in BOOLEAN
       /\ EffectFault \in BOOLEAN

VARIABLES attempt, phase, boundary, evidence, parsed, coverage,
          publishedAttempt, publishedComponents, successfulAttempts, attemptOutcomes,
          artifactKind, artifactResources, artifactMetadata,
          parsedResources, parsedMetadata, readPaths, invokedTools
vars == <<attempt, phase, boundary, evidence, parsed, coverage,
          publishedAttempt, publishedComponents, successfulAttempts, attemptOutcomes,
          artifactKind, artifactResources, artifactMetadata,
          parsedResources, parsedMetadata, readPaths, invokedTools>>

Phases == {"pending", "awaiting", "settled"}
StateComponents == {"metadata", "resources"}
Boundaries == {"pending", "local-artifact", "not-supplied", "absent"}
Evidence == {"none", "valid", "read-failure", "parse-failure", "unknown", "partial"}
ParsedStates == {"unobserved", "parsed", "unparsed"}
CoverageStates == {"unobserved", "complete", "failed"}
ArtifactKinds == {"valid", "valid-empty", "malformed", "unreadable", "unknown", "partial"}
TerraformResource == [address |-> "aws_s3_bucket.logs",
                     provider |-> "registry.terraform.io/hashicorp/aws",
                     id |-> "terraform-bucket"]
ArtifactResources == {TerraformResource}
ArtifactMetadata == [version |-> 4,
                     serial |-> 17,
                     lineage |-> "terraform-lineage-aii21"]
EmptyArtifactMetadata == [version |-> 4,
                          serial |-> 0,
                          lineage |-> "empty-lineage-aii21"]
NoArtifactMetadata == [version |-> 0,
                       serial |-> 0,
                       lineage |-> ""]
ExpectedState == [version |-> 4,
                  serial |-> 17,
                  lineage |-> "terraform-lineage-aii21",
                  resources |-> {TerraformResource}]
ExpectedEmptyState == [version |-> 4,
                       serial |-> 0,
                       lineage |-> "empty-lineage-aii21",
                       resources |-> {}]
ExpectedResult == [coverage |-> "complete", state |-> ExpectedState]
ExpectedEmptyResult == [coverage |-> "complete", state |-> ExpectedEmptyState]
SuppliedResources(kind) == IF kind = "valid" THEN ArtifactResources ELSE {}
SuppliedMetadata(kind) == IF kind = "valid" THEN ArtifactMetadata
                          ELSE IF kind = "valid-empty" THEN EmptyArtifactMetadata
                          ELSE NoArtifactMetadata
PublicUnobservedReason == IF boundary = "absent" THEN "file-absent"
                          ELSE IF boundary = "not-supplied" THEN "not-supplied"
                          ELSE IF evidence \in {"unknown", "partial"} THEN evidence
                          ELSE "not-supplied"
Paths == {"caller-supplied", "arbitrary"}
Tools == {"terraform", "tofu"}
IngestResult ==
    IF coverage = "complete"
    THEN [coverage |-> "complete",
          state |-> [version |-> parsedMetadata.version,
                     serial |-> parsedMetadata.serial,
                     lineage |-> parsedMetadata.lineage,
                     resources |-> parsedResources]]
    ELSE IF coverage = "failed"
         THEN [coverage |-> "failed", failure |-> evidence]
         ELSE [coverage |-> "unobserved", reason |-> PublicUnobservedReason]

Init ==
    /\ attempt = 0
    /\ phase = "pending"
    /\ boundary = "pending"
    /\ evidence = "none"
    /\ parsed = "unobserved"
    /\ coverage = "unobserved"
    /\ publishedAttempt = 0
    /\ publishedComponents = {}
    /\ successfulAttempts = {}
    /\ attemptOutcomes = [i \in 1..MaxAttempts |-> "none"]
    /\ artifactKind = "none"
    /\ artifactResources = {}
    /\ artifactMetadata = NoArtifactMetadata
    /\ parsedResources = {}
    /\ parsedMetadata = NoArtifactMetadata
    /\ readPaths = {}
    /\ invokedTools = {}

BeginLocalArtifact(kind) ==
    /\ kind \in ArtifactKinds
    /\ phase = "pending"
    /\ attempt = 0
    /\ phase' = "awaiting"
    /\ attempt' = 1
    /\ boundary' = "local-artifact"
    /\ evidence' = "none"
    /\ parsed' = "unobserved"
    /\ coverage' = "unobserved"
    /\ publishedAttempt' = 0
    /\ publishedComponents' = {}
    /\ successfulAttempts' = successfulAttempts
    /\ attemptOutcomes' = attemptOutcomes
    /\ artifactKind' = kind
    /\ artifactResources' = SuppliedResources(kind)
    /\ artifactMetadata' = SuppliedMetadata(kind)
    /\ parsedResources' = {}
    /\ parsedMetadata' = NoArtifactMetadata
    /\ readPaths' = readPaths \cup {IF EffectFault THEN "arbitrary" ELSE "caller-supplied"}
    /\ invokedTools' = IF EffectFault THEN invokedTools \cup {"terraform"} ELSE invokedTools

NoArtifactSupplied ==
    /\ phase = "pending"
    /\ attempt = 0
    /\ phase' = "settled"
    /\ attempt' = 0
    /\ boundary' = "not-supplied"
    /\ evidence' = "none"
    /\ parsed' = "unobserved"
    /\ coverage' = "unobserved"
    /\ publishedAttempt' = 0
    /\ publishedComponents' = {}
    /\ successfulAttempts' = successfulAttempts
    /\ attemptOutcomes' = attemptOutcomes
    /\ artifactKind' = "none"
    /\ artifactResources' = {}
    /\ artifactMetadata' = NoArtifactMetadata
    /\ parsedResources' = {}
    /\ parsedMetadata' = NoArtifactMetadata
    /\ readPaths' = {}
    /\ invokedTools' = {}

FileAbsentEvidence ==
    /\ phase = "pending"
    /\ attempt = 0
    /\ phase' = "settled"
    /\ attempt' = 0
    /\ boundary' = "absent"
    /\ evidence' = "none"
    /\ parsed' = "unobserved"
    /\ coverage' = "unobserved"
    /\ publishedAttempt' = 0
    /\ publishedComponents' = {}
    /\ successfulAttempts' = successfulAttempts
    /\ attemptOutcomes' = attemptOutcomes
    /\ artifactKind' = "none"
    /\ artifactResources' = {}
    /\ artifactMetadata' = NoArtifactMetadata
    /\ parsedResources' = {}
    /\ parsedMetadata' = NoArtifactMetadata
    /\ readPaths' = {}
    /\ invokedTools' = {}

Retry(kind) ==
    /\ kind \in ArtifactKinds
    /\ phase = "settled"
    /\ boundary = "local-artifact"
    /\ attempt < MaxAttempts
    /\ phase' = "awaiting"
    /\ attempt' = attempt + 1
    /\ boundary' = boundary
    /\ evidence' = "none"
    /\ parsed' = "unobserved"
    /\ coverage' = "unobserved"
    /\ publishedAttempt' = 0
    /\ publishedComponents' = {}
    /\ successfulAttempts' = successfulAttempts
    /\ attemptOutcomes' = attemptOutcomes
    /\ artifactKind' = kind
    /\ artifactResources' = SuppliedResources(kind)
    /\ artifactMetadata' = SuppliedMetadata(kind)
    /\ parsedResources' = {}
    /\ parsedMetadata' = NoArtifactMetadata
    /\ readPaths' = readPaths \cup {IF EffectFault THEN "arbitrary" ELSE "caller-supplied"}
    /\ invokedTools' = IF EffectFault THEN invokedTools \cup {"terraform"} ELSE invokedTools

ConsumeValidArtifact ==
    /\ phase = "awaiting"
    /\ boundary = "local-artifact"
    /\ artifactKind \in {"valid", "valid-empty"}
    /\ phase' = "settled"
    /\ attempt' = attempt
    /\ boundary' = boundary
    /\ evidence' = "valid"
    /\ parsed' = "parsed"
    /\ coverage' = "complete"
    /\ publishedAttempt' = attempt
    /\ publishedComponents' = StateComponents
    /\ successfulAttempts' = successfulAttempts \cup {attempt}
    /\ attemptOutcomes' = [attemptOutcomes EXCEPT ![attempt] = "valid"]
    /\ artifactKind' = artifactKind
    /\ artifactResources' = artifactResources
    /\ artifactMetadata' = artifactMetadata
    /\ parsedResources' = IF ParserFault
                              THEN {}
                              ELSE artifactResources
    /\ parsedMetadata' = artifactMetadata
    /\ readPaths' = readPaths
    /\ invokedTools' = invokedTools

ConsumeReadFailure ==
    /\ phase = "awaiting"
    /\ boundary = "local-artifact"
    /\ artifactKind = "unreadable"
    /\ phase' = "settled"
    /\ attempt' = attempt
    /\ boundary' = boundary
    /\ evidence' = "read-failure"
    /\ parsed' = "unparsed"
    /\ coverage' = "failed"
    /\ publishedAttempt' = 0
    /\ publishedComponents' = {}
    /\ successfulAttempts' = successfulAttempts
    /\ attemptOutcomes' = [attemptOutcomes EXCEPT ![attempt] = "read-failure"]
    /\ artifactKind' = artifactKind
    /\ artifactResources' = artifactResources
    /\ artifactMetadata' = artifactMetadata
    /\ parsedResources' = {}
    /\ parsedMetadata' = NoArtifactMetadata
    /\ readPaths' = readPaths
    /\ invokedTools' = invokedTools

ConsumeParseFailure ==
    /\ phase = "awaiting"
    /\ boundary = "local-artifact"
    /\ artifactKind = "malformed"
    /\ phase' = "settled"
    /\ attempt' = attempt
    /\ boundary' = boundary
    /\ evidence' = "parse-failure"
    /\ parsed' = "unparsed"
    /\ coverage' = "failed"
    /\ publishedAttempt' = 0
    /\ publishedComponents' = {}
    /\ successfulAttempts' = successfulAttempts
    /\ attemptOutcomes' = [attemptOutcomes EXCEPT ![attempt] = "parse-failure"]
    /\ artifactKind' = artifactKind
    /\ artifactResources' = artifactResources
    /\ artifactMetadata' = artifactMetadata
    /\ parsedResources' = {}
    /\ parsedMetadata' = NoArtifactMetadata
    /\ readPaths' = readPaths
    /\ invokedTools' = invokedTools

ConsumeUnverifiedEvidence(kind) ==
    /\ kind \in {"unknown", "partial"}
    /\ phase = "awaiting"
    /\ boundary = "local-artifact"
    /\ artifactKind = kind
    /\ phase' = "settled"
    /\ attempt' = attempt
    /\ boundary' = boundary
    /\ evidence' = kind
    /\ parsed' = "unobserved"
    /\ coverage' = "unobserved"
    /\ publishedAttempt' = 0
    /\ publishedComponents' = {}
    /\ successfulAttempts' = successfulAttempts
    /\ attemptOutcomes' = [attemptOutcomes EXCEPT ![attempt] = kind]
    /\ artifactKind' = artifactKind
    /\ artifactResources' = artifactResources
    /\ artifactMetadata' = artifactMetadata
    /\ parsedResources' = {}
    /\ parsedMetadata' = NoArtifactMetadata
    /\ readPaths' = readPaths
    /\ invokedTools' = invokedTools

Terminal ==
    /\ phase = "settled"
    /\ UNCHANGED vars

Next ==
    \/ (\E kind \in ArtifactKinds : BeginLocalArtifact(kind))
    \/ NoArtifactSupplied
    \/ FileAbsentEvidence
    \/ (\E kind \in ArtifactKinds : Retry(kind))
    \/ ConsumeValidArtifact
    \/ ConsumeReadFailure
    \/ ConsumeParseFailure
    \/ (\E kind \in {"unknown", "partial"} : ConsumeUnverifiedEvidence(kind))
    \/ Terminal

TypeOK ==
    /\ attempt \in 0..MaxAttempts
    /\ phase \in Phases
    /\ boundary \in Boundaries
    /\ evidence \in Evidence
    /\ parsed \in ParsedStates
    /\ coverage \in CoverageStates
    /\ publishedAttempt \in 0..MaxAttempts
    /\ publishedComponents \subseteq StateComponents
    /\ successfulAttempts \subseteq 1..MaxAttempts
    /\ attemptOutcomes \in [1..MaxAttempts -> Evidence]
    /\ artifactKind \in ArtifactKinds \cup {"none"}
    /\ artifactResources \subseteq ArtifactResources
    /\ artifactMetadata \in {ArtifactMetadata, EmptyArtifactMetadata, NoArtifactMetadata}
    /\ parsedResources \subseteq ArtifactResources
    /\ parsedMetadata \in {ArtifactMetadata, EmptyArtifactMetadata, NoArtifactMetadata}
    /\ readPaths \subseteq Paths
    /\ invokedTools \subseteq Tools

AttemptOutcomeHistorySound ==
    \A i \in 1..MaxAttempts :
        /\ (attemptOutcomes[i] # "none" <=>
              i < attempt \/ (i = attempt /\ phase = "settled"))
        /\ (i = attempt /\ phase = "settled" => attemptOutcomes[i] = evidence)

SuccessfulAttemptsMatchHistory ==
    successfulAttempts = {i \in 1..MaxAttempts : attemptOutcomes[i] = "valid"}

NoStaleOutput ==
    /\ (publishedAttempt = 0 => publishedComponents = {})
    /\ (publishedAttempt # 0 =>
          /\ publishedAttempt = attempt
          /\ evidence = "valid"
          /\ parsed = "parsed"
          /\ coverage = "complete"
          /\ publishedAttempt \in successfulAttempts)

CoverageSound ==
    /\ (coverage = "complete" =>
          /\ evidence = "valid"
          /\ parsed = "parsed"
          /\ publishedAttempt = attempt
          /\ publishedComponents = StateComponents)
    /\ (coverage = "failed" =>
          /\ evidence \in {"read-failure", "parse-failure"}
          /\ parsed = "unparsed"
          /\ publishedAttempt = 0
          /\ publishedComponents = {})
    /\ (parsed = "parsed" => coverage = "complete")

NoPartialPublication ==
    publishedComponents = {} \/ publishedComponents = StateComponents

CompleteCoverageMatchesArtifact ==
    coverage = "complete" =>
        /\ artifactKind \in {"valid", "valid-empty"}
        /\ artifactResources = SuppliedResources(artifactKind)
        /\ artifactMetadata = SuppliedMetadata(artifactKind)
        /\ parsedResources = artifactResources
        /\ parsedMetadata = artifactMetadata

SuppliedFixtureMatchesTerraformState ==
    artifactKind = "valid" =>
        /\ artifactResources = {[address |-> "aws_s3_bucket.logs",
                                 provider |-> "registry.terraform.io/hashicorp/aws",
                                 id |-> "terraform-bucket"]}
        /\ artifactMetadata = [version |-> 4,
                               serial |-> 17,
                               lineage |-> "terraform-lineage-aii21"]

ValidEmptyArtifactSound ==
    artifactKind = "valid-empty" =>
        /\ artifactResources = {}
        /\ artifactMetadata = EmptyArtifactMetadata
        /\ (coverage = "complete" =>
              /\ parsedResources = {}
              /\ parsedMetadata = EmptyArtifactMetadata
              /\ IngestResult = ExpectedEmptyResult)

PublicResultMatchesPublishedStateApi ==
    /\ (coverage = "complete" =>
          IngestResult = [coverage |-> "complete",
                          state |-> [version |-> parsedMetadata.version,
                                     serial |-> parsedMetadata.serial,
                                     lineage |-> parsedMetadata.lineage,
                                     resources |-> parsedResources]])
    /\ (coverage = "failed" =>
          IngestResult = [coverage |-> "failed", failure |-> evidence])
    /\ (coverage = "unobserved" =>
          IngestResult = [coverage |-> "unobserved", reason |-> PublicUnobservedReason])

PublicResultVariantsSound ==
    /\ (coverage = "complete" =>
          /\ DOMAIN IngestResult = {"coverage", "state"}
          /\ DOMAIN IngestResult.state = {"version", "serial", "lineage", "resources"})
    /\ (coverage = "failed" =>
          /\ DOMAIN IngestResult = {"coverage", "failure"}
          /\ IngestResult.failure \in {"read-failure", "parse-failure"})
    /\ (coverage = "unobserved" =>
          /\ DOMAIN IngestResult = {"coverage", "reason"}
          /\ IngestResult.reason \in {"file-absent", "not-supplied", "unknown", "partial"})

ParsedPayloadMatchesCoverage ==
    /\ (IngestResult.coverage = "complete" =>
          /\ parsed = "parsed"
          /\ IngestResult.state = [version |-> artifactMetadata.version,
                                   serial |-> artifactMetadata.serial,
                                   lineage |-> artifactMetadata.lineage,
                                   resources |-> artifactResources])
    /\ (IngestResult.coverage = "failed" =>
          /\ parsed = "unparsed"
          /\ IngestResult.failure = evidence)
    /\ (IngestResult.coverage = "unobserved" =>
          /\ parsed = "unobserved"
          /\ IngestResult.reason = PublicUnobservedReason)

BoundaryEffectsSound ==
    /\ readPaths \subseteq {"caller-supplied"}
    /\ invokedTools = {}

UnverifiedEvidenceNotClassified ==
    evidence \in {"unknown", "partial"} =>
        /\ parsed = "unobserved"
        /\ coverage = "unobserved"
        /\ publishedAttempt = 0
        /\ publishedComponents = {}

NoArtifactUnobserved ==
    boundary \in {"not-supplied", "absent"} =>
        /\ attempt = 0
        /\ evidence = "none"
        /\ IngestResult = [coverage |-> "unobserved",
                           reason |-> PublicUnobservedReason]
        /\ parsed = "unobserved"
        /\ coverage = "unobserved"
        /\ publishedAttempt = 0
        /\ publishedComponents = {}
        /\ successfulAttempts = {}
        /\ attemptOutcomes = [i \in 1..MaxAttempts |-> "none"]
        /\ artifactKind = "none"
        /\ artifactResources = {}
        /\ artifactMetadata = NoArtifactMetadata
        /\ parsedResources = {}
        /\ parsedMetadata = NoArtifactMetadata
        /\ readPaths = {}
        /\ invokedTools = {}

TerraformFixtureWitnessReached ==
    /\ phase = "settled"
    /\ boundary = "local-artifact"
    /\ evidence = "valid"
    /\ parsed = "parsed"
    /\ coverage = "complete"
    /\ artifactKind = "valid"
    /\ artifactResources = ArtifactResources
    /\ artifactMetadata = ArtifactMetadata
    /\ parsedResources = ArtifactResources
    /\ parsedMetadata = ArtifactMetadata

EmptyArtifactWitnessReached ==
    /\ phase = "settled"
    /\ boundary = "local-artifact"
    /\ evidence = "valid"
    /\ parsed = "parsed"
    /\ coverage = "complete"
    /\ artifactKind = "valid-empty"
    /\ artifactResources = {}
    /\ artifactMetadata = EmptyArtifactMetadata
    /\ parsedResources = {}
    /\ parsedMetadata = EmptyArtifactMetadata
    /\ IngestResult = ExpectedEmptyResult

FailedPublicApiWitnessReached ==
    /\ phase = "settled"
    /\ evidence \in {"read-failure", "parse-failure"}
    /\ parsed = "unparsed"
    /\ coverage = "failed"
    /\ DOMAIN IngestResult = {"coverage", "failure"}
    /\ IngestResult.failure = evidence
    /\ "state" \notin DOMAIN IngestResult

PublicApiWitnessReached ==
    /\ phase = "settled"
    /\ evidence = "valid"
    /\ parsed = "parsed"
    /\ coverage = "complete"
    /\ IngestResult = ExpectedResult
    /\ DOMAIN IngestResult = {"coverage", "state"}
    /\ DOMAIN IngestResult.state = {"version", "serial", "lineage", "resources"}

HappyReached ==
    /\ attempt = MaxAttempts
    /\ phase = "settled"
    /\ boundary = "local-artifact"
    /\ evidence = "valid"
    /\ parsed = "parsed"
    /\ coverage = "complete"
    /\ publishedAttempt = attempt
    /\ publishedComponents = StateComponents
    /\ successfulAttempts = 1..MaxAttempts
    /\ artifactKind = "valid"
    /\ artifactResources = ArtifactResources
    /\ artifactMetadata = ArtifactMetadata
    /\ parsedResources = ArtifactResources
    /\ parsedMetadata = ArtifactMetadata
    /\ TerraformFixtureWitnessReached
    /\ PublicApiWitnessReached
    /\ readPaths = {"caller-supplied"}
    /\ invokedTools = {}

HappyResultMatchesContract ==
    HappyReached => IngestResult = ExpectedResult

AdverseRetryReached ==
    /\ attempt = MaxAttempts
    /\ phase = "settled"
    /\ boundary = "local-artifact"
    /\ evidence \in {"read-failure", "parse-failure"}
    /\ parsed = "unparsed"
    /\ coverage = "failed"
    /\ publishedAttempt = 0
    /\ publishedComponents = {}
    /\ successfulAttempts = 1..(MaxAttempts - 1)
    /\ artifactResources = {}
    /\ artifactMetadata = NoArtifactMetadata
    /\ parsedResources = {}
    /\ parsedMetadata = NoArtifactMetadata
    /\ readPaths = {"caller-supplied"}
    /\ invokedTools = {}

EdgeReached ==
    /\ attempt = 0
    /\ phase = "settled"
    /\ boundary = "not-supplied"
    /\ evidence = "none"
    /\ parsed = "unobserved"
    /\ coverage = "unobserved"
    /\ publishedAttempt = 0
    /\ publishedComponents = {}
    /\ successfulAttempts = {}

RecoveryReached ==
    /\ attempt \in 2..MaxAttempts
    /\ phase = "settled"
    /\ boundary = "local-artifact"
    /\ \E prior \in 1..(attempt - 1) :
          attemptOutcomes[prior] \in {"read-failure", "parse-failure"}
    /\ attemptOutcomes[attempt] = "valid"
    /\ evidence = "valid"
    /\ parsed = "parsed"
    /\ coverage = "complete"
    /\ publishedAttempt = attempt
    /\ publishedComponents = StateComponents
    /\ attempt \in successfulAttempts
    /\ artifactKind = "valid"
    /\ artifactResources = ArtifactResources
    /\ artifactMetadata = ArtifactMetadata
    /\ parsedResources = ArtifactResources
    /\ parsedMetadata = ArtifactMetadata
    /\ readPaths = {"caller-supplied"}
    /\ invokedTools = {}

NotReachedHappy == ~HappyReached
NotReachedAdverseRetry == ~AdverseRetryReached
NotReachedEdge == ~EdgeReached
NotReachedRecovery == ~RecoveryReached
NotReachedPublicApiWitness == ~PublicApiWitnessReached
NotReachedTerraformFixtureWitness == ~TerraformFixtureWitnessReached
NotReachedEmptyArtifactWitness == ~EmptyArtifactWitnessReached
NotReachedFailedPublicApiWitness == ~FailedPublicApiWitnessReached

Spec == Init /\ [][Next]_vars
====
