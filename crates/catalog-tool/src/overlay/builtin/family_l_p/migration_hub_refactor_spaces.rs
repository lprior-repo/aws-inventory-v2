use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "migration-hub-refactor-spaces", &[
    inventory!(Region "ListEnvironments", "EnvironmentSummaryList", Id::Arn("Arn"), Next,
        &[
            "Arn", "Name", "EnvironmentId", "NetworkFabricType", "OwnerAccountId",
            "TransitGatewayId", "State",
        ], tags: "Tags"),
    inventory!(Region "ListApplications", "ApplicationSummaryList", Id::Arn("Arn"), Next,
        &[
            "Arn", "Name", "OwnerAccountId", "CreatedByAccountId", "ApplicationId",
            "EnvironmentId", "VpcId", "ProxyType", "State",
        ], tags: "Tags", bindings: &[("EnvironmentIdentifier", "ListEnvironments", "EnvironmentId")]),
    inventory!(Region "ListServices", "ServiceSummaryList", Id::Arn("Arn"), Next,
        &[
            "Arn", "ServiceId", "Name", "OwnerAccountId", "CreatedByAccountId", "EnvironmentId",
            "ApplicationId", "VpcId", "EndpointType", "State",
        ], tags: "Tags",
        bindings: &[("EnvironmentIdentifier", "ListApplications", "EnvironmentId"), ("ApplicationIdentifier", "ListApplications", "ApplicationId")]),
];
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
}
