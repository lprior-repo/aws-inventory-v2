---- MODULE AssessmentAii22 ----
EXTENDS Naturals, Sequences

CONSTANT Scenario

VARIABLES phase, attempt, cursor, outcomes, stagedDeclarations, published,
          coverage, publishedDeclarations, priorPublishedDeclarations,
          sourceStatus
vars == <<phase, attempt, cursor, outcomes, stagedDeclarations, published,
          coverage, publishedDeclarations, priorPublishedDeclarations,
          sourceStatus>>

Scenarios == {"happy", "failure", "edge"}
Phases == {"awaiting", "resolving", "complete", "unobserved"}
CoverageStates == {"unverified", "complete", "partial"}
SourceStates == {"unknown", "supplied", "unobserved"}
StackIds == {"NetworkStack", "ApplicationStack"}
TemplatePaths == {"templates/network.template.json", "templates/application.template.json"}

StackCount == IF Scenario = "edge" THEN 0 ELSE 2

StackId(index) ==
    CASE index = 1 -> "NetworkStack"
      [] index = 2 -> "ApplicationStack"

TemplatePath(index) ==
    CASE index = 1 -> "templates/network.template.json"
      [] index = 2 -> "templates/application.template.json"

Declaration(index) ==
    [artifactId |-> StackId(index),
     templatePath |-> TemplatePath(index),
     logicalId |-> IF index = 1 THEN "Vpc" ELSE "Assets",
     resourceType |-> IF index = 1 THEN "AWS::EC2::VPC" ELSE "AWS::S3::Bucket"]

Declarations == {Declaration(1), Declaration(2)}
NoDeclaration ==
    [artifactId |-> "", templatePath |-> "", logicalId |-> "", resourceType |-> ""]
OutcomeRecords ==
    { [stackId |-> id, templatePath |-> path, status |-> status,
       declaration |-> declaration] :
        id \in StackIds,
        path \in TemplatePaths,
        status \in {"resolved", "missing-template"},
        declaration \in {NoDeclaration} \cup Declarations }

TemplateEvidencePaths ==
    IF Scenario = "failure" /\ attempt = 2
    THEN {"templates/network.template.json"}
    ELSE TemplatePaths

TemplatePresent(index) == TemplatePath(index) \in TemplateEvidencePaths

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "awaiting"
    /\ attempt = 1
    /\ cursor = 1
    /\ outcomes = <<>>
    /\ stagedDeclarations = <<>>
    /\ published = FALSE
    /\ coverage = "unverified"
    /\ publishedDeclarations = <<>>
    /\ priorPublishedDeclarations = <<>>
    /\ sourceStatus = "unknown"

SupplyAssembly ==
    /\ phase = "awaiting"
    /\ Scenario \in {"happy", "failure"}
    /\ phase' = "resolving"
    /\ sourceStatus' = "supplied"
    /\ UNCHANGED <<attempt, cursor, outcomes, stagedDeclarations, published,
                   coverage, publishedDeclarations, priorPublishedDeclarations>>

ObserveNoAssembly ==
    /\ phase = "awaiting"
    /\ Scenario = "edge"
    /\ phase' = "unobserved"
    /\ sourceStatus' = "unobserved"
    /\ UNCHANGED <<attempt, cursor, outcomes, stagedDeclarations, published,
                   coverage, publishedDeclarations, priorPublishedDeclarations>>

ExtractStack ==
    /\ phase = "resolving"
    /\ cursor \in 1..StackCount
    /\ outcomes' = Append(outcomes,
        [stackId |-> StackId(cursor),
         templatePath |-> TemplatePath(cursor),
         status |-> IF TemplatePresent(cursor) THEN "resolved" ELSE "missing-template",
         declaration |-> IF TemplatePresent(cursor) THEN Declaration(cursor) ELSE NoDeclaration])
    /\ stagedDeclarations' =
        IF TemplatePresent(cursor)
        THEN Append(stagedDeclarations, Declaration(cursor))
        ELSE stagedDeclarations
    /\ cursor' = cursor + 1
    /\ UNCHANGED <<phase, attempt, published, coverage, publishedDeclarations,
                   priorPublishedDeclarations, sourceStatus>>

AllOutcomesResolved ==
    Len(outcomes) = StackCount
    /\ \A index \in DOMAIN outcomes : outcomes[index].status = "resolved"

ReturnReport ==
    /\ phase = "resolving"
    /\ cursor = StackCount + 1
    /\ phase' = "complete"
    /\ published' = AllOutcomesResolved
    /\ coverage' = IF AllOutcomesResolved THEN "complete" ELSE "partial"
    /\ publishedDeclarations' = IF AllOutcomesResolved THEN stagedDeclarations ELSE <<>>
    /\ UNCHANGED <<attempt, cursor, outcomes, stagedDeclarations,
                   priorPublishedDeclarations, sourceStatus>>

Replay ==
    /\ Scenario = "failure"
    /\ attempt = 1
    /\ phase = "complete"
    /\ published
    /\ coverage = "complete"
    /\ outcomes = <<
        [stackId |-> "NetworkStack", templatePath |-> "templates/network.template.json",
         status |-> "resolved", declaration |-> Declaration(1)],
        [stackId |-> "ApplicationStack", templatePath |-> "templates/application.template.json",
         status |-> "resolved", declaration |-> Declaration(2)]>>
    /\ publishedDeclarations = <<Declaration(1), Declaration(2)>>
    /\ phase' = "resolving"
    /\ attempt' = 2
    /\ cursor' = 1
    /\ outcomes' = <<>>
    /\ stagedDeclarations' = <<>>
    /\ published' = FALSE
    /\ coverage' = "unverified"
    /\ publishedDeclarations' = <<>>
    /\ priorPublishedDeclarations' = publishedDeclarations
    /\ UNCHANGED sourceStatus

TerminalStutter ==
    /\ phase \in {"complete", "unobserved"}
    /\ UNCHANGED vars

Next == SupplyAssembly \/ ObserveNoAssembly \/ ExtractStack \/ ReturnReport \/ Replay \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in Phases
    /\ attempt \in {1, 2}
    /\ (attempt = 2 => Scenario = "failure")
    /\ cursor \in 1..(StackCount + 1)
    /\ outcomes \in Seq(OutcomeRecords)
    /\ Len(outcomes) <= StackCount
    /\ stagedDeclarations \in Seq(Declarations)
    /\ published \in BOOLEAN
    /\ coverage \in CoverageStates
    /\ publishedDeclarations \in Seq(Declarations)
    /\ priorPublishedDeclarations \in Seq(Declarations)
    /\ Len(priorPublishedDeclarations) <= StackCount
    /\ sourceStatus \in SourceStates

ResolvedStacksPreserveIdentityAndEvidence ==
    \A index \in DOMAIN outcomes :
        /\ outcomes[index].stackId = StackId(index)
        /\ outcomes[index].templatePath = TemplatePath(index)
        /\ IF outcomes[index].status = "resolved"
           THEN
               /\ outcomes[index].declaration.artifactId = StackId(index)
               /\ outcomes[index].declaration.templatePath = TemplatePath(index)
               /\ outcomes[index].declaration.logicalId =
                    IF index = 1 THEN "Vpc" ELSE "Assets"
               /\ outcomes[index].declaration.resourceType =
                    IF index = 1 THEN "AWS::EC2::VPC" ELSE "AWS::S3::Bucket"
               /\ (Scenario = "happy"
                   \/ (Scenario = "failure" /\ attempt = 1)
                   \/ (Scenario = "failure" /\ attempt = 2 /\ index = 1))
           ELSE
               /\ outcomes[index].status = "missing-template"
               /\ outcomes[index].declaration = NoDeclaration
               /\ Scenario = "failure"
               /\ attempt = 2
               /\ index = 2

ResolvedOutcomeIndexes ==
    SelectSeq([index \in 1..Len(outcomes) |-> index],
              LAMBDA index: outcomes[index].status = "resolved")

StagedDeclarationsMatchResolvedEvidence ==
    stagedDeclarations =
        [position \in 1..Len(ResolvedOutcomeIndexes) |->
            outcomes[ResolvedOutcomeIndexes[position]].declaration]

CoverageReflectsAllStackResults ==
    phase = "complete" =>
        /\ Len(outcomes) = StackCount
        /\ coverage = IF AllOutcomesResolved THEN "complete" ELSE "partial"

NoPrematureSuccessfulCoverage ==
    phase # "complete" => coverage = "unverified" /\ ~published

NoPartialPublication ==
    /\ (~published => publishedDeclarations = <<>>)
    /\ (published =>
        /\ phase = "complete"
        /\ coverage = "complete"
        /\ publishedDeclarations = stagedDeclarations)

PublishedReportMatchesResolvedEvidence ==
    published =>
        /\ phase = "complete"
        /\ coverage = "complete"
        /\ publishedDeclarations = stagedDeclarations
        /\ Len(outcomes) = StackCount
        /\ \A index \in DOMAIN outcomes :
            outcomes[index].status = "resolved"

ReplayRetainsOnlyHistoricalSuccess ==
    /\ (attempt = 1 => priorPublishedDeclarations = <<>>)
    /\ (attempt = 2 =>
        /\ Scenario = "failure"
        /\ priorPublishedDeclarations = <<Declaration(1), Declaration(2)>>)

AbsentAssemblyRemainsUnobserved ==
    sourceStatus = "unobserved" =>
        /\ phase = "unobserved"
        /\ ~published
        /\ coverage = "unverified"
        /\ publishedDeclarations = <<>>
        /\ outcomes = <<>>

ReachedHappy ==
    /\ Scenario = "happy"
    /\ attempt = 1
    /\ phase = "complete"
    /\ Len(outcomes) = 2
    /\ outcomes[1].stackId = "NetworkStack"
    /\ outcomes[1].templatePath = "templates/network.template.json"
    /\ outcomes[1].status = "resolved"
    /\ outcomes[1].declaration = Declaration(1)
    /\ outcomes[2].stackId = "ApplicationStack"
    /\ outcomes[2].templatePath = "templates/application.template.json"
    /\ outcomes[2].status = "resolved"
    /\ outcomes[2].declaration = Declaration(2)
    /\ coverage = "complete"
    /\ published
    /\ publishedDeclarations = <<Declaration(1), Declaration(2)>>

ReachedFailure ==
    /\ Scenario = "failure"
    /\ attempt = 2
    /\ phase = "complete"
    /\ Len(outcomes) = 2
    /\ outcomes[1].stackId = "NetworkStack"
    /\ outcomes[1].templatePath = "templates/network.template.json"
    /\ outcomes[1].status = "resolved"
    /\ outcomes[1].declaration = Declaration(1)
    /\ outcomes[2].stackId = "ApplicationStack"
    /\ outcomes[2].templatePath = "templates/application.template.json"
    /\ outcomes[2].status = "missing-template"
    /\ outcomes[2].declaration = NoDeclaration
    /\ coverage = "partial"
    /\ ~published
    /\ publishedDeclarations = <<>>
    /\ priorPublishedDeclarations = <<Declaration(1), Declaration(2)>>

ReachedEdge ==
    /\ Scenario = "edge"
    /\ attempt = 1
    /\ phase = "unobserved"
    /\ sourceStatus = "unobserved"
    /\ ~published
    /\ coverage = "unverified"
    /\ outcomes = <<>>
    /\ publishedDeclarations = <<>>

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
