---- MODULE AssessmentAiv07 ----
EXTENDS FiniteSets

CONSTANT Scenario
VARIABLES phase, coverage, outputResources, outputLinks, typedLinks,
    attachmentCoverage, published, everPublished
vars == <<phase, coverage, outputResources, outputLinks, typedLinks,
    attachmentCoverage, published, everPublished>>

Scenarios == {"all", "happy", "unresolved", "failure", "ambiguous",
    "boundary", "replay", "cross-scope", "collision", "dependency"}
ComputeKinds == {"AWS::EC2::Instance", "AWS::EC2::Volume"}
ComputeKind(kind) == kind \in ComputeKinds

Instance == [account |-> "123456789012", region |-> "us-east-1",
    kind |-> "AWS::EC2::Instance", id |-> "i-1"]
Volume == [account |-> "123456789012", region |-> "us-east-1",
    kind |-> "AWS::EC2::Volume", id |-> "vol-1"]
VolumeOther == [account |-> "123456789012", region |-> "us-east-1",
    kind |-> "AWS::EC2::Volume", id |-> "vol-2"]
Isolated == [account |-> "123456789012", region |-> "us-east-1",
    kind |-> "AWS::EC2::Instance", id |-> "i-isolated"]
Subnet == [account |-> "123456789012", region |-> "us-east-1",
    kind |-> "AWS::EC2::Subnet", id |-> "subnet-1"]
RegionCollision == [account |-> "123456789012", region |-> "us-west-2",
    kind |-> "AWS::EC2::Volume", id |-> "vol-shared"]
AccountCollision == [account |-> "210987654321", region |-> "us-east-1",
    kind |-> "AWS::EC2::Volume", id |-> "vol-shared"]

Attachment == [source |-> Instance, relation |-> "attached-to", status |-> "Verified",
    target |-> Volume, provenance |-> "ReviewedRule",
    evidence |-> {"attachment-proof", "snapshot-proof"}]
Dependency == [source |-> Instance, relation |-> "depends-on", status |-> "Verified",
    target |-> Volume, provenance |-> "ReviewedRule", evidence |-> {"dependency-proof"}]
Unresolved == [source |-> Instance, relation |-> "attached-to", status |-> "Unresolved",
    target |-> [account |-> "123456789012", region |-> "us-east-1",
        kind |-> "AWS::EC2::Volume", id |-> "vol-missing"],
    provenance |-> "Model", evidence |-> {"unresolved-proof"}]
UnresolvedSubnet == [source |-> Instance, relation |-> "attached-to", status |-> "Unresolved",
    target |-> [account |-> "123456789012", region |-> "us-east-1",
        kind |-> "AWS::EC2::Subnet", id |-> "subnet-missing"],
    candidateKinds |-> {"AWS::EC2::Subnet", "AWS::EC2::Volume"},
    provenance |-> "Model", evidence |-> {"subnet-proof"}]
Ambiguous == [source |-> Instance, relation |-> "attached-to", status |-> "Ambiguous",
    target |-> Volume, candidates |-> {Volume, VolumeOther},
    provenance |-> "Model", evidence |-> {"ambiguous-proof"}]
CrossRegion == [source |-> Instance, relation |-> "attached-to", status |-> "Unverified",
    target |-> RegionCollision, provenance |-> "ReviewedRule",
    evidence |-> {"region-collision-proof"}]
CrossAccount == [source |-> Instance, relation |-> "attached-to", status |-> "Unverified",
    target |-> AccountCollision, provenance |-> "ReviewedRule",
    evidence |-> {"account-collision-proof"}]
UnknownReference == [source |-> Instance, relation |-> "references", status |-> "Unresolved",
    target |-> Volume, provenance |-> "Model", evidence |-> {"unsupported-relation"}]

InputResources == {Instance, Volume, VolumeOther, Isolated, Subnet}
InputLinks == {Attachment, Dependency, Unresolved, UnresolvedSubnet, Ambiguous,
    CrossRegion, CrossAccount, UnknownReference}
CanonicalAttachmentPlan ==
    [sourceKind |-> "AWS::EC2::Instance",
        relation |-> "attached-to",
        targetKind |-> "AWS::EC2::Volume",
        source |-> "SelectedOutput",
        sourcePathMode |-> "Fields",
        sourcePath |-> <<"BlockDeviceMappings", "Ebs", "VolumeId">>,
        targetMode |-> "SelectedFields",
        targetPath |-> <<"VolumeId">>,
        scope |-> "AccountRegion"]
RelationPlans == {CanonicalAttachmentPlan}
ScenarioResources ==
    IF Scenario = "happy" THEN {Instance, Volume}
    ELSE IF Scenario = "unresolved" THEN {Instance}
    ELSE IF Scenario = "failure" THEN {Instance, Volume}
    ELSE IF Scenario = "ambiguous" THEN {Instance, Volume, VolumeOther}
    ELSE IF Scenario = "boundary" THEN {Isolated}
    ELSE IF Scenario = "replay" THEN {Instance, Volume}
    ELSE IF Scenario = "cross-scope" THEN {Instance, RegionCollision, AccountCollision}
    ELSE IF Scenario = "collision" THEN {Instance, RegionCollision, AccountCollision}
    ELSE IF Scenario = "dependency" THEN {Instance, Volume}
    ELSE InputResources
ScenarioLinks ==
    IF Scenario = "happy" THEN {Attachment}
    ELSE IF Scenario = "unresolved" THEN {Unresolved}
    ELSE IF Scenario = "failure" THEN {Attachment}
    ELSE IF Scenario = "ambiguous" THEN {Ambiguous}
    ELSE IF Scenario = "boundary" THEN {}
    ELSE IF Scenario = "replay" THEN {Attachment, Unresolved}
    ELSE IF Scenario = "cross-scope" THEN {CrossRegion, CrossAccount}
    ELSE IF Scenario = "collision" THEN {CrossRegion, CrossAccount}
    ELSE IF Scenario = "dependency" THEN {Dependency}
    ELSE InputLinks

SameScope(left, right) == left.account = right.account /\ left.region = right.region
SameEndpoint(left, right) == SameScope(left, right)
    /\ left.kind = right.kind /\ left.id = right.id
AttachmentKinds(link) ==
    link.source.kind = "AWS::EC2::Instance" /\ link.target.kind = "AWS::EC2::Volume"
CandidateKinds(link) ==
    IF "candidateKinds" \in DOMAIN link THEN link.candidateKinds
    ELSE IF link.status = "Ambiguous"
        THEN {candidate.kind : candidate \in link.candidates}
        ELSE {link.target.kind}
CandidateEndpoints(link) ==
    IF link.status = "Ambiguous" THEN link.candidates ELSE {link.target}
PlanMatches(link, targetKind, plan) ==
    /\ plan.sourceKind = link.source.kind
    /\ plan.relation = link.relation
    /\ plan.targetKind = targetKind
    /\ plan.source = "SelectedOutput"
    /\ plan.sourcePathMode = "Fields"
    /\ plan.sourcePath = <<"BlockDeviceMappings", "Ebs", "VolumeId">>
    /\ plan.targetMode = "SelectedFields"
    /\ plan.targetPath = <<"VolumeId">>
    /\ plan.scope = "AccountRegion"
CatalogAdmits(link) ==
    \E targetKind \in CandidateKinds(link) :
        \E plan \in RelationPlans : PlanMatches(link, targetKind, plan)
ScopeAdmits(link) ==
    \E target \in CandidateEndpoints(link), plan \in RelationPlans :
        /\ PlanMatches(link, target.kind, plan)
        /\ (plan.scope = "AccountRegion" => SameScope(link.source, target))
IsComputeLink(link) ==
    /\ link.source \in ScenarioResources
    /\ ComputeKind(link.source.kind)
    /\ link.relation \in {"attached-to", "depends-on"}
    /\ \E kind \in CandidateKinds(link) : ComputeKind(kind)
DependencyProjection(links) ==
    IF Dependency \in links
        THEN IF ~CatalogAdmits(Dependency)
            THEN {[Dependency EXCEPT !.status = "Unconfigured"]}
            ELSE {Dependency}
        ELSE {}
LinkProjection(links) ==
    {link \in links : IsComputeLink(link) /\ link # Dependency}
        \cup DependencyProjection(links)
Typed(link) ==
    /\ link.status = "Verified"
    /\ link.relation = "attached-to"
    /\ AttachmentKinds(link)
    /\ CatalogAdmits(link)
    /\ ScopeAdmits(link)
TypedProjection(links) == {link \in links : Typed(link)}
ComputeProjection(resources) == {resource \in resources : ComputeKind(resource.kind)}

ExpectedResources ==
    IF Scenario = "replay" /\ phase \in {"replaced", "done"} THEN {Instance}
    ELSE IF phase = "rejected" THEN {}
    ELSE ComputeProjection(ScenarioResources)
ExpectedLinks ==
    IF Scenario = "replay" /\ phase = "published" THEN {Attachment}
    ELSE IF Scenario = "replay" /\ phase \in {"replaced", "done"} THEN {Unresolved}
    ELSE IF phase = "rejected" THEN {}
    ELSE LinkProjection(ScenarioLinks)
ExpectedTypedLinks == TypedProjection(ExpectedLinks)
ExpectedCoverage ==
    IF phase = "rejected" THEN "Failed"
    ELSE IF Scenario \in {"unresolved", "ambiguous", "boundary", "cross-scope", "collision", "all"}
        \/ (Scenario = "replay" /\ phase \in {"replaced", "done"})
        THEN "Partial" ELSE "Complete"
ExpectedAttachmentCoverage ==
    IF {link \in ExpectedLinks : link.relation = "attached-to"} = {}
        THEN "Unobserved" ELSE "Partial"

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ coverage = "Complete"
    /\ outputResources = {}
    /\ outputLinks = {}
    /\ typedLinks = {}
    /\ attachmentCoverage = "NoProjection"
    /\ published = FALSE
    /\ everPublished = FALSE
Publish ==
    /\ phase = "ready"
    /\ phase' = "published"
    /\ coverage' = IF Scenario \in {"unresolved", "ambiguous", "boundary", "cross-scope", "collision", "all"}
        THEN "Partial" ELSE "Complete"
    /\ outputResources' = ComputeProjection(ScenarioResources)
    /\ outputLinks' = LinkProjection(IF Scenario = "replay" THEN {Attachment} ELSE ScenarioLinks)
    /\ typedLinks' = TypedProjection(outputLinks')
    /\ attachmentCoverage' = IF \E link \in outputLinks' : link.relation = "attached-to"
        THEN "Partial" ELSE "Unobserved"
    /\ published' = TRUE
    /\ everPublished' = TRUE
ReplaceWithUnresolved ==
    /\ Scenario = "replay"
    /\ phase = "published"
    /\ Attachment \in outputLinks
    /\ phase' = "replaced"
    /\ coverage' = "Partial"
    /\ outputResources' = {Instance}
    /\ outputLinks' = {Unresolved}
    /\ typedLinks' = {}
    /\ attachmentCoverage' = "Partial"
    /\ published' = TRUE
    /\ UNCHANGED everPublished
RejectAfterSuccess ==
    /\ Scenario = "failure"
    /\ phase = "published"
    /\ phase' = "rejected"
    /\ coverage' = "Failed"
    /\ outputResources' = {}
    /\ outputLinks' = {}
    /\ typedLinks' = {}
    /\ attachmentCoverage' = "NoProjection"
    /\ published' = FALSE
    /\ UNCHANGED everPublished
Finish ==
    /\ Scenario \in {"happy", "unresolved", "ambiguous", "boundary", "replay", "cross-scope", "collision", "dependency", "all"}
    /\ (IF Scenario = "replay" THEN phase = "replaced" ELSE phase = "published")
    /\ phase' = "done"
    /\ UNCHANGED <<coverage, outputResources, outputLinks, typedLinks,
        attachmentCoverage, published, everPublished>>
Stutter == phase \in {"done", "rejected"} /\ UNCHANGED vars
Next == Publish \/ ReplaceWithUnresolved \/ RejectAfterSuccess \/ Finish \/ Stutter
Spec == Init /\ [][Next]_vars
WitnessSpec == Spec /\ WF_vars(Publish) /\ WF_vars(ReplaceWithUnresolved)
    /\ WF_vars(RejectAfterSuccess) /\ WF_vars(Finish)

TypeOK ==
    /\ phase \in {"ready", "published", "replaced", "done", "rejected"}
    /\ coverage \in {"Complete", "Partial", "Failed"}
    /\ outputResources \subseteq ScenarioResources
    /\ outputLinks \subseteq LinkProjection(ScenarioLinks)
    /\ typedLinks \subseteq outputLinks
    /\ attachmentCoverage \in {"NoProjection", "Unobserved", "Partial"}
    /\ published \in BOOLEAN
    /\ everPublished \in BOOLEAN
CanonicalPlanWellFormed ==
    /\ CanonicalAttachmentPlan.sourceKind = "AWS::EC2::Instance"
    /\ CanonicalAttachmentPlan.relation = "attached-to"
    /\ CanonicalAttachmentPlan.targetKind = "AWS::EC2::Volume"
    /\ CanonicalAttachmentPlan.source = "SelectedOutput"
    /\ CanonicalAttachmentPlan.sourcePathMode = "Fields"
    /\ CanonicalAttachmentPlan.sourcePath = <<"BlockDeviceMappings", "Ebs", "VolumeId">>
    /\ CanonicalAttachmentPlan.targetMode = "SelectedFields"
    /\ CanonicalAttachmentPlan.targetPath = <<"VolumeId">>
    /\ CanonicalAttachmentPlan.scope = "AccountRegion"
InputWellFormed ==
    /\ CanonicalPlanWellFormed
    /\ \A link \in InputLinks : link.source \in InputResources
    /\ \A link \in InputLinks : link.relation \in {"attached-to", "depends-on", "references"}
    /\ \A link \in InputLinks : link.status \in {"Verified", "Unverified", "Unresolved", "Ambiguous"}
    /\ Attachment.source.kind = "AWS::EC2::Instance"
    /\ Attachment.target.kind = "AWS::EC2::Volume"
    /\ SameEndpoint(Attachment.target, Volume)
    /\ SameScope(Attachment.source, Attachment.target)
    /\ CatalogAdmits(Attachment)
    /\ ScopeAdmits(Attachment)
    /\ CrossRegion.source.region # CrossRegion.target.region
    /\ CrossAccount.source.account # CrossAccount.target.account
    /\ CrossRegion.status = "Unverified" /\ CrossAccount.status = "Unverified"
    /\ CatalogAdmits(CrossRegion) /\ CatalogAdmits(CrossAccount)
    /\ ~ScopeAdmits(CrossRegion) /\ ~ScopeAdmits(CrossAccount)
    /\ Dependency.relation = "depends-on"
    /\ Dependency.status = "Verified"
    /\ ~CatalogAdmits(Dependency)
    /\ "attachment-proof" \in Attachment.evidence
    /\ "snapshot-proof" \in Attachment.evidence
    /\ Attachment.provenance = "ReviewedRule"
    /\ Dependency.provenance = "ReviewedRule"
LocalStaleAbsent ==
    /\ Attachment \notin outputLinks
    /\ Volume \notin outputResources
UnknownDependencyInvariant ==
    \A link \in outputLinks : link.status = "Unconfigured" => link.relation = "depends-on"
Safety ==
    /\ (published => outputResources = ExpectedResources)
    /\ (published => outputLinks = ExpectedLinks)
    /\ (published => typedLinks = ExpectedTypedLinks)
    /\ (published => coverage = ExpectedCoverage)
    /\ (published => attachmentCoverage = ExpectedAttachmentCoverage)
    /\ \A resource \in outputResources : ComputeKind(resource.kind)
    /\ \A link \in typedLinks : Typed(link)
    /\ \A link \in outputLinks : IsComputeLink(link)
    /\ UnknownDependencyInvariant
    /\ (phase = "replaced" =>
        /\ everPublished /\ published /\ outputResources = {Instance}
        /\ outputLinks = {Unresolved} /\ typedLinks = {}
        /\ LocalStaleAbsent)
    /\ (phase = "rejected" =>
        /\ everPublished /\ ~published /\ outputResources = {}
        /\ outputLinks = {} /\ typedLinks = {})
NoPublicationNoOutput ==
    ~published => outputResources = {} /\ outputLinks = {} /\ typedLinks = {}

ReachedHappy == Scenario = "happy" /\ published /\ outputLinks = {Attachment}
    /\ typedLinks = {Attachment}
    /\ CatalogAdmits(Attachment) /\ ScopeAdmits(Attachment)
ReachedUnresolved == Scenario = "unresolved" /\ published
    /\ outputLinks = {Unresolved} /\ typedLinks = {}
    /\ CatalogAdmits(Unresolved) /\ ScopeAdmits(Unresolved)
ReachedFailure == Scenario = "failure" /\ phase = "rejected" /\ ~published
    /\ CatalogAdmits(Attachment) /\ ScopeAdmits(Attachment)
ReachedAmbiguous == Scenario = "ambiguous" /\ published
    /\ outputLinks = {Ambiguous} /\ typedLinks = {}
    /\ CatalogAdmits(Ambiguous) /\ ScopeAdmits(Ambiguous)
ReachedBoundary == Scenario = "boundary" /\ published
    /\ outputResources = {Isolated} /\ outputLinks = {}
    /\ attachmentCoverage = "Unobserved"
ReachedReplay == Scenario = "replay" /\ phase \in {"replaced", "done"}
    /\ published /\ outputLinks = {Unresolved} /\ typedLinks = {}
    /\ LocalStaleAbsent /\ CatalogAdmits(Unresolved) /\ ScopeAdmits(Unresolved)
ReachedCrossScope == Scenario = "cross-scope" /\ published
    /\ outputLinks = {CrossRegion, CrossAccount} /\ typedLinks = {}
    /\ CatalogAdmits(CrossRegion) /\ CatalogAdmits(CrossAccount)
    /\ ~ScopeAdmits(CrossRegion) /\ ~ScopeAdmits(CrossAccount)
ReachedCollision == Scenario = "collision" /\ published
    /\ RegionCollision \in outputResources /\ AccountCollision \in outputResources
    /\ RegionCollision.id = AccountCollision.id
    /\ outputLinks = {CrossRegion, CrossAccount}
    /\ CatalogAdmits(CrossRegion) /\ CatalogAdmits(CrossAccount)
    /\ ~ScopeAdmits(CrossRegion) /\ ~ScopeAdmits(CrossAccount)
ReachedDependency == Scenario = "dependency" /\ published
    /\ outputLinks = {[Dependency EXCEPT !.status = "Unconfigured"]} /\ typedLinks = {}
    /\ Dependency.status = "Verified" /\ ~CatalogAdmits(Dependency)
NotReachedHappy == ~ReachedHappy
NotReachedUnresolved == ~ReachedUnresolved
NotReachedFailure == ~ReachedFailure
NotReachedAmbiguous == ~ReachedAmbiguous
NotReachedBoundary == ~ReachedBoundary
NotReachedReplay == ~ReachedReplay
NotReachedCrossScope == ~ReachedCrossScope
NotReachedCollision == ~ReachedCollision
NotReachedDependency == ~ReachedDependency
NoStaleAttachmentInvariant == phase = "replaced" => LocalStaleAbsent
NoCrossScopeTypedAttachment ==
    \A link \in typedLinks : link.relation = "attached-to" => ScopeAdmits(link)
NoUnresolvedTypedAttachment ==
    \A link \in typedLinks : link.status = "Verified"
        /\ CatalogAdmits(link) /\ ScopeAdmits(link)
NoAmbiguousTypedEdge ==
    \A link \in outputLinks : link.status = "Ambiguous" => link \notin typedLinks

====
