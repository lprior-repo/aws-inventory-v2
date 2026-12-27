use super::{NameError, ServiceOverlay};
mod construction;
mod coverage_plans;
mod model_diagnostics;
pub(super) use model_diagnostics::groups as model_deferrals;
macro_rules! service_decisions {
    (defer { $($op:ident => $reason:literal,)* }
     deny { $($class:ident => [$($name:ident),+ $(,)?],)* }) => {
        pub(super) const DECISIONS: super::super::construction::Decisions =
            super::super::construction::Decisions {
                deferred: &[$((stringify!($op), $reason)),*],
                denied: &[$(($crate::classes::DenyReason::$class, &[$(stringify!($name)),+])),*],
            };
    };
}

macro_rules! reviewed_service {
    ($name:ident, $key:literal, [$($calls:ident),*], [$($decisions:ident),*]) => {
        reviewed_service!($name, $key, [$($calls),*], [$($decisions),*], []);
    };
    ($name:ident, $key:literal, [$($calls:ident),*], [$($decisions:ident),*], [$($adjustment:expr),*]) => {
        mod $name {
            use super::{NameError, ServiceOverlay, construction};
            $(mod $calls;)*
            $(mod $decisions;)*

            pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
                let mut service = construction::reviewed(
                    $key,
                    &[$($calls::CALLS),*],
                    &[$($decisions::DECISIONS),*],
                )?;
                construction::adjust(&mut service, &[$($adjustment),*])?;
                Ok(service)
            }
        }
    };
}

macro_rules! denied_service {
    ($name:ident, $key:literal, $reason:ident, [$($operation:literal),* $(,)?]) => {
        mod $name {
            use super::{NameError, ServiceOverlay, construction};
            use crate::classes::DenyReason;

            pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
                construction::denied_only(
                    $key,
                    &[(DenyReason::$reason, &[$($operation),*])],
                )
            }
        }
    };
}

reviewed_service!(qapps, "qapps", [], [decisions_0]);
reviewed_service!(
    qbusiness,
    "qbusiness",
    [calls_0],
    [decisions_0, decisions_1]
);
reviewed_service!(qconnect, "qconnect", [calls_0], [decisions_0, decisions_1]);
reviewed_service!(
    quicksight,
    "quicksight",
    [calls_0],
    [
        decisions_0,
        decisions_1,
        decisions_2,
        decisions_3,
        decisions_4,
        decisions_5
    ]
);
reviewed_service!(ram, "ram", [calls_0], [decisions_0]);
reviewed_service!(rds_data, "rds-data", [], [decisions_0]);
reviewed_service!(
    redshift,
    "redshift",
    [calls_0, calls_1, calls_2],
    [decisions_0, decisions_1, decisions_2]
);
reviewed_service!(redshift_data, "redshift-data", [], [decisions_0]);
reviewed_service!(
    redshift_serverless,
    "redshift-serverless",
    [calls_0, calls_1],
    [decisions_0]
);
reviewed_service!(
    rekognition,
    "rekognition",
    [calls_0],
    [decisions_0, decisions_1]
);
reviewed_service!(repostspace, "repostspace", [calls_0], [decisions_0]);
reviewed_service!(
    resiliencehub,
    "resiliencehub",
    [calls_0],
    [decisions_0, decisions_1]
);
reviewed_service!(
    resiliencehubv2,
    "resiliencehubv2",
    [calls_0],
    [decisions_0, decisions_1]
);
reviewed_service!(
    resource_explorer_2,
    "resource-explorer-2",
    [calls_0],
    [decisions_0]
);
reviewed_service!(resource_groups, "resource-groups", [calls_0], [decisions_0]);
reviewed_service!(
    resource_groups_tagging_api,
    "resource-groups-tagging-api",
    [],
    [decisions_0]
);
reviewed_service!(rolesanywhere, "rolesanywhere", [calls_0], [decisions_0]);
reviewed_service!(
    route53_recovery_cluster,
    "route53-recovery-cluster",
    [],
    [decisions_0]
);
reviewed_service!(
    route53_recovery_control_config,
    "route53-recovery-control-config",
    [calls_0],
    [decisions_0]
);
reviewed_service!(
    route53_recovery_readiness,
    "route53-recovery-readiness",
    [],
    [decisions_0]
);
reviewed_service!(
    route53globalresolver,
    "route53globalresolver",
    [],
    [decisions_0]
);
reviewed_service!(route53profiles, "route53profiles", [calls_0], [decisions_0]);
reviewed_service!(
    route53resolver,
    "route53resolver",
    [calls_0, calls_1],
    [decisions_0, decisions_1],
    [construction::Adjustment::RowPolicy {
        operation: "ListFirewallDomainLists",
        field: "ManagedOwnerName"
    }]
);
reviewed_service!(route_53_domains, "route-53-domains", [], [decisions_0]);
mod routing_plans;
reviewed_service!(rtbfabric, "rtbfabric", [calls_0], [decisions_0]);
reviewed_service!(rum, "rum", [calls_0], [decisions_0]);
reviewed_service!(
    s3_control,
    "s3-control",
    [calls_0],
    [decisions_0, decisions_1],
    [construction::Adjustment::Routing]
);
reviewed_service!(s3files, "s3files", [calls_0], [decisions_0]);
reviewed_service!(s3outposts, "s3outposts", [calls_0], [decisions_0]);
reviewed_service!(s3tables, "s3tables", [calls_0], [decisions_0]);
reviewed_service!(s3vectors, "s3vectors", [calls_0], [decisions_0]);
reviewed_service!(
    sagemaker,
    "sagemaker",
    [
        calls_0, calls_1, calls_2, calls_3, calls_4, calls_5, calls_7
    ],
    [
        decisions_0,
        decisions_1,
        decisions_2,
        decisions_3,
        decisions_4,
        decisions_5,
        decisions_6
    ]
);
reviewed_service!(
    sagemaker_a2i_runtime,
    "sagemaker-a2i-runtime",
    [],
    [decisions_0]
);
reviewed_service!(
    sagemaker_featurestore_runtime,
    "sagemaker-featurestore-runtime",
    [],
    [decisions_0]
);
denied_service!(
    sagemaker_gateway_runtime,
    "sagemaker-gateway-runtime",
    Content,
    [
        "InvokeGlobalInferenceGateway",
        "InvokeGlobalInferenceGatewayWithResponseStream"
    ]
);
reviewed_service!(
    sagemaker_geospatial,
    "sagemaker-geospatial",
    [calls_0],
    [decisions_0]
);
denied_service!(
    sagemaker_inference_router_runtime,
    "sagemaker-inference-router-runtime",
    Content,
    ["InvokeInferenceRouter", "InvokeInferenceRouterAsync"]
);
reviewed_service!(sagemaker_metrics, "sagemaker-metrics", [], [decisions_0]);
reviewed_service!(
    sagemakerjobruntime,
    "sagemakerjobruntime",
    [],
    [decisions_0]
);
reviewed_service!(
    sagemakertrainingsessionruntime,
    "sagemakertrainingsessionruntime",
    [],
    [decisions_0]
);
reviewed_service!(savingsplans, "savingsplans", [calls_0], [decisions_0]);
reviewed_service!(scheduler, "scheduler", [calls_0], [decisions_0]);
reviewed_service!(schemas, "schemas", [calls_0], [decisions_0]);
reviewed_service!(secrets_manager, "secrets-manager", [calls_0], [decisions_0]);
reviewed_service!(security_ir, "security-ir", [calls_0], [decisions_0]);
reviewed_service!(
    securityagent,
    "securityagent",
    [calls_0],
    [decisions_0, decisions_1]
);
mod securityhub;
reviewed_service!(securitylake, "securitylake", [calls_0], [decisions_0]);
reviewed_service!(
    serverlessapplicationrepository,
    "serverlessapplicationrepository",
    [calls_0],
    [decisions_0]
);
reviewed_service!(
    service_catalog,
    "service-catalog",
    [calls_0],
    [decisions_0, decisions_1],
    [construction::Adjustment::PageSize("ListPortfolios", 20)]
);
reviewed_service!(
    service_catalog_appregistry,
    "service-catalog-appregistry",
    [calls_0],
    [decisions_0]
);
reviewed_service!(service_quotas, "service-quotas", [calls_0], [decisions_0]);
reviewed_service!(
    servicediscovery,
    "servicediscovery",
    [calls_0],
    [decisions_0]
);
reviewed_service!(
    ses,
    "ses",
    [calls_0],
    [decisions_0, decisions_1],
    [construction::Adjustment::ExcludeMembers(
        "ListCustomVerificationEmailTemplates",
        &["CustomVerificationEmailTemplates.FromEmailAddress"]
    )]
);
reviewed_service!(
    sesv2,
    "sesv2",
    [calls_0, calls_1],
    [decisions_0, decisions_1],
    [
        construction::Adjustment::ExcludeMembers(
            "ListCustomVerificationEmailTemplates",
            &["CustomVerificationEmailTemplates.FromEmailAddress"]
        ),
        construction::Adjustment::ExcludeMembers(
            "ListDeliverabilityTestReports",
            &["DeliverabilityTestReports.FromEmailAddress"]
        ),
        construction::Adjustment::PageSize("ListMultiRegionEndpoints", 100)
    ]
);
reviewed_service!(shield, "shield", [calls_0], [decisions_0]);
reviewed_service!(signer, "signer", [calls_0], [decisions_0]);
reviewed_service!(signer_data, "signer-data", [], [decisions_0]);
reviewed_service!(signin, "signin", [], [decisions_0]);
reviewed_service!(simpledbv2, "simpledbv2", [], [decisions_0]);
reviewed_service!(
    snow_device_management,
    "snow-device-management",
    [calls_0],
    [decisions_0]
);
reviewed_service!(snowball, "snowball", [calls_0], [decisions_0]);
reviewed_service!(socialmessaging, "socialmessaging", [calls_0], [decisions_0]);
reviewed_service!(
    ssm,
    "ssm",
    [calls_0, calls_1],
    [decisions_0, decisions_1, decisions_2],
    [construction::Adjustment::ExcludeMembers(
        "ListAssociationVersions",
        &["AssociationVersions.Parameters"]
    )]
);
reviewed_service!(
    ssm_contacts,
    "ssm-contacts",
    [calls_0],
    [decisions_0],
    [construction::Adjustment::ExcludeMembers(
        "ListContactChannels",
        &["ContactChannels.DeliveryAddress.SimpleAddress"]
    )]
);
reviewed_service!(ssm_guiconnect, "ssm-guiconnect", [], [decisions_0]);
reviewed_service!(ssm_incidents, "ssm-incidents", [calls_0], [decisions_0]);
reviewed_service!(ssm_quicksetup, "ssm-quicksetup", [], [decisions_0]);
reviewed_service!(ssm_sap, "ssm-sap", [calls_0], [decisions_0]);
reviewed_service!(sso, "sso", [], [decisions_0]);
reviewed_service!(
    sso_admin,
    "sso-admin",
    [calls_0],
    [decisions_0, decisions_1]
);
reviewed_service!(sso_oidc, "sso-oidc", [], [decisions_0]);
reviewed_service!(
    storage_gateway,
    "storage-gateway",
    [calls_0],
    [decisions_0, decisions_1]
);
reviewed_service!(supplychain, "supplychain", [calls_0], [decisions_0]);
reviewed_service!(support, "support", [], [decisions_0]);
reviewed_service!(support_app, "support-app", [calls_0], [decisions_0]);
reviewed_service!(supportauthz, "supportauthz", [], [decisions_0]);
reviewed_service!(swf, "swf", [], [decisions_0]);
reviewed_service!(synthetics, "synthetics", [calls_0], [decisions_0]);
mod tag_plans;
denied_service!(
    rbin,
    "rbin",
    Mutating,
    [
        "CreateRule",
        "DeleteRule",
        "TagResource",
        "UntagResource",
        "UpdateRule"
    ]
);
denied_service!(
    sagemaker_edge,
    "sagemaker-edge",
    Mutating,
    ["SendHeartbeat"]
);
denied_service!(
    sagemaker_runtime,
    "sagemaker-runtime",
    Paid,
    [
        "InvokeEndpoint",
        "InvokeEndpointAsync",
        "InvokeEndpointWithResponseStream"
    ]
);
denied_service!(
    sagemaker_runtime_http2,
    "sagemaker-runtime-http2",
    Paid,
    ["InvokeEndpointWithBidirectionalStream"]
);
denied_service!(
    sustainability,
    "sustainability",
    Content,
    [
        "GetEstimatedCarbonEmissions",
        "GetEstimatedCarbonEmissionsDimensionValues",
        "GetEstimatedWaterAllocation",
        "GetEstimatedWaterAllocationDimensionValues"
    ]
);

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    [
        qapps::overlay(),
        qbusiness::overlay(),
        qconnect::overlay(),
        quicksight::overlay(),
        ram::overlay(),
        rbin::overlay(),
        rds_data::overlay(),
        redshift::overlay(),
        redshift_data::overlay(),
        redshift_serverless::overlay(),
        rekognition::overlay(),
        repostspace::overlay(),
        resiliencehub::overlay(),
        resiliencehubv2::overlay(),
        resource_explorer_2::overlay(),
        resource_groups::overlay(),
        resource_groups_tagging_api::overlay(),
        rolesanywhere::overlay(),
        route_53_domains::overlay(),
        route53_recovery_cluster::overlay(),
        route53_recovery_control_config::overlay(),
        route53_recovery_readiness::overlay(),
        route53globalresolver::overlay(),
        route53profiles::overlay(),
        route53resolver::overlay(),
        rtbfabric::overlay(),
        rum::overlay(),
        s3_control::overlay(),
        s3files::overlay(),
        s3outposts::overlay(),
        s3tables::overlay(),
        s3vectors::overlay(),
        sagemaker::overlay(),
        sagemaker_a2i_runtime::overlay(),
        sagemaker_edge::overlay(),
        sagemaker_featurestore_runtime::overlay(),
        sagemaker_geospatial::overlay(),
        sagemaker_metrics::overlay(),
        sagemaker_runtime::overlay(),
        sagemaker_runtime_http2::overlay(),
        sagemaker_gateway_runtime::overlay(),
        sagemaker_inference_router_runtime::overlay(),
        sagemakerjobruntime::overlay(),
        sagemakertrainingsessionruntime::overlay(),
        savingsplans::overlay(),
        scheduler::overlay(),
        schemas::overlay(),
        secrets_manager::overlay(),
        security_ir::overlay(),
        securityagent::overlay(),
        securityhub::overlay(),
        securitylake::overlay(),
        serverlessapplicationrepository::overlay(),
        service_catalog::overlay(),
        service_catalog_appregistry::overlay(),
        service_quotas::overlay(),
        servicediscovery::overlay(),
        ses::overlay(),
        sesv2::overlay(),
        shield::overlay(),
        signer::overlay(),
        signer_data::overlay(),
        signin::overlay(),
        simpledbv2::overlay(),
        snow_device_management::overlay(),
        snowball::overlay(),
        socialmessaging::overlay(),
        ssm::overlay(),
        ssm_contacts::overlay(),
        ssm_guiconnect::overlay(),
        ssm_incidents::overlay(),
        ssm_quicksetup::overlay(),
        ssm_sap::overlay(),
        sso::overlay(),
        sso_admin::overlay(),
        sso_oidc::overlay(),
        storage_gateway::overlay(),
        supplychain::overlay(),
        support::overlay(),
        support_app::overlay(),
        supportauthz::overlay(),
        sustainability::overlay(),
        swf::overlay(),
        synthetics::overlay(),
    ]
    .into_iter()
    .map(|service| tag_plans::apply(coverage_plans::apply(routing_plans::apply(service?)?)?))
    .collect()
}

#[cfg(test)]
mod tests;
