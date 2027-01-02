use super::super::member_tag_endpoint;
use super::{name, token};
use crate::overlay::{NameError, Paginator, Scope, ServiceOverlay};

type Parents = &'static [(&'static str, &'static str)];

#[derive(Clone, Copy)]
struct Protocol {
    input: &'static str,
    output: &'static str,
    fields: Option<(&'static str, &'static str)>,
    token: Option<(&'static str, &'static str)>,
}

const CAMEL: Protocol = Protocol {
    input: "resourceArn",
    output: "tags",
    fields: None,
    token: None,
};
const CAMEL_KEYED: Protocol = Protocol {
    fields: Some(("Key", "Value")),
    ..CAMEL
};
const RESOURCE_ARN: Protocol = Protocol {
    input: "ResourceARN",
    output: "Tags",
    fields: Some(("Key", "Value")),
    token: None,
};
const RESOURCE_ARN_PAGED: Protocol = Protocol {
    token: Some(("NextToken", "NextToken")),
    ..RESOURCE_ARN
};
const ARN_PAGED: Protocol = Protocol {
    input: "Arn",
    output: "Tags",
    ..RESOURCE_ARN_PAGED
};
const ARN_KEYED: Protocol = Protocol {
    input: "ResourceArn",
    ..RESOURCE_ARN
};
const WAFV2: Protocol = Protocol {
    output: "TagInfoForResource.TagList",
    token: Some(("NextMarker", "NextMarker")),
    ..RESOURCE_ARN
};

const TAGS: &[(&str, Protocol, Parents)] = &[
    (
        "timestream-influxdb",
        CAMEL,
        &[
            ("ListDbBackups", "arn"),
            ("ListDbClusters", "arn"),
            ("ListDbInstances", "arn"),
            ("ListDbParameterGroups", "arn"),
        ],
    ),
    ("verifiedpermissions", CAMEL, &[("ListPolicyStores", "arn")]),
    (
        "wisdom",
        CAMEL,
        &[
            ("ListAssistants", "assistantArn"),
            ("ListKnowledgeBases", "knowledgeBaseArn"),
            ("ListAssistantAssociations", "assistantAssociationArn"),
        ],
    ),
    ("workspaces-thin-client", CAMEL, &[("ListDevices", "arn")]),
    (
        "vpc-lattice",
        CAMEL,
        &[
            ("ListServices", "arn"),
            ("ListServiceNetworks", "arn"),
            ("ListResourceConfigurations", "arn"),
            ("ListResourceGateways", "arn"),
            ("ListTargetGroups", "arn"),
            ("ListListeners", "arn"),
            ("ListServiceNetworkResourceAssociations", "arn"),
            ("ListServiceNetworkServiceAssociations", "arn"),
            ("ListServiceNetworkVpcAssociations", "arn"),
        ],
    ),
    (
        "workspaces-web",
        CAMEL_KEYED,
        &[
            ("ListPortals", "portalArn"),
            ("ListBrowserSettings", "browserSettingsArn"),
            ("ListDataProtectionSettings", "dataProtectionSettingsArn"),
            ("ListIpAccessSettings", "ipAccessSettingsArn"),
            ("ListNetworkSettings", "networkSettingsArn"),
            ("ListSessionLoggers", "sessionLoggerArn"),
            ("ListTrustStores", "trustStoreArn"),
            (
                "ListUserAccessLoggingSettings",
                "userAccessLoggingSettingsArn",
            ),
            ("ListUserSettings", "userSettingsArn"),
        ],
    ),
    (
        "timestream-write",
        RESOURCE_ARN,
        &[("ListDatabases", "Arn"), ("ListTables", "Arn")],
    ),
    (
        "translate",
        ARN_KEYED,
        &[("ListParallelData", "Arn"), ("ListTerminologies", "Arn")],
    ),
    (
        "timestream-query",
        RESOURCE_ARN_PAGED,
        &[("ListScheduledQueries", "Arn")],
    ),
    (
        "xray",
        RESOURCE_ARN_PAGED,
        &[
            ("GetGroups", "GroupARN"),
            ("GetSamplingRules", "SamplingRule.RuleARN"),
        ],
    ),
    (
        "transfer",
        ARN_PAGED,
        &[
            ("ListServers", "Arn"),
            ("ListAgreements", "Arn"),
            ("ListCertificates", "Arn"),
            ("ListConnectors", "Arn"),
            ("ListProfiles", "Arn"),
            ("ListUsers", "Arn"),
            ("ListWebApps", "Arn"),
            ("ListWorkflows", "Arn"),
        ],
    ),
    (
        "wafv2",
        WAFV2,
        &[
            ("ListWebACLs", "ARN"),
            ("ListIPSets", "ARN"),
            ("ListRegexPatternSets", "ARN"),
            ("ListRuleGroups", "ARN"),
        ],
    ),
    (
        "wellarchitected",
        Protocol {
            input: "WorkloadArn",
            output: "Tags",
            fields: None,
            token: None,
        },
        &[("ListWorkloads", "WorkloadArn")],
    ),
];

pub(super) fn apply(mut services: Vec<ServiceOverlay>) -> Result<Vec<ServiceOverlay>, NameError> {
    for service in &mut services {
        for (key, spec, parents) in TAGS {
            if *key == service.service {
                add_tag_plan(service, key, spec, parents)?;
            }
        }
    }
    Ok(services)
}

fn add_tag_plan(
    service: &mut ServiceOverlay,
    key: &str,
    spec: &Protocol,
    parents: &[(&str, &str)],
) -> Result<(), NameError> {
    let endpoint = member_tag_endpoint(spec.input, spec.output, &spec.fields, parents)?;
    let paginator = match spec.token {
        Some((input, output)) => token(input, output)?,
        None => Paginator::None,
    };
    let mut plan = endpoint.operation(Scope::Region, paginator)?;
    if matches!(key, "timestream-write" | "timestream-query") {
        plan.routing = super::endpoint_plans::timestream_route()?;
    }
    if key == "wafv2" {
        plan.branches = super::endpoint_plans::branches(false)?;
    }
    service
        .operations
        .insert(name("ListTagsForResource")?, plan);
    Ok(())
}
