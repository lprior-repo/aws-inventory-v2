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
Boundaries == {"pending", "local-artifact", "absent"}
Evidence == {"none", "valid", "read-failure", "parse-failure", "unknown", "partial"}
ParsedStates == {"unobserved", "parsed", "unparsed"}
CoverageStates == {"unobserved", "complete", "failed"}
ArtifactKinds == {"valid", "malformed", "unreadable", "unknown", "partial"}
TerraformResource == [address |-> "aws_s3_bucket.logs",
                     provider |-> "registry.terraform.io/hashicorp/aws",
                     id |-> "terraform-bucket"]
ArtifactResources == {TerraformResource}
ArtifactMetadata == [version |-> 4,
                     serial |-> 17,
                     lineage |-> "terraform-lineage-aii21"]
EmptyMetadata == [version |-> 0,
                  serial |-> 0,
                  lineage |-> ""]
ExpectedState == [version |-> 4,
                  serial |-> 17,
                  lineage |-> "terraform-lineage-aii21",
                  resources |-> {TerraformResource}]
EmptyState == [version |-> 0,
                serial |-> 0,
                lineage |-> "",
                resources |-> {}]
ExpectedResult == [coverage |-> "complete", state |-> ExpectedState]
SuppliedResources(kind) == IF kind = "valid" THEN ArtifactResources ELSE {}
Paths == {"caller-supplied", "arbitrary"}
Tools == {"terraform", "tofu"}
IngestResult == [coverage |-> coverage,
                 state |-> IF parsed = "parsed"
                              THEN [version |-> parsedMetadata.version,
                                    serial |-> parsedMetadata.serial,
                                    lineage |-> parsedMetadata.lineage,
                                    resources |-> parsedResources]
                              ELSE EmptyState]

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
    /\ artifactMetadata = EmptyMetadata
    /\ parsedResources = {}
    /\ parsedMetadata = EmptyMetadata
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
    /\ artifactMetadata' = IF kind = "valid" THEN ArtifactMetadata ELSE EmptyMetadata
    /\ parsedResources' = {}
    /\ parsedMetadata' = EmptyMetadata
    /\ readPaths' = readPaths \cup {IF EffectFault THEN "arbitrary" ELSE "caller-supplied"}
    /\ invokedTools' = IF EffectFault THEN invokedTools \cup {"terraform"} ELSE invokedTools

NoArtifactSupplied ==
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
    /\ artifactMetadata' = EmptyMetadata
    /\ parsedResources' = {}
    /\ parsedMetadata' = EmptyMetadata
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
    /\ artifactMetadata' = IF kind = "valid" THEN ArtifactMetadata ELSE EmptyMetadata
    /\ parsedResources' = {}
    /\ parsedMetadata' = EmptyMetadata
    /\ readPaths' = readPaths \cup {IF EffectFault THEN "arbitrary" ELSE "caller-supplied"}
    /\ invokedTools' = IF EffectFault THEN invokedTools \cup {"terraform"} ELSE invokedTools

ConsumeValidArtifact ==
    /\ phase = "awaiting"
    /\ boundary = "local-artifact"
    /\ artifactKind = "valid"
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
                              THEN artifactResources \ {TerraformResource}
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
    /\ parsedMetadata' = EmptyMetadata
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
    /\ parsedMetadata' = EmptyMetadata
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
    /\ parsedMetadata' = EmptyMetadata
    /\ readPaths' = readPaths
    /\ invokedTools' = invokedTools

Terminal ==
    /\ phase = "settled"
    /\ UNCHANGED vars

Next ==
    \/ (\E kind \in ArtifactKinds : BeginLocalArtifact(kind))
    \/ NoArtifactSupplied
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
    /\ artifactMetadata \in {ArtifactMetadata, EmptyMetadata}
    /\ parsedResources \subseteq ArtifactResources
    /\ parsedMetadata \in {ArtifactMetadata, EmptyMetadata}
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
        /\ artifactKind = "valid"
        /\ artifactResources = ArtifactResources
        /\ artifactMetadata = ArtifactMetadata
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

PublicResultMatchesPublishedStateApi ==
    /\ DOMAIN IngestResult = {"coverage", "state"}
    /\ (parsed = "parsed" =>
          DOMAIN IngestResult.state = {"version", "serial", "lineage", "resources"})
    /\ (parsed # "parsed" => IngestResult.state = EmptyState)
    /\ (coverage = "complete" =>
          IngestResult = [coverage |-> "complete", state |-> ExpectedState])
    /\ (coverage \in {"failed", "unobserved"} =>
          IngestResult = [coverage |-> coverage, state |-> EmptyState])

ParsedPayloadMatchesCoverage ==
    /\ (IngestResult.coverage = "complete" =>
          /\ parsed = "parsed"
          /\ IngestResult.state = [version |-> artifactMetadata.version,
                                   serial |-> artifactMetadata.serial,
                                   lineage |-> artifactMetadata.lineage,
                                   resources |-> artifactResources])
    /\ (IngestResult.coverage \in {"failed", "unobserved"} =>
          IngestResult.state = EmptyState)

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
    boundary = "absent" =>
        /\ attempt = 0
        /\ evidence = "none"
        /\ parsed = "unobserved"
        /\ coverage = "unobserved"
        /\ publishedAttempt = 0
        /\ publishedComponents = {}
        /\ successfulAttempts = {}
        /\ attemptOutcomes = [i \in 1..MaxAttempts |-> "none"]
        /\ artifactKind = "none"
        /\ artifactResources = {}
        /\ artifactMetadata = EmptyMetadata
        /\ parsedResources = {}
        /\ parsedMetadata = EmptyMetadata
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
    /\ artifactMetadata = EmptyMetadata
    /\ parsedResources = {}
    /\ parsedMetadata = EmptyMetadata
    /\ readPaths = {"caller-supplied"}
    /\ invokedTools = {}

EdgeReached ==
    /\ attempt = 0
    /\ phase = "settled"
    /\ boundary = "absent"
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

Spec == Init /\ [][Next]_vars
====
