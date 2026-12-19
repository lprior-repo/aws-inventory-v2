---- MODULE AssessmentAir03 ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery"}
Phases == {"ready", "accepted", "rejected", "recovered", "boundary"}
Any == "any"
InvalidService == "bad service"
Accounts == {"123456789012", "210987654321"}
Regions == {"us-east-1", "eu-west-1"}
Services == {"ec2", "s3"}
Lifecycles == {"active", "retired"}

Resource(id, account, region, service, lifecycle, serviceKnown, lifecycleKnown) ==
    [account |-> account, region |-> region, kind |-> "AWS::EC2::Instance",
     id |-> id, service |-> service, lifecycle |-> lifecycle,
     service_known |-> serviceKnown, lifecycle_known |-> lifecycleKnown]
KnownResource(id, account, region, service, lifecycle) ==
    Resource(id, account, region, service, lifecycle, TRUE, TRUE)
MatchResource == KnownResource("match", "123456789012", "us-east-1", "ec2", "active")
AccountMismatch == KnownResource("account", "210987654321", "us-east-1", "ec2", "active")
RegionMismatch == KnownResource("region", "123456789012", "eu-west-1", "ec2", "active")
ServiceMismatch == KnownResource("service", "123456789012", "us-east-1", "s3", "active")
LifecycleMismatch == KnownResource("lifecycle", "123456789012", "us-east-1", "ec2", "retired")
UnknownMetadata == Resource("unknown-metadata", "123456789012", "us-east-1", "ec2", "active", FALSE, FALSE)
Resources == {MatchResource, AccountMismatch, RegionMismatch, ServiceMismatch,
    LifecycleMismatch, UnknownMetadata}
ResourceMetadataUnknown(resource) ==
    ~resource.service_known \/ ~resource.lifecycle_known
UnknownMetadataResources == {resource \in Resources : ResourceMetadataUnknown(resource)}
Scope(resource, service) ==
    [parent |-> resource, service |-> service]
ScopeAliasMismatch == Scope(MatchResource, "s3")
UnknownParentScopeAliasMismatch == Scope(UnknownMetadata, "s3")
ParentServiceMismatchScope == Scope(ServiceMismatch, "ec2")
ScopeRowsWithAlias == {Scope(MatchResource, "ec2"),
    Scope(AccountMismatch, "ec2"), Scope(RegionMismatch, "ec2"),
    Scope(ServiceMismatch, "s3"), Scope(LifecycleMismatch, "ec2"),
    Scope(UnknownMetadata, "ec2"), ScopeAliasMismatch,
    UnknownParentScopeAliasMismatch, ParentServiceMismatchScope}
HappySelection == [account |-> "123456789012", region |-> "us-east-1",
                   service |-> "ec2", lifecycle |-> "active"]
EmptySelection == [account |-> Any, region |-> Any,
                   service |-> Any, lifecycle |-> Any]
BadSelection == [account |-> Any, region |-> Any,
                 service |-> InvalidService, lifecycle |-> Any]
SelectionType == [account : Accounts \cup {Any}, region : Regions \cup {Any},
                  service : Services \cup {Any, InvalidService},
                  lifecycle : Lifecycles \cup {Any}]
SelectionValid(s) ==
    (s.account = Any \/ s.account \in Accounts)
    /\ (s.region = Any \/ s.region \in Regions)
    /\ (s.service = Any \/ s.service \in Services)
    /\ (s.lifecycle = Any \/ s.lifecycle \in Lifecycles)
ResourceMatches(resource, s) ==
    (s.account = Any \/ resource.account = s.account)
    /\ (s.region = Any \/ resource.region = s.region)
    /\ (s.service = Any \/ ~resource.service_known \/ resource.service = s.service)
    /\ (s.lifecycle = Any \/ ~resource.lifecycle_known \/ resource.lifecycle = s.lifecycle)
ExpectedCoverage(s) == {resource \in Resources : ResourceMatches(resource, s)}
UnknownMetadataCoverage(s) ==
    {resource \in UnknownMetadataResources : ResourceMatches(resource, s)}
UnknownResources(s) == UnknownMetadataCoverage(s)
ScopeMatches(scope, s) ==
    (s.account = Any \/ scope.parent.account = s.account)
    /\ (s.region = Any \/ scope.parent.region = s.region)
    /\ (s.service = Any \/ scope.service = s.service)
    /\ (s.lifecycle = Any \/ ~scope.parent.lifecycle_known
        \/ scope.parent.lifecycle = s.lifecycle)
    /\ (scope.parent \in ExpectedCoverage(s))
UnknownScopes(s) == {scope \in ScopeRowsWithAlias : ScopeMatches(scope, s)
    /\ ~scope.parent.lifecycle_known}
ExpectedFindings(s) == {resource \in Resources : ResourceMatches(resource, s)}
ExpectedScopeOutcomes(s) == {scope \in ScopeRowsWithAlias : ScopeMatches(scope, s)}
ExpectedExplanations(s) == {scope \in ScopeRowsWithAlias : ScopeMatches(scope, s)}
ExpectedLinks(s) == {resource \in Resources : ResourceMatches(resource, s)}
PartialCoverage == [state |-> "partial", eligible_expected |-> 6,
    eligible_observed |-> 6, default_expected |-> 0, default_observed |-> 0,
    expected_scopes |-> 9,
    scope_outcomes |-> {"unobserved", "failed", "partial", "inaccessible", "unsupported"}]
NoPublication == [status |-> "none", selection |-> EmptySelection,
    resources |-> {}, coverage_rows |-> {}, findings |-> {}, scope_outcomes |-> {},
    explanations |-> {}, source_links |-> {}, denominator |-> PartialCoverage,
    unknown_resources |-> {}, unknown_scopes |-> {},
    filtered_green |-> FALSE, error |-> "none"]
Accepted(s) == [status |-> "ok", selection |-> s,
    resources |-> ExpectedCoverage(s), coverage_rows |-> ExpectedCoverage(s),
    findings |-> ExpectedFindings(s),     scope_outcomes |-> ExpectedScopeOutcomes(s),
    explanations |-> ExpectedExplanations(s), source_links |-> ExpectedLinks(s),
    denominator |-> PartialCoverage, unknown_resources |-> UnknownResources(s),
    unknown_scopes |-> UnknownScopes(s),
    filtered_green |-> FALSE, error |-> "none"]
Rejected == [status |-> "error", selection |-> BadSelection,
    resources |-> {}, coverage_rows |-> {}, findings |-> {}, scope_outcomes |-> {},
    explanations |-> {}, source_links |-> {}, denominator |-> PartialCoverage,
    unknown_resources |-> {}, unknown_scopes |-> {},
    filtered_green |-> FALSE, error |-> "InvalidService"]

VARIABLES phase, selection, publication, history
vars == <<phase, selection, publication, history>>
Init == phase = "ready" /\ selection = EmptySelection
    /\ publication = NoPublication /\ history = <<>>

AcceptValid == Scenario \in {"happy", "failure", "recovery"} /\ phase = "ready"
    /\ SelectionValid(HappySelection)
    /\ phase' = "accepted" /\ selection' = HappySelection
    /\ publication' = Accepted(HappySelection)
    /\ history' = Append(history, Accepted(HappySelection))
RejectInvalid == Scenario \in {"failure", "recovery"} /\ phase = "accepted"
    /\ ~SelectionValid(BadSelection)
    /\ phase' = "rejected" /\ selection' = BadSelection
    /\ publication' = Rejected /\ history' = Append(history, Rejected)
RecoverEmpty == Scenario \in {"failure", "recovery"} /\ phase = "rejected"
    /\ phase' = "recovered" /\ selection' = EmptySelection
    /\ publication' = Accepted(EmptySelection)
    /\ history' = Append(history, Accepted(EmptySelection))
AcceptEmpty == Scenario = "edge" /\ phase = "ready"
    /\ SelectionValid(EmptySelection)
    /\ phase' = "boundary" /\ selection' = EmptySelection
    /\ publication' = Accepted(EmptySelection)
    /\ history' = Append(history, Accepted(EmptySelection))
Terminal ==
    ((phase = "accepted") /\ (Scenario = "happy") /\ UNCHANGED vars)
    \/ ((phase = "rejected") /\ (Scenario \in {"failure", "recovery"}) /\ UNCHANGED vars)
    \/ ((phase = "recovered") /\ (Scenario \in {"failure", "recovery"}) /\ UNCHANGED vars)
    \/ ((phase = "boundary") /\ (Scenario = "edge") /\ UNCHANGED vars)
Next == AcceptValid \/ RejectInvalid \/ RecoverEmpty \/ AcceptEmpty \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK == Scenario \in Scenarios /\ phase \in Phases
    /\ selection \in SelectionType /\ Len(history) <= 3
    /\ publication.status \in {"none", "ok", "error"}
Safety == TypeOK
    /\ (publication.status = "none" => publication = NoPublication)
    /\ (publication.status = "ok" => SelectionValid(publication.selection))
    /\ (publication.status = "ok" => publication.resources = ExpectedCoverage(publication.selection))
    /\ (publication.status = "ok" => publication.coverage_rows = ExpectedCoverage(publication.selection))
    /\ (publication.status = "ok" => publication.findings = ExpectedFindings(publication.selection))
    /\ (publication.status = "ok" => publication.scope_outcomes = ExpectedScopeOutcomes(publication.selection))
    /\ (publication.status = "ok" => publication.explanations = ExpectedExplanations(publication.selection))
    /\ (publication.status = "ok" => publication.source_links = ExpectedLinks(publication.selection))
    /\ (publication.status = "ok" => publication.denominator = PartialCoverage)
    /\ (publication.status = "ok" => publication.unknown_resources = UnknownResources(publication.selection))
    /\ (publication.status = "ok" => publication.unknown_scopes = UnknownScopes(publication.selection))
    /\ (publication.status = "ok" => publication.resources = publication.coverage_rows)
    /\ (publication.status = "ok" => publication.findings \subseteq publication.resources)
    /\ (publication.status = "ok" => publication.source_links \subseteq publication.resources)
    /\ (publication.status = "ok" => publication.filtered_green = FALSE)
    /\ (publication.status = "error" => publication.filtered_green = FALSE)
    /\ (publication.status = "ok" => publication.resources \subseteq ExpectedCoverage(publication.selection))
    /\ (publication.status = "error" => publication.resources = {})
    /\ (publication.status = "error" => publication.error = "InvalidService")
    /\ (publication.status = "error" => publication.denominator = PartialCoverage)
    /\ publication.resources \subseteq Resources
    /\ publication.unknown_resources \subseteq Resources
    /\ publication.unknown_scopes \subseteq ScopeRowsWithAlias
    /\ publication.resources \subseteq Resources
    /\ publication.coverage_rows \subseteq Resources
    /\ publication.findings \subseteq Resources
    /\ publication.source_links \subseteq Resources
    /\ (phase = "rejected" => publication = Rejected)
    /\ (phase = "recovered" => publication = Accepted(EmptySelection))
    /\ (phase = "boundary" => publication = Accepted(EmptySelection))
    /\ ((phase = "rejected") => (history[1] = Accepted(HappySelection)))
    /\ ((phase = "rejected") => (history[2] = Rejected))
    /\ ((phase = "recovered") => (history[1] = Accepted(HappySelection)))
    /\ ((phase = "recovered") => (history[2] = Rejected))
    /\ ((phase = "recovered") => (history[3] = Accepted(EmptySelection)))
ExactFixture == publication.status # "ok"
    \/ publication.selection # HappySelection
    \/ publication.resources = {MatchResource, UnknownMetadata}
EveryDimensionSeparates == publication.status # "ok"
    \/ publication.selection # HappySelection
    \/ (AccountMismatch \notin publication.resources
        /\ RegionMismatch \notin publication.resources
        /\ ServiceMismatch \notin publication.resources
        /\ LifecycleMismatch \notin publication.resources)
MetadataUnknownCoverageIndependent == publication.status # "ok"
    \/ publication.selection # HappySelection
    \/ publication.unknown_resources = {UnknownMetadata}
EmptySelectionPreservesAllCoverage ==
    (publication.status # "ok" \/ publication.selection # EmptySelection
        \/ publication.resources = Resources)
    /\ ExpectedCoverage(EmptySelection) = Resources
InvalidSelectorRejectsWithoutPublication ==
    (phase # "rejected" \/ (publication = Rejected
        /\ Len(history) = 2
        /\ history[1] = Accepted(HappySelection)
        /\ history[2] = Rejected))
    /\ Rejected.resources = {}
UnknownServiceScopeSeparate == publication.status # "ok"
    \/ publication.selection.service # "ec2"
    \/ (UnknownParentScopeAliasMismatch \notin publication.scope_outcomes
        /\ ScopeAliasMismatch \notin publication.scope_outcomes
        /\ Scope(MatchResource, "ec2") \in publication.scope_outcomes
        /\ ParentServiceMismatchScope \notin publication.scope_outcomes)
UnknownMetadataScopeServiceAndClassification == publication.status # "ok"
    \/ publication.selection.service # "ec2"
    \/ (Scope(UnknownMetadata, "ec2") \in publication.scope_outcomes
        /\ Scope(UnknownMetadata, "ec2") \in publication.unknown_scopes
        /\ UnknownParentScopeAliasMismatch \notin publication.scope_outcomes)
ScopeParentClosure == \A scope \in publication.scope_outcomes :
    scope.parent \in publication.resources
ParentServiceMismatchExcluded == publication.status # "ok"
    \/ publication.selection.service # "ec2"
    \/ ParentServiceMismatchScope \notin publication.scope_outcomes
MismatchScopeExcluded == publication.status # "ok"
    \/ publication.selection.service # "ec2"
    \/ ScopeAliasMismatch \notin publication.scope_outcomes
MetadataUnknownIsRetained == publication.status # "ok"
    \/ publication.selection.service # "ec2"
    \/ UnknownMetadata \in publication.resources
NonemptyResources == publication.status # "ok"
    \/ publication.selection # HappySelection
    \/ publication.resources # {}
NonmatchingDimensionsExcluded == publication.status # "ok"
    \/ publication.selection # HappySelection
    \/ (AccountMismatch \notin publication.resources
        /\ RegionMismatch \notin publication.resources
        /\ ServiceMismatch \notin publication.resources
        /\ LifecycleMismatch \notin publication.resources)
MetadataUnknownStaysUnknown == publication.status # "ok"
    \/ publication.selection.service # "ec2"
    \/ UnknownMetadata \in publication.unknown_resources
ScopeParentMismatchEvidenceExcluded == publication.status # "ok"
    \/ publication.selection.service # "ec2"
    \/ (ParentServiceMismatchScope \notin publication.scope_outcomes
        /\ ScopeAliasMismatch \notin publication.scope_outcomes)
MetadataUnknownInvariant == publication.status # "ok"
    \/ publication.selection # HappySelection
    \/ (MetadataUnknownIsRetained /\ MetadataUnknownStaysUnknown)
HappyWitness == Scenario = "happy" /\ phase = "accepted"
    /\ publication = Accepted(HappySelection)
    /\ publication.resources = {MatchResource, UnknownMetadata}
FailureWitness == Scenario = "failure" /\ phase = "rejected"
    /\ publication = Rejected
    /\ history[1] = Accepted(HappySelection)
    /\ history[2] = Rejected
RecoveryWitness == Scenario = "recovery" /\ phase = "recovered"
    /\ publication = Accepted(EmptySelection)
    /\ publication.resources = Resources
    /\ history[2] = Rejected
BoundaryWitness == Scenario = "edge" /\ phase = "boundary"
    /\ publication = Accepted(EmptySelection)
    /\ publication.resources = Resources
    /\ publication.denominator = PartialCoverage
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedBoundary == ~BoundaryWitness
====
