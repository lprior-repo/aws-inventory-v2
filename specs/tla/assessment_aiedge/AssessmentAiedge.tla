---- MODULE AssessmentAiedge ----
EXTENDS FiniteSets, Naturals, Sequences

CONSTANT Scenario

VARIABLES phase, attempt, cursor, stagedEdges, stagedRefs, visibleEdges,
          visibleRefs, forwardIndex, reverseIndex, visibleEligible,
          visibleDefault, outcome, priorBoundaryObserved
vars == <<phase, attempt, cursor, stagedEdges, stagedRefs, visibleEdges,
          visibleRefs, forwardIndex, reverseIndex, visibleEligible,
          visibleDefault, outcome, priorBoundaryObserved>>

Scenarios == {"happy", "failure", "edge", "inaccessible", "failed", "unsupported"}
ScopeOutcomeScenarios == {"inaccessible", "failed", "unsupported"}
Phases == {"idle", "processing", "published", "rejected"}
Outcomes == {"none", "success", "incomplete"}
Resolutions == {"resolved", "ambiguous", "unverified"}
ScopeOutcomes == {"complete", "partial", "inaccessible", "unsupported", "failed", "unobserved"}
Provenances == {"model", "reviewed-rule", "inferred-exact"}
MaxReferences == 4
ScopeKey(service, operation, parent, branch, context) ==
    [service |-> service, operation |-> operation, parent |-> parent,
     branch |-> branch, context |-> context]
UnknownScope == ScopeKey("unknown", "", "", "", "")
PrimaryScope == ScopeKey("example-service", "inventory", "source-root", "main", "full")
AlternateScope == ScopeKey("example-service", "related", "shared-parent", "candidate-branch", "context-2")
ScopeKeys == {PrimaryScope, AlternateScope}

ResourceKey(account, region, kind, id) ==
    [account |-> account, region |-> region, kind |-> kind, id |-> id]

SourceA == ResourceKey("123456789012", "us-east-1", "AWS::Example::Node", "node-a")
TargetB == ResourceKey("123456789012", "us-east-1", "AWS::Example::Node", "node-b")
TargetC == ResourceKey("123456789012", "us-east-1", "AWS::Example::Alternate", "node-b")
SelfKey == ResourceKey("123456789012", "us-east-1", "AWS::Example::Node", "node-self")
AllResources == {SourceA, TargetB, TargetC, SelfKey}
FixtureEligible == IF Scenario = "edge" THEN {SelfKey} ELSE {SourceA, TargetB, TargetC}
FixtureDefault == IF Scenario = "edge" THEN {SelfKey} ELSE {SourceA, TargetB}

ScopeMembers(scope) ==
    IF scope = PrimaryScope THEN {SourceA, TargetB, TargetC, SelfKey}
    ELSE IF scope = AlternateScope THEN {SourceA, TargetB, TargetC}
    ELSE {}

Reference(id, sourceKey, sourceScopeKey, relation, provenance, targetAccount,
          targetRegion, candidateKinds, targetId, scopeMetadata, targetScopeKey,
          explanation, sourceEvidence) ==
    [id |-> id,
     sourceKey |-> sourceKey,
     sourceScopeKey |-> sourceScopeKey,
     relation |-> relation,
     provenance |-> provenance,
     targetAccount |-> targetAccount,
     targetRegion |-> targetRegion,
     candidateKinds |-> candidateKinds,
     targetId |-> targetId,
     scopeMetadata |-> scopeMetadata,
     targetScopeKey |-> targetScopeKey,
     explanation |-> explanation,
     explanationEvidence |-> sourceEvidence,
     sourceEvidence |-> sourceEvidence]

ForwardRef == Reference("forward", SourceA, PrimaryScope, "attached-to", "model",
                        "123456789012", "us-east-1", {"AWS::Example::Node"},
                        "node-b", "present", PrimaryScope,
                        "candidate from source edge evidence", "source-evidence-forward")
ReverseRef == Reference("reverse", TargetB, PrimaryScope, "attached-to", "reviewed-rule",
                        "123456789012", "us-east-1", {"AWS::Example::Node"},
                        "node-a", "present", PrimaryScope,
                        "candidate from reviewed edge evidence", "source-evidence-reverse")
AmbiguousRef == Reference("ambiguous", SourceA, PrimaryScope, "connects-to", "inferred-exact",
                          "123456789012", "us-east-1",
                          {"AWS::Example::Node", "AWS::Example::Alternate"},
                          "node-b", "present", PrimaryScope,
                          "multiple identity candidates retained", "source-evidence-ambiguous")
MissingScopeRef == Reference("missing-scope", SourceA, PrimaryScope, "depends-on", "model",
                             "123456789012", "us-east-1", {"AWS::Example::Node"},
                             "node-b", "missing", UnknownScope,
                             "scope metadata unavailable", "source-evidence-missing-scope")
PartialRef == Reference("partial-target", SourceA, AlternateScope, "attached-to", "reviewed-rule",
                        "123456789012", "us-east-1", {"AWS::Example::Node"},
                        "node-b", "present", PrimaryScope,
                        "target scope is partial", "source-evidence-partial-target")
SafeRef == Reference("safe-prefix", SourceA, AlternateScope, "routes-to", "model",
                     "123456789012", "us-east-1", {"AWS::Example::Alternate"},
                     "node-b", "present", AlternateScope,
                     "alternate kind identifies target", "source-evidence-safe-prefix")
SelfRef == Reference("self-loop", SelfKey, PrimaryScope, "contains", "model",
                     "123456789012", "us-east-1", {"AWS::Example::Node"},
                     "node-self", "present", PrimaryScope,
                     "self reference from edge evidence", "source-evidence-self-loop")
AllReferences == {ForwardRef, ReverseRef, AmbiguousRef, MissingScopeRef,
                  PartialRef, SafeRef, SelfRef}

CurrentRefs ==
    IF Scenario = "edge" THEN <<SelfRef>>
    ELSE IF Scenario \in ScopeOutcomeScenarios THEN <<PartialRef>>
    ELSE IF Scenario = "failure" /\ attempt = 2 THEN <<SafeRef, PartialRef>>
    ELSE IF Scenario = "failure" /\ attempt = 3
         THEN <<ForwardRef, ReverseRef, AmbiguousRef, MissingScopeRef>>
    ELSE IF Scenario = "happy" THEN <<ForwardRef, AmbiguousRef, MissingScopeRef>>
    ELSE <<ForwardRef, ReverseRef, AmbiguousRef, MissingScopeRef>>

CandidateMatches(resource, targetAccount, targetRegion, candidateKinds, targetId) ==
    /\ resource.account = targetAccount
    /\ resource.region = targetRegion
    /\ resource.kind \in candidateKinds
    /\ resource.id = targetId

Candidates(ref) ==
    LET targetAccount == ref.targetAccount
        targetRegion == ref.targetRegion
        candidateKinds == ref.candidateKinds
        targetId == ref.targetId
    IN {resource \in AllResources :
          CandidateMatches(resource, targetAccount, targetRegion,
                           candidateKinds, targetId)}

ScopeStatus(scope, currentAttempt) ==
    IF scope = UnknownScope THEN "unobserved"
    ELSE IF Scenario = "failure" /\ currentAttempt = 2 /\ scope = PrimaryScope
         THEN "partial"
    ELSE IF Scenario \in ScopeOutcomeScenarios
             /\ currentAttempt = 1
             /\ scope = PrimaryScope
         THEN Scenario
    ELSE "complete"

SourceScopeComplete(sourceScopeKey, sourceKey, currentAttempt) ==
    /\ ScopeStatus(sourceScopeKey, currentAttempt) = "complete"
    /\ sourceKey \in ScopeMembers(sourceScopeKey)

TargetScopeComplete(targetScopeKey, matches, currentAttempt) ==
    /\ ScopeStatus(targetScopeKey, currentAttempt) = "complete"
    /\ \A resource \in matches : resource \in ScopeMembers(targetScopeKey)

ScopeComplete(ref, matches, currentAttempt) ==
    LET sourceScopeKey == ref.sourceScopeKey
        targetScopeKey == ref.targetScopeKey
        sourceKey == ref.sourceKey
    IN /\ SourceScopeComplete(sourceScopeKey, sourceKey, currentAttempt)
       /\ TargetScopeComplete(targetScopeKey, matches, currentAttempt)

UniqueTarget(ref) ==
    LET candidates == Candidates(ref)
    IN CHOOSE resource \in candidates : TRUE

Resolution(ref, currentAttempt) ==
    LET matches == Candidates(ref)
        scopeMetadata == ref.scopeMetadata
        sourceKey == ref.sourceKey
    IN IF scopeMetadata = "missing" THEN "unverified"
       ELSE IF Cardinality(matches) > 1
            THEN IF ScopeComplete(ref, matches, currentAttempt)
                 THEN "ambiguous" ELSE "unverified"
       ELSE IF Cardinality(matches) = 1
            THEN IF ScopeComplete(ref, matches, currentAttempt)
                      /\ UniqueTarget(ref) \in FixtureEligible
                 THEN "resolved" ELSE "unverified"
       ELSE "unverified"

EdgeFor(ref) ==
    LET sourceKey == ref.sourceKey
        relation == ref.relation
        provenance == ref.provenance
        referenceId == ref.id
    IN [from |-> sourceKey,
        to |-> UniqueTarget(ref),
        relation |-> relation,
        provenance |-> provenance,
        referenceId |-> referenceId]

TargetScopeOutcomeFor(targetScopeKey, currentAttempt) ==
    ScopeStatus(targetScopeKey, currentAttempt)

TargetScopeOutcomes(ref, currentAttempt) ==
    LET candidates == Candidates(ref)
        targetScopeKey == ref.targetScopeKey
    IN [resource \in candidates |->
          TargetScopeOutcomeFor(targetScopeKey, currentAttempt)]

ClaimResolution(matches) ==
    IF Cardinality(matches) > 1 THEN "ambiguous"
    ELSE IF Cardinality(matches) = 1 THEN "resolved"
    ELSE "unresolved"

ReferenceResult(ref, resolution, currentAttempt) ==
    LET sourceScopeKey == ref.sourceScopeKey
        targetScopeKey == ref.targetScopeKey
        sourceKey == ref.sourceKey
        relation == ref.relation
        provenance == ref.provenance
        candidates == Candidates(ref)
        scopeMetadata == ref.scopeMetadata
        explanation == ref.explanation
        explanationEvidence == ref.explanationEvidence
        sourceEvidence == ref.sourceEvidence
    IN [id |-> ref.id,
        sourceKey |-> sourceKey,
        claimedResolution |-> ClaimResolution(candidates),
        sourceScopeKey |-> sourceScopeKey,
        targetScopeKey |-> targetScopeKey,
        scopeAttempt |-> currentAttempt,
        relation |-> relation,
        provenance |-> provenance,
        candidates |-> candidates,
        scopeMetadata |-> scopeMetadata,
        sourceScopeOutcome |-> ScopeStatus(sourceScopeKey, currentAttempt),
        targetScopeOutcome |-> ScopeStatus(targetScopeKey, currentAttempt),
        targetScopeOutcomes |-> TargetScopeOutcomes(ref, currentAttempt),
        explanation |-> explanation,
        explanationEvidence |-> explanationEvidence,
        sourceEvidence |-> sourceEvidence,
        resolution |-> resolution]

IncompleteScopeResult(result) ==
    LET sourceScopeOutcome == result.sourceScopeOutcome
        scopeMetadata == result.scopeMetadata
        targetScopeOutcome == result.targetScopeOutcome
    IN \/ sourceScopeOutcome # "complete"
       \/ /\ scopeMetadata = "present"
          /\ targetScopeOutcome # "complete"

IncompleteScopeObserved ==
    \E result \in stagedRefs : IncompleteScopeResult(result)

CurrentRefSet ==
    {CurrentRefs[index] : index \in 1..Len(CurrentRefs)}

ReferenceResultsForAttempt(currentAttempt) ==
    {ReferenceResult(ref, Resolution(ref, currentAttempt), currentAttempt) :
        ref \in CurrentRefSet}

ReferenceResultSource(edge) ==
    CHOOSE result \in visibleRefs : result.id = edge.referenceId

PossibleEdges ==
    {EdgeFor(ref) : ref \in {ForwardRef, ReverseRef, MissingScopeRef,
                              PartialRef, SafeRef, SelfRef}}
PossibleReferenceResults ==
    {ReferenceResult(ref, resolution, currentAttempt) :
        ref \in AllReferences,
        resolution \in Resolutions,
        currentAttempt \in 1..3}
ForwardClaim(result) ==
    <<result.sourceKey, result.candidates, result.relation,
      result.provenance, result.id>>
ForwardClaimProjection(results) ==
    {ForwardClaim(result) : result \in results}
ReverseClaimEntries(result) ==
    LET candidates == result.candidates
        sourceKey == result.sourceKey
        relation == result.relation
        provenance == result.provenance
        referenceId == result.id
    IN IF result.claimedResolution \in {"resolved", "ambiguous"}
       THEN UNION {{resource} \X {sourceKey} \X {relation}
                    \X {provenance} \X {referenceId} : resource \in candidates}
       ELSE {}

ReverseClaimProjection(results) ==
    UNION {ReverseClaimEntries(result) : result \in results}

Outgoing(resource) ==
    UNION {IF claim[1] = resource THEN claim[2] ELSE {} : claim \in forwardIndex}
Incoming(resource) ==
    UNION {IF claim[1] = resource THEN {claim[2]} ELSE {} : claim \in reverseIndex}

ReferenceSectionCertified == FALSE

ConsumerDecision(resource) ==
    LET hasReferences == Outgoing(resource) # {} \/ Incoming(resource) # {}
    IN IF hasReferences THEN "claims-observed"
       ELSE IF ReferenceSectionCertified
                 /\ resource \in ScopeMembers(PrimaryScope)
                 /\ ScopeStatus(PrimaryScope, attempt) = "complete"
            THEN "isolated"
            ELSE "indeterminate"

NoUnsupportedAbsenceInference ==
    \A resource \in AllResources :
        (Outgoing(resource) = {} /\ Incoming(resource) = {})
            => ConsumerDecision(resource) = "indeterminate"

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "idle"
    /\ attempt = 0
    /\ cursor = 0
    /\ stagedEdges = {}
    /\ stagedRefs = {}
    /\ visibleEdges = {}
    /\ visibleRefs = {}
    /\ forwardIndex = {}
    /\ reverseIndex = {}
    /\ visibleEligible = {}
    /\ visibleDefault = {}
    /\ outcome = "none"
    /\ priorBoundaryObserved = FALSE

Begin ==
    /\ phase = "idle"
    /\ attempt = 0
    /\ Scenario \in Scenarios
    /\ phase' = "processing"
    /\ attempt' = 1
    /\ cursor' = 0
    /\ stagedEdges' = {}
    /\ stagedRefs' = {}
    /\ visibleEdges' = {}
    /\ visibleRefs' = {}
    /\ forwardIndex' = {}
    /\ reverseIndex' = {}
    /\ visibleEligible' = {}
    /\ visibleDefault' = {}
    /\ outcome' = "none"
    /\ UNCHANGED priorBoundaryObserved

BeginAdverseRetry ==
    /\ Scenario = "failure"
    /\ phase = "published"
    /\ attempt = 1
    /\ priorBoundaryObserved
    /\ phase' = "processing"
    /\ attempt' = 2
    /\ cursor' = 0
    /\ stagedEdges' = {}
    /\ stagedRefs' = {}
    /\ visibleEdges' = {}
    /\ visibleRefs' = {}
    /\ forwardIndex' = {}
    /\ reverseIndex' = {}
    /\ visibleEligible' = {}
    /\ visibleDefault' = {}
    /\ outcome' = "none"
    /\ UNCHANGED priorBoundaryObserved

BeginRecovery ==
    /\ Scenario = "failure"
    /\ phase = "rejected"
    /\ attempt = 2
    /\ priorBoundaryObserved
    /\ phase' = "processing"
    /\ attempt' = 3
    /\ cursor' = 0
    /\ stagedEdges' = {}
    /\ stagedRefs' = {}
    /\ visibleEdges' = {}
    /\ visibleRefs' = {}
    /\ forwardIndex' = {}
    /\ reverseIndex' = {}
    /\ visibleEligible' = {}
    /\ visibleDefault' = {}
    /\ outcome' = "none"
    /\ UNCHANGED priorBoundaryObserved

ProcessNext ==
    /\ phase = "processing"
    /\ cursor < Len(CurrentRefs)
    /\ LET ref == CurrentRefs[cursor + 1]
           resolution == Resolution(ref, attempt)
           result == ReferenceResult(ref, resolution, attempt)
           nextRefs == stagedRefs \cup {result}
           nextEdges == IF resolution = "resolved"
                       THEN stagedEdges \cup {EdgeFor(ref)}
                       ELSE stagedEdges
       IN /\ stagedRefs' = nextRefs
          /\ stagedEdges' = nextEdges
    /\ cursor' = cursor + 1
    /\ UNCHANGED <<phase, attempt, visibleEdges, visibleRefs,
                    forwardIndex, reverseIndex, visibleEligible,
                    visibleDefault, outcome, priorBoundaryObserved>>

PublishComplete ==
    /\ phase = "processing"
    /\ cursor = Len(CurrentRefs)
    /\ ~(Scenario = "failure" /\ attempt = 2)
    /\ ~IncompleteScopeObserved
    /\ phase' = "published"
    /\ visibleEdges' = stagedEdges
    /\ visibleRefs' = stagedRefs
    /\ forwardIndex' = ForwardClaimProjection(stagedRefs)
    /\ reverseIndex' = ReverseClaimProjection(stagedRefs)
    /\ visibleEligible' = FixtureEligible
    /\ visibleDefault' = FixtureDefault
    /\ outcome' = "success"
    /\ UNCHANGED <<attempt, cursor, stagedEdges, stagedRefs,
                    priorBoundaryObserved>>

RejectPartialTarget ==
    /\ Scenario = "failure"
    /\ attempt = 2
    /\ phase = "processing"
    /\ cursor = Len(CurrentRefs)
    /\ \E result \in stagedRefs :
         /\ result.id = "partial-target"
         /\ result.resolution = "unverified"
         /\ TargetB \in result.candidates
    /\ phase' = "rejected"
    /\ visibleEdges' = {}
    /\ visibleRefs' = {}
    /\ forwardIndex' = {}
    /\ reverseIndex' = {}
    /\ visibleEligible' = {}
    /\ visibleDefault' = {}
    /\ outcome' = "incomplete"
    /\ UNCHANGED <<attempt, cursor, stagedEdges, stagedRefs,
                    priorBoundaryObserved>>

RejectIncompleteScope ==
    /\ Scenario \in ScopeOutcomeScenarios
    /\ attempt = 1
    /\ phase = "processing"
    /\ cursor = Len(CurrentRefs)
    /\ IncompleteScopeObserved
    /\ phase' = "rejected"
    /\ visibleEdges' = {}
    /\ visibleRefs' = {}
    /\ forwardIndex' = {}
    /\ reverseIndex' = {}
    /\ visibleEligible' = {}
    /\ visibleDefault' = {}
    /\ outcome' = "incomplete"
    /\ UNCHANGED <<attempt, cursor, stagedEdges, stagedRefs,
                    priorBoundaryObserved>>

ObserveBoundary ==
    /\ phase = "published"
    /\ outcome = "success"
    /\ ~priorBoundaryObserved
    /\ forwardIndex = ForwardClaimProjection(visibleRefs)
    /\ reverseIndex = ReverseClaimProjection(visibleRefs)
    /\ priorBoundaryObserved' = TRUE
    /\ UNCHANGED <<phase, attempt, cursor, stagedEdges, stagedRefs,
                    visibleEdges, visibleRefs, forwardIndex, reverseIndex,
                    visibleEligible, visibleDefault, outcome>>

TerminalStutter ==
    /\ phase \in {"published", "rejected"}
    /\ UNCHANGED vars

Next ==
    \/ Begin
    \/ BeginAdverseRetry
    \/ BeginRecovery
    \/ ProcessNext
    \/ PublishComplete
    \/ RejectPartialTarget
    \/ RejectIncompleteScope
    \/ ObserveBoundary
    \/ TerminalStutter

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in Phases
    /\ cursor \in 0..MaxReferences
    /\ attempt \in 0..3
    /\ stagedEdges \subseteq PossibleEdges
    /\ stagedRefs \subseteq PossibleReferenceResults
    /\ visibleEdges \subseteq PossibleEdges
    /\ visibleRefs \subseteq PossibleReferenceResults
    /\ forwardIndex \subseteq ForwardClaimProjection(PossibleReferenceResults)
    /\ reverseIndex \subseteq ReverseClaimProjection(PossibleReferenceResults)
    /\ visibleEligible \subseteq AllResources
    /\ visibleDefault \subseteq AllResources
    /\ outcome \in Outcomes
    /\ priorBoundaryObserved \in BOOLEAN
    /\ Cardinality(stagedEdges) <= MaxReferences
    /\ Cardinality(stagedRefs) <= MaxReferences
    /\ Cardinality(visibleEdges) <= MaxReferences
    /\ Cardinality(visibleRefs) <= MaxReferences
    /\ Cardinality(forwardIndex) <= MaxReferences
    /\ Cardinality(reverseIndex) <= 2 * MaxReferences

EligibleAndDefaultPreserved ==
    /\ FixtureDefault \subseteq FixtureEligible
    /\ (phase = "published" =>
          /\ visibleEligible = FixtureEligible
          /\ visibleDefault = FixtureDefault)
    /\ (phase # "published" =>
          /\ visibleEligible = {}
          /\ visibleDefault = {})
    /\ (Scenario # "edge" /\ phase = "published" =>
          /\ TargetC \in visibleEligible
          /\ TargetC \notin visibleDefault)

ReferenceScopeOutcomesTyped ==
    /\ \A result \in stagedRefs \cup visibleRefs :
          /\ result.sourceScopeOutcome \in ScopeOutcomes
          /\ result.targetScopeOutcome \in ScopeOutcomes
          /\ result.targetScopeOutcomes \in [result.candidates -> ScopeOutcomes]
    /\ \A scope \in ScopeKeys \cup {UnknownScope} :
          ScopeStatus(scope, attempt) \in ScopeOutcomes

ResolutionUsesScopedEvidence ==
    \A result \in stagedRefs \cup visibleRefs :
        /\ result.sourceScopeKey \in ScopeKeys
        /\ result.targetScopeKey \in ScopeKeys \cup {UnknownScope}
        /\ result.scopeAttempt \in 1..3
        /\ result.sourceScopeOutcome =
              ScopeStatus(result.sourceScopeKey, result.scopeAttempt)
        /\ result.targetScopeOutcome =
              ScopeStatus(result.targetScopeKey, result.scopeAttempt)
        /\ result.targetScopeOutcomes =
              [resource \in result.candidates |-> result.targetScopeOutcome]
        /\ (result.scopeMetadata = "present" =>
              /\ result.sourceKey \in ScopeMembers(result.sourceScopeKey)
              /\ result.candidates \subseteq ScopeMembers(result.targetScopeKey))
        /\ (result.scopeMetadata = "missing" =>
              /\ result.targetScopeKey = UnknownScope
              /\ result.targetScopeOutcome = "unobserved")
        /\ (result.resolution = "resolved" =>
              /\ result.scopeMetadata = "present"
              /\ result.sourceScopeOutcome = "complete"
              /\ result.targetScopeOutcome = "complete"
              /\ result.sourceKey \in ScopeMembers(result.sourceScopeKey)
              /\ result.candidates \subseteq ScopeMembers(result.targetScopeKey))

IncompleteScopeCannotResolve ==
    \A result \in stagedRefs \cup visibleRefs :
        (result.sourceScopeOutcome # "complete"
         \/ result.targetScopeOutcome # "complete"
         \/ \E resource \in result.candidates :
                result.targetScopeOutcomes[resource] # "complete")
        => result.resolution # "resolved"

DirectionalIndexesMatchEdges ==
    \A edge \in visibleEdges :
        /\ <<edge.from, {edge.to}, edge.relation,
             edge.provenance, edge.referenceId>> \in forwardIndex
        /\ <<edge.to, edge.from, edge.relation,
             edge.provenance, edge.referenceId>> \in reverseIndex

ClaimIndexesMatchReferences ==
    /\ forwardIndex = ForwardClaimProjection(visibleRefs)
    /\ reverseIndex = ReverseClaimProjection(visibleRefs)
    /\ \A result \in visibleRefs :
          /\ result.claimedResolution = ClaimResolution(result.candidates)
          /\ <<result.sourceKey, result.candidates, result.relation,
               result.provenance, result.id>> \in forwardIndex
          /\ (result.claimedResolution \in {"resolved", "ambiguous"} =>
                \A resource \in result.candidates :
                    <<resource, result.sourceKey, result.relation,
                      result.provenance, result.id>> \in reverseIndex)

NeighborsRespectDirection ==
    /\ \A resource \in AllResources :
          /\ Outgoing(resource) =
               UNION {IF result.sourceKey = resource
                      THEN result.candidates ELSE {} : result \in visibleRefs}
          /\ Incoming(resource) =
               UNION {IF result.claimedResolution \in {"resolved", "ambiguous"}
                         /\ resource \in result.candidates
                      THEN {result.sourceKey} ELSE {} : result \in visibleRefs}
    /\ \A source \in AllResources :
          \A target \in Outgoing(source) : source \in Incoming(target)
    /\ \A target \in AllResources :
          \A source \in Incoming(target) : target \in Outgoing(source)

AmbiguousReferencesRetained ==
    /\ (phase = "published" /\ Scenario # "edge" =>
          \E result \in visibleRefs :
              /\ result.id = "ambiguous"
              /\ result.candidates = {TargetB, TargetC}
              /\ result.resolution = "ambiguous")
    /\ (phase = "published" =>
          \A edge \in visibleEdges : edge.referenceId # "ambiguous")

MissingScopeRetained ==
    phase = "published" /\ Scenario # "edge" =>
        \E result \in visibleRefs :
            /\ result.id = "missing-scope"
            /\ result.scopeMetadata = "missing"
            /\ result.targetScopeKey = UnknownScope
            /\ result.targetScopeOutcome = "unobserved"
            /\ result.candidates = {TargetB}
            /\ result.resolution = "unverified"
            /\ result.explanation = "scope metadata unavailable"
            /\ result.explanationEvidence = result.sourceEvidence
            /\ result.sourceEvidence = "source-evidence-missing-scope"

MissingScopeCannotCreateEdge ==
    /\ \A result \in stagedRefs \cup visibleRefs :
          result.id = "missing-scope" =>
              /\ result.scopeMetadata = "missing"
              /\ result.candidates = {TargetB}
              /\ result.resolution = "unverified"
    /\ \A edge \in visibleEdges : edge.referenceId # "missing-scope"

ReferenceExplanationLinked ==
    \A result \in stagedRefs \cup visibleRefs :
        /\ result.explanation # ""
        /\ result.explanationEvidence = result.sourceEvidence

NoUnverifiedEdges ==
    \A edge \in visibleEdges :
        \E result \in visibleRefs :
            LET edgeId == edge.referenceId
                resultId == result.id
                edgeTarget == edge.to
                resultCandidates == result.candidates
                edgeSource == edge.from
                resultSource == result.sourceKey
                edgeRelation == edge.relation
                resultRelation == result.relation
                edgeProvenance == edge.provenance
                resultProvenance == result.provenance
                resultResolution == result.resolution
                resultExplanationEvidence == result.explanationEvidence
                resultSourceEvidence == result.sourceEvidence
            IN /\ resultId = edgeId
               /\ resultResolution = "resolved"
               /\ resultCandidates = {edgeTarget}
               /\ resultSource = edgeSource
               /\ resultRelation = edgeRelation
               /\ resultProvenance = edgeProvenance
               /\ resultExplanationEvidence = resultSourceEvidence

NoPartialOrStalePublication ==
    /\ (phase = "published" => ClaimIndexesMatchReferences)
    /\ (phase # "published" =>
          /\ visibleEdges = {}
          /\ visibleRefs = {}
          /\ forwardIndex = {}
          /\ reverseIndex = {}
          /\ visibleEligible = {}
          /\ visibleDefault = {})
    /\ (outcome = "success" <=> phase = "published")
    /\ (outcome = "incomplete" =>
          \/ /\ Scenario = "failure"
             /\ attempt = 2
             /\ phase = "rejected"
             /\ stagedEdges = {EdgeFor(SafeRef)}
             /\ \E result \in stagedRefs :
                   /\ result.id = "partial-target"
                   /\ result.resolution = "unverified"
                   /\ TargetB \in result.candidates
                   /\ result.targetScopeOutcomes[TargetB] = "partial"
             /\ priorBoundaryObserved
          \/ /\ Scenario \in ScopeOutcomeScenarios
             /\ attempt = 1
             /\ phase = "rejected"
             /\ stagedEdges = {}
             /\ IncompleteScopeObserved
             /\ ~priorBoundaryObserved)
    /\ (attempt \in {2, 3} => priorBoundaryObserved)

PublicationUsesCompleteEligibleEndpoints ==
    /\ (phase = "published" => visibleRefs = ReferenceResultsForAttempt(attempt))
    /\ \A edge \in visibleEdges :
        LET result == ReferenceResultSource(edge)
        IN /\ edge.from \in visibleEligible
           /\ edge.to \in visibleEligible
           /\ result.sourceScopeOutcome = "complete"
           /\ \A resource \in result.candidates :
                 result.targetScopeOutcomes[resource] = "complete"

NoIncompleteScopePublication ==
    phase = "published" =>
        \A result \in visibleRefs :
            /\ result.sourceScopeOutcome = "complete"
            /\ (result.scopeMetadata = "missing"
                \/ /\ result.targetScopeOutcome = "complete"
                   /\ \A resource \in result.candidates :
                         result.targetScopeOutcomes[resource] = "complete")

IncompleteScopeCannotPublish ==
    phase = "published" =>
        \A result \in visibleRefs : ~IncompleteScopeResult(result)

RecoveredPublicationIsFresh ==
    Scenario = "failure" /\ attempt = 3 /\ phase = "published" =>
        /\ visibleRefs = ReferenceResultsForAttempt(attempt)
        /\ \A result \in visibleRefs :
              /\ result.scopeAttempt = attempt
              /\ result.id # "partial-target"
        /\ visibleEdges = {EdgeFor(ForwardRef), EdgeFor(ReverseRef)}
        /\ outcome = "success"

ReachedHappy ==
    /\ Scenario = "happy"
    /\ ConsumerDecision(SourceA) = "claims-observed"
    /\ ConsumerDecision(TargetB) = "claims-observed"
    /\ attempt = 1
    /\ phase = "published"
    /\ outcome = "success"
    /\ visibleEdges = {EdgeFor(ForwardRef)}
    /\ Outgoing(SourceA) = {TargetB, TargetC}
    /\ Incoming(TargetB) = {SourceA}
    /\ Incoming(TargetC) = {SourceA}
    /\ Outgoing(TargetB) = {}
    /\ Outgoing(TargetC) = {}
    /\ Incoming(SourceA) = {}
    /\ forwardIndex = ForwardClaimProjection(visibleRefs)
    /\ reverseIndex = ReverseClaimProjection(visibleRefs)
    /\ <<SourceA, {TargetB}, "attached-to", "model", "forward">>
         \in forwardIndex
    /\ <<SourceA, {TargetB, TargetC}, "connects-to", "inferred-exact", "ambiguous">>
         \in forwardIndex
    /\ <<SourceA, {TargetB}, "depends-on", "model", "missing-scope">>
         \in forwardIndex
    /\ <<TargetB, SourceA, "attached-to", "model", "forward">>
         \in reverseIndex
    /\ <<TargetB, SourceA, "connects-to", "inferred-exact", "ambiguous">>
         \in reverseIndex
    /\ <<TargetC, SourceA, "connects-to", "inferred-exact", "ambiguous">>
         \in reverseIndex
    /\ <<TargetB, SourceA, "depends-on", "model", "missing-scope">>
         \in reverseIndex
    /\ forwardIndex # reverseIndex
    /\ priorBoundaryObserved
    /\ \E result \in visibleRefs :
          /\ result.id = "missing-scope"
          /\ result.candidates = {TargetB}
          /\ result.scopeMetadata = "missing"
          /\ result.resolution = "unverified"
          /\ result.explanationEvidence = result.sourceEvidence
    /\ \A edge \in visibleEdges : edge.referenceId # "missing-scope"
    /\ TargetC \in visibleEligible
    /\ TargetC \notin visibleDefault

ReachedFailure ==
    /\ Scenario = "failure"
    /\ attempt = 2
    /\ phase = "rejected"
    /\ outcome = "incomplete"
    /\ priorBoundaryObserved
    /\ stagedEdges = {EdgeFor(SafeRef)}
    /\ visibleEdges = {}
    /\ visibleRefs = {}
    /\ forwardIndex = {}
    /\ reverseIndex = {}
    /\ visibleEligible = {}
    /\ visibleDefault = {}
    /\ \E result \in stagedRefs :
          /\ result.id = "partial-target"
          /\ result.resolution = "unverified"
          /\ result.sourceScopeKey = AlternateScope
          /\ result.targetScopeKey = PrimaryScope
          /\ result.sourceScopeOutcome = "complete"
          /\ result.targetScopeOutcome = "partial"
          /\ TargetB \in result.candidates
          /\ result.targetScopeOutcomes[TargetB] = "partial"
          /\ TargetB \in ScopeMembers(PrimaryScope)
          /\ TargetB \in ScopeMembers(AlternateScope)
          /\ ScopeStatus(PrimaryScope, 2) = "partial"
          /\ ScopeStatus(AlternateScope, 2) = "complete"
          /\ result.explanation = "target scope is partial"
          /\ result.explanationEvidence = result.sourceEvidence

ReachedEdge ==
    /\ Scenario = "edge"
    /\ ConsumerDecision(SelfKey) = "claims-observed"
    /\ attempt = 1
    /\ phase = "published"
    /\ outcome = "success"
    /\ visibleEdges = {EdgeFor(SelfRef)}
    /\ Outgoing(SelfKey) = {SelfKey}
    /\ Incoming(SelfKey) = {SelfKey}
    /\ forwardIndex = ForwardClaimProjection(visibleRefs)
    /\ reverseIndex = ReverseClaimProjection(visibleRefs)
    /\ visibleEligible = {SelfKey}
    /\ visibleDefault = {SelfKey}

ReachedRecovery ==
    /\ Scenario = "failure"
    /\ attempt = 3
    /\ phase = "published"
    /\ outcome = "success"
    /\ priorBoundaryObserved
    /\ visibleEdges = {EdgeFor(ForwardRef), EdgeFor(ReverseRef)}
    /\ forwardIndex = ForwardClaimProjection(visibleRefs)
    /\ reverseIndex = ReverseClaimProjection(visibleRefs)
    /\ \A result \in visibleRefs : result.scopeAttempt = 3
    /\ \A edge \in visibleEdges : edge.referenceId \in {"forward", "reverse"}
    /\ \A result \in visibleRefs : result.id # "partial-target"
    /\ <<SourceA, {TargetB}, "attached-to", "model", "forward">> \in forwardIndex
    /\ <<TargetB, SourceA, "attached-to", "model", "forward">> \in reverseIndex
    /\ Outgoing(SourceA) = {TargetB, TargetC}
    /\ Outgoing(TargetB) = {SourceA}
    /\ Incoming(SourceA) = {TargetB}
    /\ Incoming(TargetB) = {SourceA}
    /\ Incoming(TargetC) = {SourceA}
    /\ <<SourceA, {TargetB, TargetC}, "connects-to", "inferred-exact", "ambiguous">>
         \in forwardIndex
    /\ <<TargetB, SourceA, "connects-to", "inferred-exact", "ambiguous">> \in reverseIndex
    /\ <<TargetC, SourceA, "connects-to", "inferred-exact", "ambiguous">> \in reverseIndex
    /\ <<SourceA, {TargetB}, "depends-on", "model", "missing-scope">> \in forwardIndex
    /\ <<TargetB, SourceA, "depends-on", "model", "missing-scope">> \in reverseIndex

ReachedInaccessibleScope ==
    /\ Scenario = "inaccessible"
    /\ attempt = 1
    /\ phase = "rejected"
    /\ outcome = "incomplete"
    /\ stagedEdges = {}
    /\ visibleEdges = {}
    /\ visibleRefs = {}
    /\ forwardIndex = {}
    /\ reverseIndex = {}
    /\ \E result \in stagedRefs :
          /\ result.id = "partial-target"
          /\ result.scopeMetadata = "present"
          /\ result.sourceScopeKey = AlternateScope
          /\ result.targetScopeKey = PrimaryScope
          /\ result.candidates = {TargetB}
          /\ result.sourceScopeOutcome = "complete"
          /\ result.targetScopeOutcome = "inaccessible"
          /\ result.targetScopeOutcomes[TargetB] = "inaccessible"
          /\ result.resolution = "unverified"

ReachedFailedScope ==
    /\ Scenario = "failed"
    /\ attempt = 1
    /\ phase = "rejected"
    /\ outcome = "incomplete"
    /\ stagedEdges = {}
    /\ visibleEdges = {}
    /\ visibleRefs = {}
    /\ forwardIndex = {}
    /\ reverseIndex = {}
    /\ \E result \in stagedRefs :
          /\ result.id = "partial-target"
          /\ result.scopeMetadata = "present"
          /\ result.sourceScopeKey = AlternateScope
          /\ result.targetScopeKey = PrimaryScope
          /\ result.candidates = {TargetB}
          /\ result.sourceScopeOutcome = "complete"
          /\ result.targetScopeOutcome = "failed"
          /\ result.targetScopeOutcomes[TargetB] = "failed"
          /\ result.resolution = "unverified"

ReachedUnsupportedScope ==
    /\ Scenario = "unsupported"
    /\ attempt = 1
    /\ phase = "rejected"
    /\ outcome = "incomplete"
    /\ stagedEdges = {}
    /\ visibleEdges = {}
    /\ visibleRefs = {}
    /\ forwardIndex = {}
    /\ reverseIndex = {}
    /\ \E result \in stagedRefs :
          /\ result.id = "partial-target"
          /\ result.scopeMetadata = "present"
          /\ result.sourceScopeKey = AlternateScope
          /\ result.targetScopeKey = PrimaryScope
          /\ result.candidates = {TargetB}
          /\ result.sourceScopeOutcome = "complete"
          /\ result.targetScopeOutcome = "unsupported"
          /\ result.targetScopeOutcomes[TargetB] = "unsupported"
          /\ result.resolution = "unverified"

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
NotReachedInaccessibleScope == ~ReachedInaccessibleScope
NotReachedFailedScope == ~ReachedFailedScope
NotReachedUnsupportedScope == ~ReachedUnsupportedScope
====
