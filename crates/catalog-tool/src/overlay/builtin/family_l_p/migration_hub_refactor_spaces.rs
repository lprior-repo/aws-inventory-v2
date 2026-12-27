use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateApplication",
            "CreateEnvironment",
            "CreateRoute",
            "CreateService",
            "DeleteApplication",
            "DeleteEnvironment",
            "DeleteResourcePolicy",
            "DeleteRoute",
            "DeleteService",
            "PutResourcePolicy",
            "TagResource",
            "UntagResource",
            "UpdateRoute",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &["GetApplication", "ListRoutes"],
        "EnvironmentIdentifier, ApplicationIdentifier",
    ),
    Group::context(
        &["GetEnvironment", "ListEnvironmentVpcs"],
        "EnvironmentIdentifier",
    ),
    Group::context(&["GetResourcePolicy"], "Identifier"),
    Group::context(
        &["GetRoute"],
        "EnvironmentIdentifier, ApplicationIdentifier, RouteIdentifier",
    ),
    Group::context(
        &["GetService"],
        "EnvironmentIdentifier, ApplicationIdentifier, ServiceIdentifier",
    ),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListEnvironments",
        "EnvironmentSummaryList",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &[
            "Arn",
            "Name",
            "EnvironmentId",
            "NetworkFabricType",
            "OwnerAccountId",
            "TransitGatewayId",
            "State",
        ],
        Some("Tags"),
    ),
    Resource {
        bindings: &[("EnvironmentIdentifier", "ListEnvironments", "EnvironmentId")],
        ..Resource::regional_inventory(
            "ListApplications",
            "ApplicationSummaryList",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &[
                "Arn",
                "Name",
                "OwnerAccountId",
                "CreatedByAccountId",
                "ApplicationId",
                "EnvironmentId",
                "VpcId",
                "ProxyType",
                "State",
            ],
            Some("Tags"),
        )
    },
    Resource {
        bindings: &[
            ("EnvironmentIdentifier", "ListApplications", "EnvironmentId"),
            ("ApplicationIdentifier", "ListApplications", "ApplicationId"),
        ],
        ..Resource::regional_inventory(
            "ListServices",
            "ServiceSummaryList",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &[
                "Arn",
                "ServiceId",
                "Name",
                "OwnerAccountId",
                "CreatedByAccountId",
                "EnvironmentId",
                "ApplicationId",
                "VpcId",
                "EndpointType",
                "State",
            ],
            Some("Tags"),
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("migration-hub-refactor-spaces", GROUPS, RESOURCES)
}
