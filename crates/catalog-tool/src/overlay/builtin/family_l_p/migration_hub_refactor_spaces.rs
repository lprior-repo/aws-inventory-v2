use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateApplication, CreateEnvironment, CreateRoute, CreateService, DeleteApplication,
        DeleteEnvironment, DeleteResourcePolicy, DeleteRoute, DeleteService, PutResourcePolicy,
        TagResource, UntagResource, UpdateRoute,
    ],
    context("EnvironmentIdentifier, ApplicationIdentifier") => [GetApplication, ListRoutes],
    context("EnvironmentIdentifier") => [GetEnvironment, ListEnvironmentVpcs],
    context("Identifier") => [GetResourcePolicy],
    context("EnvironmentIdentifier, ApplicationIdentifier, RouteIdentifier") => [GetRoute],
    context("EnvironmentIdentifier, ApplicationIdentifier, ServiceIdentifier") => [GetService],
    context("ResourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListEnvironments", "EnvironmentSummaryList", Id::Arn("Arn"), Next,
        &[
            "Arn", "Name", "EnvironmentId", "NetworkFabricType", "OwnerAccountId",
            "TransitGatewayId", "State",
        ], tags: "Tags"),
    Resource {
        bindings: &[("EnvironmentIdentifier", "ListEnvironments", "EnvironmentId")],
        ..inventory!(Region "ListApplications", "ApplicationSummaryList", Id::Arn("Arn"), Next,
            &[
                "Arn", "Name", "OwnerAccountId", "CreatedByAccountId", "ApplicationId",
                "EnvironmentId", "VpcId", "ProxyType", "State",
            ], tags: "Tags")
    },
    Resource {
        bindings: &[
            ("EnvironmentIdentifier", "ListApplications", "EnvironmentId"),
            ("ApplicationIdentifier", "ListApplications", "ApplicationId"),
        ],
        ..inventory!(Region "ListServices", "ServiceSummaryList", Id::Arn("Arn"), Next,
            &[
                "Arn", "ServiceId", "Name", "OwnerAccountId", "CreatedByAccountId", "EnvironmentId",
                "ApplicationId", "VpcId", "EndpointType", "State",
            ], tags: "Tags")
    },
];

define_overlay!("migration-hub-refactor-spaces", GROUPS, RESOURCES);
