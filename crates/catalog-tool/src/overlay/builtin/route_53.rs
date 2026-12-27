super::lowering::reviewed_service! {
    "route-53", "2026-11-15", "Automated Sol model review; no human approval";
    plans [part_0, part_1];
    deny {
        Content => [
            TestDNSAnswer,
        ],
        Mutating => [
            ActivateKeySigningKey, AssociateVPCWithHostedZone, ChangeCidrCollection,
            ChangeResourceRecordSets, ChangeTagsForResource, CreateCidrCollection,
            CreateHealthCheck, CreateHostedZone, CreateKeySigningKey, CreateQueryLoggingConfig,
            CreateResourceRecordSetProtections, CreateReusableDelegationSet, CreateTrafficPolicy,
            CreateTrafficPolicyInstance, CreateTrafficPolicyVersion,
            CreateVPCAssociationAuthorization, DeactivateKeySigningKey, DeleteCidrCollection,
            DeleteHealthCheck, DeleteHostedZone, DeleteKeySigningKey, DeleteQueryLoggingConfig,
            DeleteResourceRecordSetProtections, DeleteReusableDelegationSet, DeleteTrafficPolicy,
            DeleteTrafficPolicyInstance, DeleteVPCAssociationAuthorization, DisableHostedZoneDNSSEC,
            DisassociateVPCFromHostedZone, EnableHostedZoneDNSSEC, UpdateHealthCheck,
            UpdateHostedZoneComment, UpdateHostedZoneFeatures, UpdateTrafficPolicyComment,
            UpdateTrafficPolicyInstance,
        ],
        ReferenceData => [
            ListGeoLocations,
        ],
    }
    defer {
        "GetAccountLimit" => "Account quota metadata requires Type enumeration across five AccountLimitType values; no per-operation variant fanout or account-scoped aggregate identity is supported. A single fixed Type would omit other limits.",
        "GetChange" => "ChangeInfo is read-only status but required Id comes from mutating change responses, not an inventory enumerator. No account change-list operation exists; inventory must not manufacture changes to obtain IDs.",
        "GetHealthCheckCount" => "HealthCheckCount is an account aggregate, not health-check identity. Root output has no stable account member; runtime compiler rejects contextual identity templates. ListHealthChecks supplies actual resource inventory.",
        "GetHealthCheckLastFailureReason" => "HealthCheckObservations contain checker Region, IPAddress, and StatusReport but omit parent HealthCheckId. Need parent-scoped identity and eligibility filtering: documentation excludes calculated health checks. This is diagnostic observation data, not configuration discovery.",
        "GetHealthCheckSource" => "Requires a HealthCheckSourceId with no reviewed inventory producer or stable source identity.",
        "GetHealthCheckStatus" => "HealthCheckObservations omit HealthCheckId, so checker Region/IPAddress alone collide across checks. Need parent-input identity and diagnostic scheduling; documentation explicitly excludes high-query-rate production use.",
        "GetHostedZoneChangeBatch" => "Change batch IDs are returned by state-changing submissions; no read-only inventory root produces this identifier.",
        "GetHostedZoneCount" => "HostedZoneCount is an account aggregate without stable account identity in output. Runtime compiler rejects contextual identity templates; ListHostedZones supplies actual resources.",
        "GetHostedZoneLimit" => "Required HostedZoneId can bind ListHostedZones.Id, but Type requires both HostedZoneLimitType variants. Limit/Count output omits zone identity; need correlated Type fanout and parent-input identity rather than inventing a resource key from Count.",
        "GetReusableDelegationSetLimit" => "Required DelegationSetId can bind ListReusableDelegationSets.Id and Type is MAX_ZONES_BY_REUSABLE_DELEGATION_SET, but Limit/Count output omits delegation-set ID, requiring parent-input identity.",
        "GetTrafficPolicy" => "TrafficPolicy.Document is opaque JSON-encoded routing configuration, not a credential, but cannot be safely inspected or projected by this overlay. Keep deferred with ListTrafficPolicyVersions until generic safe-document policy and graph extraction are reviewed; do not parse arbitrary runtime JSON or silently drop Document.",
        "GetTrafficPolicyInstanceCount" => "TrafficPolicyInstanceCount is an account aggregate without stable account identity in output. Runtime compiler rejects contextual identity templates; this cannot stand in for enumerating policy instances.",
        "ListCidrBlocks" => "CidrBlockSummary.LocationName is optional in the model, and the model states no uniqueness for CidrBlock within a collection, so no total parent-scoped identity (CollectionId, CidrBlock, LocationName) is guaranteed.",
        "ListHealthCheckSources" => "The model supplies no stable health-check source identity or safe root enumeration.",
        "ListHealthChecksBySource" => "Requires HealthCheckSourceId, which no reviewed read-only inventory operation produces.",
        "ListHostedZoneChangeBatches" => "Requires HostedZoneId and yields change history without a reviewed inventory identity contract.",
        "ListHostedZonesByVPC" => "Required VPCId/VPCRegion need correlated cross-service VPC discovery and owner-aware external-zone identities. NextToken input/output pagination is reviewed, but same-service bind syntax cannot enumerate VPCs across regions. Documentation excludes associations through Route 53 Profiles; do not claim those edges.",
        "ListResourceRecordSetChanges" => "Requires HostedZoneId and yields change history without a reviewed stable change identity.",
        "ListResourceRecordSetProtections" => "HostedZoneId can bind ListHostedZones.Id and NextToken pagination is modeled, but RecordName/RecordType protections omit zone ID. Need parent-input identity and same-zone record relation; optional StartRecordName/StartRecordType must remain unset for complete discovery.",
        "ListResourceRecordSets" => "Requires StartRecordName/NextRecordName and StartRecordType/NextRecordType as required pairs, with StartRecordIdentifier/NextRecordIdentifier optional=true, gated by IsTruncated. Pagination capability alone is insufficient: items omit zone ID and SetIdentifier is optional, requiring parent-input identity and presence-aware keys. Raw TXT/SPF RDATA can contain arbitrary content; no output projection replicates adapter safe_record_values filtering.",
        "ListTagsForResource" => "ResourceTagSet has ResourceType/ResourceId/Tags, but complete coverage needs two correlated variants: ResourceType=hostedzone with zone ID and ResourceType=healthcheck with health-check ID. Schema cannot union bindings or normalize optional /hostedzone/ prefixes before TagResourceId. A single fixed variant silently omits the other resource family.",
        "ListTagsForResources" => "Read-only POST, not a mutation. Requires typed batches of at most ten ResourceIds, separately for hostedzone and healthcheck. Need correlated operation variants, ID prefix normalization, list materialization and a verified batch replacement runtime path; batch metadata alone must not enable incomplete mixed-type requests.",
        "ListTrafficPolicyVersions" => "Required Id can bind ListTrafficPolicies.Id. TrafficPolicyVersionMarker input/output is a string cursor gated by IsTruncated, not Version arithmetic; Id+Version is stable. TrafficPolicies items also contain opaque Document; need the same reviewed generic safe-document capability as GetTrafficPolicy before exposing or parsing its embedded JSON.",
        "ListVPCAssociationAuthorizations" => "HostedZoneId can bind ListHostedZones.Id and NextToken input/output pagination is reviewed, but VPCs items need parent-zone identity and correlated VPCRegion/VPCId. An authorization is permission for association, not evidence of an existing IN_VPC association.",
    }
}
