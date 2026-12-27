use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateApplication,
            CreateEnvironment,
            CreateRoute,
            CreateService,
            DeleteApplication,
            DeleteEnvironment,
            DeleteResourcePolicy,
            DeleteRoute,
            DeleteService,
            PutResourcePolicy,
            TagResource,
            UntagResource,
            UpdateRoute
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![GetApplication, ListRoutes],
        "EnvironmentIdentifier, ApplicationIdentifier",
    ),
    Group::context(
        ops![GetEnvironment, ListEnvironmentVpcs],
        "EnvironmentIdentifier",
    ),
    Group::context(ops![GetResourcePolicy], "Identifier"),
    Group::context(
        ops![GetRoute],
        "EnvironmentIdentifier, ApplicationIdentifier, RouteIdentifier",
    ),
    Group::context(
        ops![GetService],
        "EnvironmentIdentifier, ApplicationIdentifier, ServiceIdentifier",
    ),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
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

define_overlay!("migration-hub-refactor-spaces", GROUPS, RESOURCES);
