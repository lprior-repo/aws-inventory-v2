---- MODULE ApplicationGrouping ----
EXTENDS FiniteSets

CONSTANTS Aws, Azure, Gcp, AppKey, AppValue, RawKey, ExtendedKey, ExtendedValue
CONSTANTS Providers, ResourceIds, TagValues

ASSUME Providers = {Aws, Azure, Gcp}
ASSUME ResourceIds = {"aws-one", "azure-one", "gcp-one"}
ScopeCoverageStates == {"unknown", "partial", "inaccessible", "unsupported", "failed", "unobserved", "complete"}
TagCoverageStates == {"unknown", "partial", "failed", "unobserved", "complete"}

VARIABLES phase, published, scopeCoverage, tagCoverage, tags, native, failures
vars == <<phase, published, scopeCoverage, tagCoverage, tags, native, failures>>

ProviderOf == [r \in ResourceIds |-> IF r = "aws-one" THEN Aws ELSE IF r = "azure-one" THEN Azure ELSE Gcp]
CanGroup(r) ==
    /\ scopeCoverage[ProviderOf[r]] = "complete"
    /\ tagCoverage[r] = "complete"
    /\ native[r] = {}
    /\ <<AppKey, AppValue>> \in tags[r]
    /\ <<ExtendedKey, ExtendedValue>> \notin native[r]

Init ==
    /\ phase = "ready"
    /\ published = {}
    /\ scopeCoverage = [p \in Providers |-> "unknown"]
    /\ tagCoverage = [r \in ResourceIds |-> "unknown"]
    /\ tags = [r \in ResourceIds |-> {}]
    /\ native = [r \in ResourceIds |-> {}]
    /\ failures = {}

ValidInput ==
    /\ phase = "ready"
    /\ scopeCoverage' = [scopeCoverage EXCEPT ![Aws] = "complete", ![Azure] = "complete", ![Gcp] = "complete"]
    /\ tagCoverage' = [r \in ResourceIds |-> "complete"]
    /\ tags' = [tags EXCEPT !["aws-one"] = {<<AppKey, AppValue>>}, !["azure-one"] = {<<AppKey, AppValue>>}, !["gcp-one"] = {<<AppKey, AppValue>>}]
    /\ native' = native
    /\ phase' = "projected"
    /\ published' = ResourceIds
    /\ UNCHANGED failures

AdverseInput ==
    /\ phase = "projected"
    /\ scopeCoverage = [p \in Providers |-> "complete"]
    /\ tagCoverage = [r \in ResourceIds |-> "complete"]
    /\ phase' = "rejected"
    /\ tagCoverage' = [tagCoverage EXCEPT !["gcp-one"] = "complete"]
    /\ tags' = [tags EXCEPT !["gcp-one"] = {<<AppKey, AppValue>>}]
    /\ native' = [native EXCEPT !["gcp-one"] = {<<RawKey, "unmapped">>}, !["azure-one"] = {<<ExtendedKey, ExtendedValue>>}]
    /\ failures' = failures \cup {"unknown-native-field"}
    /\ published' = ResourceIds \ {"gcp-one", "azure-one"}
    /\ UNCHANGED scopeCoverage

Recover ==
    /\ phase = "rejected"
    /\ phase' = "recovered"
    /\ tagCoverage' = [tagCoverage EXCEPT !["gcp-one"] = "complete"]
    /\ tags' = [tags EXCEPT !["gcp-one"] = {<<AppKey, AppValue>>}]
    /\ native' = [native EXCEPT !["gcp-one"] = {}, !["azure-one"] = {}]
    /\ published' = published \cup {"gcp-one", "azure-one"}
    /\ failures' = {}
    /\ UNCHANGED scopeCoverage

CaseMismatch ==
    /\ phase = "ready"
    /\ phase' = "edge"
    /\ scopeCoverage' = [scopeCoverage EXCEPT ![Aws] = "complete"]
    /\ tagCoverage' = [tagCoverage EXCEPT !["aws-one"] = "complete"]
    /\ tags' = [tags EXCEPT !["aws-one"] = {<<"application", AppValue>>}]
    /\ native' = native
    /\ published' = {}
    /\ UNCHANGED failures

Terminal ==
    /\ phase \in {"edge", "rejected", "recovered", "projected"}
    /\ UNCHANGED vars

Next == ValidInput \/ AdverseInput \/ Recover \/ CaseMismatch \/ Terminal
Spec == Init /\ [][Next]_vars

ScopeCoverageDomainsAreValid == scopeCoverage \in [Providers -> ScopeCoverageStates]
TagCoverageDomainsAreValid == tagCoverage \in [ResourceIds -> TagCoverageStates]
ApplicationTagKeyIsExact ==
    \A r \in published : <<AppKey, AppValue>> \in tags[r]

TypeOK ==
    /\ phase \in {"ready", "projected", "rejected", "recovered", "edge"}
    /\ published \subseteq ResourceIds
    /\ scopeCoverage \in [Providers -> ScopeCoverageStates]
    /\ tagCoverage \in [ResourceIds -> TagCoverageStates]
    /\ tags \in [ResourceIds -> SUBSET (TagValues \X TagValues)]
    /\ native \in [ResourceIds -> SUBSET (TagValues \X TagValues)]
    /\ failures \subseteq {"unknown-native-field"}

OnlyVerifiedExactEvidenceIsPublished ==
    \A r \in published : CanGroup(r)

NativeFieldsRetainedOnAdverse ==
    phase = "rejected" =>
        native["gcp-one"] = {<<RawKey, "unmapped">>}

AzureExtendedLocationWatchList ==
    phase = "rejected" =>
        /\ <<ExtendedKey, ExtendedValue>> \in native["azure-one"]
        /\ "azure-one" \notin published


AllProvidersGroupOnSuccess ==
    phase \in {"projected", "recovered"} => ResourceIds \subseteq published

WatchListedNativeFieldsAreNotPublished ==
    phase = "rejected" =>
        /\ tagCoverage["gcp-one"] = "complete"
        /\ "gcp-one" \notin published
        /\ native["gcp-one"] = {<<RawKey, "unmapped">>}
        /\ tagCoverage["azure-one"] = "complete"
        /\ "azure-one" \notin published
        /\ native["azure-one"] = {<<ExtendedKey, ExtendedValue>>}

RecoveryReprojectsFreshEvidence ==
    phase = "recovered" =>
        /\ tagCoverage["gcp-one"] = "complete"
        /\ "gcp-one" \in published
        /\ native["gcp-one"] = {}
        /\ failures = {}

RejectedOutputUsesFreshEvidence ==
    phase = "rejected" => published = ResourceIds \ {"gcp-one", "azure-one"}

CaseSensitiveApplicationKey ==
    phase = "edge" =>
        /\ tags["aws-one"] = {<<"application", AppValue>>}
        /\ "aws-one" \notin published

HappyWitness == phase = "projected"
FailureWitness == phase = "rejected"
EdgeWitness == phase = "edge"
RecoveryWitness == phase = "recovered"
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness
UnmappedRecoveryWitness == phase = "rejected" /\ native["gcp-one"] = {<<RawKey, "unmapped">>}
NotReachedUnmappedRecovery == ~UnmappedRecoveryWitness
AdverseRecoveryWitness == phase = "recovered" /\ failures = {} /\ "gcp-one" \in published
NotReachedAdverseRecovery == ~AdverseRecoveryWitness
====
