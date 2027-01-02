#[path = "tag_parents.rs"]
mod parents;
use super::super::{member_tag_endpoint, name, path};
use crate::overlay::{
    Binding, NameError, OperationOverlay, Paginator, RequestRouting, Scope, ServiceOverlay,
    TokenPair,
};

type Parent = (&'static str, &'static str);
struct Tags {
    service: &'static str,
    operation: &'static str,
    input: &'static str,
    output: &'static str,
    fields: Option<(&'static str, &'static str)>,
    token: Option<&'static str>,
    parents: &'static [Parent],
}

impl Tags {
    const fn resource(service: &'static str, parents: &'static [Parent]) -> Self {
        Self {
            service,
            operation: "ListTagsForResource",
            input: "ResourceArn",
            output: "Tags",
            fields: None,
            token: None,
            parents,
        }
    }

    const fn lower_camel(service: &'static str, parents: &'static [Parent]) -> Self {
        Self {
            input: "resourceArn",
            output: "tags",
            ..Self::resource(service, parents)
        }
    }

    const fn operation(mut self, operation: &'static str) -> Self {
        self.operation = operation;
        self
    }

    const fn fields(mut self, key: &'static str, value: &'static str) -> Self {
        self.fields = Some((key, value));
        self
    }

    const fn token(mut self, token: &'static str) -> Self {
        self.token = Some(token);
        self
    }

    const fn input(mut self, input: &'static str) -> Self {
        self.input = input;
        self
    }

    const fn output(mut self, output: &'static str) -> Self {
        self.output = output;
        self
    }
}

const TAGS: &[Tags] = &[
    Tags::resource("sagemaker", parents::SAGEMAKER)
        .operation("ListTags")
        .fields("Key", "Value")
        .token("NextToken"),
    Tags::resource(
        "s3-control",
        &[
            ("ListStorageLensGroups", "StorageLensGroupArn"),
            ("ListAccessGrantsInstances", "AccessGrantsInstanceArn"),
            ("ListAccessGrantsLocations", "AccessGrantsLocationArn"),
            ("ListAccessGrants", "AccessGrantArn"),
        ],
    )
    .fields("Key", "Value"),
    Tags::resource("route-53-domains", &[("ListDomains", "DomainName")])
        .operation("ListTagsForDomain")
        .input("DomainName")
        .output("TagList")
        .fields("Key", "Value"),
    Tags::resource(
        "route53-recovery-readiness",
        &[
            ("ListCells", "CellArn"),
            ("ListReadinessChecks", "ReadinessCheckArn"),
            ("ListRecoveryGroups", "RecoveryGroupArn"),
            ("ListResourceSets", "ResourceSetArn"),
        ],
    )
    .operation("ListTagsForResources"),
    Tags::lower_camel(
        "qconnect",
        &[
            ("ListAssistants", "assistantArn"),
            ("ListKnowledgeBases", "knowledgeBaseArn"),
            ("ListAssistantAssociations", "assistantAssociationArn"),
        ],
    ),
    Tags::resource(
        "quicksight",
        &[
            ("ListAnalyses", "Arn"),
            ("ListDashboards", "Arn"),
            ("ListDataSets", "Arn"),
            ("ListDataSources", "Arn"),
            ("ListFolders", "Arn"),
            ("ListThemes", "Arn"),
            ("ListVPCConnections", "Arn"),
        ],
    )
    .fields("Key", "Value"),
    Tags::lower_camel(
        "redshift-serverless",
        &[
            ("ListNamespaces", "namespaceArn"),
            ("ListWorkgroups", "workgroupArn"),
            ("ListSnapshots", "snapshotArn"),
        ],
    )
    .fields("key", "value"),
    Tags::lower_camel("repostspace", &[("ListSpaces", "arn")]),
    Tags::lower_camel(
        "resiliencehub",
        &[
            ("ListApps", "appArn"),
            ("ListResiliencyPolicies", "policyArn"),
            ("ListAppAssessments", "assessmentArn"),
        ],
    ),
    Tags::lower_camel(
        "resiliencehubv2",
        &[
            ("ListServices", "serviceArn"),
            ("ListPolicies", "policyArn"),
        ],
    ),
    Tags::resource(
        "resource-explorer-2",
        &[("ListViews", "$"), ("GetIndex", "Arn")],
    )
    .input("resourceArn"),
    Tags::resource("resource-groups", &[("ListGroups", "GroupArn")])
        .operation("GetTags")
        .input("Arn"),
    Tags::lower_camel(
        "rolesanywhere",
        &[
            ("ListCrls", "crlArn"),
            ("ListProfiles", "profileArn"),
            ("ListTrustAnchors", "trustAnchorArn"),
        ],
    )
    .fields("key", "value"),
    Tags::resource(
        "route53-recovery-control-config",
        &[
            ("ListClusters", "ClusterArn"),
            ("ListControlPanels", "ControlPanelArn"),
            ("ListRoutingControls", "RoutingControlArn"),
        ],
    ),
    Tags::resource("route53profiles", &[("ListProfiles", "Arn")]),
    Tags::resource(
        "route53resolver",
        &[
            ("ListResolverEndpoints", "Arn"),
            ("ListResolverRules", "Arn"),
            ("ListResolverQueryLogConfigs", "Arn"),
            ("ListFirewallDomainLists", "Arn"),
            ("ListFirewallRuleGroups", "Arn"),
            ("ListOutpostResolvers", "Arn"),
        ],
    )
    .fields("Key", "Value")
    .token("NextToken"),
    Tags::lower_camel(
        "s3tables",
        &[("ListTableBuckets", "arn"), ("ListTables", "tableARN")],
    ),
    Tags::lower_camel(
        "s3vectors",
        &[
            ("ListVectorBuckets", "vectorBucketArn"),
            ("ListIndexes", "indexArn"),
        ],
    ),
    Tags::resource(
        "sagemaker-geospatial",
        &[
            ("ListEarthObservationJobs", "Arn"),
            ("ListVectorEnrichmentJobs", "Arn"),
        ],
    ),
    Tags::lower_camel(
        "savingsplans",
        &[("DescribeSavingsPlans", "savingsPlanArn")],
    ),
    Tags::resource("scheduler", &[("ListScheduleGroups", "Arn")]).fields("Key", "Value"),
    Tags::resource(
        "schemas",
        &[
            ("ListDiscoverers", "DiscovererArn"),
            ("ListRegistries", "RegistryArn"),
            ("ListSchemas", "SchemaArn"),
        ],
    ),
    Tags::lower_camel("security-ir", &[("ListMemberships", "membershipArn")]),
    Tags::resource(
        "securityhub",
        &[
            ("DescribeHub", "HubArn"),
            ("DescribeActionTargets", "ActionTargetArn"),
            ("ListFindingAggregators", "FindingAggregatorArn"),
            ("ListConfigurationPolicies", "Arn"),
            ("ListAutomationRules", "RuleArn"),
            ("GetInsights", "InsightArn"),
        ],
    ),
    Tags::lower_camel("securitylake", &[("ListSubscribers", "subscriberArn")])
        .fields("key", "value"),
    Tags::lower_camel(
        "service-catalog-appregistry",
        &[("ListApplications", "arn"), ("ListAttributeGroups", "arn")],
    ),
    Tags::resource("servicediscovery", &[("ListServices", "Arn")])
        .input("ResourceARN")
        .fields("Key", "Value"),
    Tags::resource("sesv2", &[("ListTenants", "TenantArn")]).fields("Key", "Value"),
    Tags::resource(
        "shield",
        &[
            ("ListProtectionGroups", "ProtectionGroupArn"),
            ("ListProtections", "ProtectionArn"),
        ],
    )
    .input("ResourceARN")
    .fields("Key", "Value"),
    Tags::lower_camel("signer", &[("ListSigningProfiles", "arn")]),
    Tags::lower_camel(
        "snow-device-management",
        &[
            ("ListDevices", "managedDeviceArn"),
            ("ListTasks", "taskArn"),
        ],
    ),
    Tags::lower_camel(
        "socialmessaging",
        &[("ListLinkedWhatsAppBusinessAccounts", "arn")],
    )
    .fields("key", "value"),
    Tags::resource(
        "ssm-contacts",
        &[
            ("ListContacts", "ContactArn"),
            ("ListRotations", "RotationArn"),
        ],
    )
    .input("ResourceARN")
    .fields("Key", "Value"),
    Tags::lower_camel(
        "ssm-incidents",
        &[
            ("ListResponsePlans", "arn"),
            ("ListReplicationSets", "$"),
            ("ListIncidentRecords", "arn"),
        ],
    ),
    Tags::lower_camel(
        "ssm-sap",
        &[
            ("ListApplications", "Arn"),
            ("ListComponents", "Arn"),
            ("ListDatabases", "Arn"),
        ],
    ),
    Tags::resource(
        "storage-gateway",
        &[
            ("ListGateways", "GatewayARN"),
            ("ListFileShares", "FileShareARN"),
            ("ListFileSystemAssociations", "FileSystemAssociationARN"),
            ("ListTapePools", "PoolARN"),
            ("ListTapes", "TapeARN"),
            ("ListVolumes", "VolumeARN"),
            ("DescribeTapeArchives", "TapeARN"),
        ],
    )
    .input("ResourceARN")
    .fields("Key", "Value")
    .token("Marker"),
    Tags::lower_camel(
        "supplychain",
        &[
            ("ListDataLakeNamespaces", "arn"),
            ("ListDataLakeDatasets", "arn"),
        ],
    ),
    Tags::resource("synthetics", &[("ListGroups", "Arn")]),
];

pub(super) fn apply(mut service: ServiceOverlay) -> Result<ServiceOverlay, NameError> {
    for spec in TAGS.iter().filter(|spec| spec.service == service.service) {
        let operation = build_operation(spec)?;
        service.operations.insert(name(spec.operation)?, operation);
    }
    Ok(service)
}

fn build_operation(spec: &Tags) -> Result<OperationOverlay, NameError> {
    let endpoint = member_tag_endpoint(spec.input, spec.output, &spec.fields, spec.parents)?;
    let paginator = match spec.token {
        Some(field) => Paginator::Token(TokenPair {
            input: path(field)?,
            output: path(field)?,
            optional: false,
        }),
        None => Paginator::None,
    };
    let scope = tag_scope(spec.service);
    let mut operation = endpoint.operation(scope, paginator)?;
    if spec.service == "s3-control" {
        operation.bind.insert(path("AccountId")?, Binding::Account);
        operation.routing = RequestRouting::S3Control;
    }
    if let Some(region) = fixed_region(spec.service) {
        operation.routing = RequestRouting::FixedRegion {
            region: region.to_owned(),
        };
    }
    Ok(operation)
}

fn tag_scope(service: &str) -> Scope {
    match service {
        "route-53-domains"
        | "route53-recovery-readiness"
        | "route53-recovery-control-config"
        | "savingsplans"
        | "shield"
        | "synthetics" => Scope::Account,
        _ => Scope::Region,
    }
}

fn fixed_region(service: &str) -> Option<&'static str> {
    match service {
        "route-53-domains" => Some("us-east-1"),
        "route53-recovery-readiness" => Some("us-west-2"),
        _ => None,
    }
}
