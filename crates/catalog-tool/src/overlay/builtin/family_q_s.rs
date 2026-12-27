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

macro_rules! inventory_calls {
    (
        $(
            $kind:ident($($args:tt)*)
            $(.$method:ident($($mod_args:tt)*))*
        ),* $(,)?
    ) => {
        &[
            $(
                inventory_calls!(@row $kind($($args)*))
                $(.$method($($mod_args)*))*
            ),*
        ]
    };
    (@row Arn($operation:literal, $items:literal, $member:literal)) => {
        super::super::construction::arn($operation, $items, $member)
    };
    (@row Key($operation:literal, $items:literal, $members:expr)) => {
        super::super::construction::key($operation, $items, $members)
    };
    (@row Correlated($operation:literal, $items:literal, $request:literal, $selected:expr)) => {
        super::super::construction::correlated(
            $operation, $items, $request, $selected,
        )
    };
}

macro_rules! family_service {
    ($name:ident { service: $key:literal, calls: [$($calls:ident),*], decisions: [$($decisions:ident),*] $(, adjustments: [$($adjustment:expr),*])? }) => {
        family_service!($name, $key, [$($calls),*], [$($decisions),*], [$($($adjustment),*)?]);
    };
    ($name:ident { service: $key:literal, deny: $reason:ident, operations: [$($operation:literal),* $(,)?] }) => {
        family_service!($name, deny, $key, $reason, [$($operation),*]);
    };
    ($name:ident { manual }) => {
        mod $name;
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
    ($name:ident, deny, $key:literal, $reason:ident, [$($operation:literal),* $(,)?]) => {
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

macro_rules! family_services {
    ($($service:ident),+ $(,)?) => {
        [$( $service::overlay() ),+]
    };
}

macro_rules! service_registry {
    ($($name:ident: $definition:tt),+ $(,)?) => {
        $(family_service!($name $definition);)+
    };
}

service_registry! {
    qapps: { service: "qapps", calls: [], decisions: [decisions_0] },
    qbusiness: { service: "qbusiness", calls: [calls_0], decisions: [decisions_0, decisions_1] },
    qconnect: { service: "qconnect", calls: [calls_0], decisions: [decisions_0, decisions_1] },
    quicksight: { service: "quicksight", calls: [calls_0], decisions: [decisions_0, decisions_1, decisions_2, decisions_3, decisions_4, decisions_5] },
    ram: { service: "ram", calls: [calls_0], decisions: [decisions_0] },
    rbin: { service: "rbin", deny: Mutating, operations: ["CreateRule", "DeleteRule", "TagResource", "UntagResource", "UpdateRule"] },
    rds_data: { service: "rds-data", calls: [], decisions: [decisions_0] },
    redshift: { service: "redshift", calls: [calls_0, calls_1, calls_2], decisions: [decisions_0, decisions_1, decisions_2] },
    redshift_data: { service: "redshift-data", calls: [], decisions: [decisions_0] },
    redshift_serverless: { service: "redshift-serverless", calls: [calls_0, calls_1], decisions: [decisions_0] },
    rekognition: { service: "rekognition", calls: [calls_0], decisions: [decisions_0, decisions_1] },
    repostspace: { service: "repostspace", calls: [calls_0], decisions: [decisions_0] },
    resiliencehub: { service: "resiliencehub", calls: [calls_0], decisions: [decisions_0, decisions_1] },
    resiliencehubv2: { service: "resiliencehubv2", calls: [calls_0], decisions: [decisions_0, decisions_1] },
    resource_explorer_2: { service: "resource-explorer-2", calls: [calls_0], decisions: [decisions_0] },
    resource_groups: { service: "resource-groups", calls: [calls_0], decisions: [decisions_0] },
    resource_groups_tagging_api: { service: "resource-groups-tagging-api", calls: [], decisions: [decisions_0] },
    rolesanywhere: { service: "rolesanywhere", calls: [calls_0], decisions: [decisions_0] },
    route_53_domains: { service: "route-53-domains", calls: [], decisions: [decisions_0] },
    route53_recovery_cluster: { service: "route53-recovery-cluster", calls: [], decisions: [decisions_0] },
    route53_recovery_control_config: { service: "route53-recovery-control-config", calls: [calls_0], decisions: [decisions_0] },
    route53_recovery_readiness: { service: "route53-recovery-readiness", calls: [], decisions: [decisions_0] },
    route53globalresolver: { service: "route53globalresolver", calls: [], decisions: [decisions_0] },
    route53profiles: { service: "route53profiles", calls: [calls_0], decisions: [decisions_0] },
    route53resolver: {
        service: "route53resolver",
        calls: [calls_0, calls_1],
        decisions: [decisions_0, decisions_1],
        adjustments: [construction::Adjustment::RowPolicy {
            operation: "ListFirewallDomainLists",
            field: "ManagedOwnerName"
        }]
    },
    rtbfabric: { service: "rtbfabric", calls: [calls_0], decisions: [decisions_0] },
    rum: { service: "rum", calls: [calls_0], decisions: [decisions_0] },
    s3_control: {
        service: "s3-control",
        calls: [calls_0],
        decisions: [decisions_0, decisions_1],
        adjustments: [construction::Adjustment::Routing]
    },
    s3files: { service: "s3files", calls: [calls_0], decisions: [decisions_0] },
    s3outposts: { service: "s3outposts", calls: [calls_0], decisions: [decisions_0] },
    s3tables: { service: "s3tables", calls: [calls_0], decisions: [decisions_0] },
    s3vectors: { service: "s3vectors", calls: [calls_0], decisions: [decisions_0] },
    sagemaker: {
        service: "sagemaker",
        calls: [calls_0, calls_1, calls_2, calls_3, calls_4, calls_5, calls_7],
        decisions: [decisions_0, decisions_1, decisions_2, decisions_3, decisions_4, decisions_5, decisions_6]
    },
    sagemaker_a2i_runtime: { service: "sagemaker-a2i-runtime", calls: [], decisions: [decisions_0] },
    sagemaker_edge: { service: "sagemaker-edge", deny: Mutating, operations: ["SendHeartbeat"] },
    sagemaker_featurestore_runtime: { service: "sagemaker-featurestore-runtime", calls: [], decisions: [decisions_0] },
    sagemaker_geospatial: { service: "sagemaker-geospatial", calls: [calls_0], decisions: [decisions_0] },
    sagemaker_metrics: { service: "sagemaker-metrics", calls: [], decisions: [decisions_0] },
    sagemaker_runtime: { service: "sagemaker-runtime", deny: Paid, operations: ["InvokeEndpoint", "InvokeEndpointAsync", "InvokeEndpointWithResponseStream"] },
    sagemaker_runtime_http2: { service: "sagemaker-runtime-http2", deny: Paid, operations: ["InvokeEndpointWithBidirectionalStream"] },
    sagemaker_gateway_runtime: { service: "sagemaker-gateway-runtime", deny: Content, operations: ["InvokeGlobalInferenceGateway", "InvokeGlobalInferenceGatewayWithResponseStream"] },
    sagemaker_inference_router_runtime: { service: "sagemaker-inference-router-runtime", deny: Content, operations: ["InvokeInferenceRouter", "InvokeInferenceRouterAsync"] },
    sagemakerjobruntime: { service: "sagemakerjobruntime", calls: [], decisions: [decisions_0] },
    sagemakertrainingsessionruntime: { service: "sagemakertrainingsessionruntime", calls: [], decisions: [decisions_0] },
    savingsplans: { service: "savingsplans", calls: [calls_0], decisions: [decisions_0] },
    scheduler: { service: "scheduler", calls: [calls_0], decisions: [decisions_0] },
    schemas: { service: "schemas", calls: [calls_0], decisions: [decisions_0] },
    secrets_manager: { service: "secrets-manager", calls: [calls_0], decisions: [decisions_0] },
    security_ir: { service: "security-ir", calls: [calls_0], decisions: [decisions_0] },
    securityagent: { service: "securityagent", calls: [calls_0], decisions: [decisions_0, decisions_1] },
    securityhub: { manual },
    securitylake: { service: "securitylake", calls: [calls_0], decisions: [decisions_0] },
    serverlessapplicationrepository: { service: "serverlessapplicationrepository", calls: [calls_0], decisions: [decisions_0] },
    service_catalog: {
        service: "service-catalog",
        calls: [calls_0],
        decisions: [decisions_0, decisions_1],
        adjustments: [construction::Adjustment::PageSize("ListPortfolios", 20)]
    },
    service_catalog_appregistry: { service: "service-catalog-appregistry", calls: [calls_0], decisions: [decisions_0] },
    service_quotas: { service: "service-quotas", calls: [calls_0], decisions: [decisions_0] },
    servicediscovery: { service: "servicediscovery", calls: [calls_0], decisions: [decisions_0] },
    ses: {
        service: "ses",
        calls: [calls_0],
        decisions: [decisions_0, decisions_1],
        adjustments: [construction::Adjustment::ExcludeMembers(
            "ListCustomVerificationEmailTemplates",
            &["CustomVerificationEmailTemplates.FromEmailAddress"]
        )]
    },
    sesv2: {
        service: "sesv2",
        calls: [calls_0, calls_1],
        decisions: [decisions_0, decisions_1],
        adjustments: [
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
    },
    shield: { service: "shield", calls: [calls_0], decisions: [decisions_0] },
    signer: { service: "signer", calls: [calls_0], decisions: [decisions_0] },
    signer_data: { service: "signer-data", calls: [], decisions: [decisions_0] },
    signin: { service: "signin", calls: [], decisions: [decisions_0] },
    simpledbv2: { service: "simpledbv2", calls: [], decisions: [decisions_0] },
    snow_device_management: { service: "snow-device-management", calls: [calls_0], decisions: [decisions_0] },
    snowball: { service: "snowball", calls: [calls_0], decisions: [decisions_0] },
    socialmessaging: { service: "socialmessaging", calls: [calls_0], decisions: [decisions_0] },
    ssm: {
        service: "ssm",
        calls: [calls_0, calls_1],
        decisions: [decisions_0, decisions_1, decisions_2],
        adjustments: [construction::Adjustment::ExcludeMembers(
            "ListAssociationVersions",
            &["AssociationVersions.Parameters"]
        )]
    },
    ssm_contacts: {
        service: "ssm-contacts",
        calls: [calls_0],
        decisions: [decisions_0],
        adjustments: [construction::Adjustment::ExcludeMembers(
            "ListContactChannels",
            &["ContactChannels.DeliveryAddress.SimpleAddress"]
        )]
    },
    ssm_guiconnect: { service: "ssm-guiconnect", calls: [], decisions: [decisions_0] },
    ssm_incidents: { service: "ssm-incidents", calls: [calls_0], decisions: [decisions_0] },
    ssm_quicksetup: { service: "ssm-quicksetup", calls: [], decisions: [decisions_0] },
    ssm_sap: { service: "ssm-sap", calls: [calls_0], decisions: [decisions_0] },
    sso: { service: "sso", calls: [], decisions: [decisions_0] },
    sso_admin: { service: "sso-admin", calls: [calls_0], decisions: [decisions_0, decisions_1] },
    sso_oidc: { service: "sso-oidc", calls: [], decisions: [decisions_0] },
    storage_gateway: { service: "storage-gateway", calls: [calls_0], decisions: [decisions_0, decisions_1] },
    supplychain: { service: "supplychain", calls: [calls_0], decisions: [decisions_0] },
    support: { service: "support", calls: [], decisions: [decisions_0] },
    support_app: { service: "support-app", calls: [calls_0], decisions: [decisions_0] },
    supportauthz: { service: "supportauthz", calls: [], decisions: [decisions_0] },
    sustainability: {
        service: "sustainability",
        deny: Content,
        operations: [
            "GetEstimatedCarbonEmissions",
            "GetEstimatedCarbonEmissionsDimensionValues",
            "GetEstimatedWaterAllocation",
            "GetEstimatedWaterAllocationDimensionValues"
        ]
    },
    swf: { service: "swf", calls: [], decisions: [decisions_0] },
    synthetics: { service: "synthetics", calls: [calls_0], decisions: [decisions_0] },
}

mod routing_plans;
mod tag_plans;

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    family_services![
        qapps,
        qbusiness,
        qconnect,
        quicksight,
        ram,
        rbin,
        rds_data,
        redshift,
        redshift_data,
        redshift_serverless,
        rekognition,
        repostspace,
        resiliencehub,
        resiliencehubv2,
        resource_explorer_2,
        resource_groups,
        resource_groups_tagging_api,
        rolesanywhere,
        route_53_domains,
        route53_recovery_cluster,
        route53_recovery_control_config,
        route53_recovery_readiness,
        route53globalresolver,
        route53profiles,
        route53resolver,
        rtbfabric,
        rum,
        s3_control,
        s3files,
        s3outposts,
        s3tables,
        s3vectors,
        sagemaker,
        sagemaker_a2i_runtime,
        sagemaker_edge,
        sagemaker_featurestore_runtime,
        sagemaker_geospatial,
        sagemaker_metrics,
        sagemaker_runtime,
        sagemaker_runtime_http2,
        sagemaker_gateway_runtime,
        sagemaker_inference_router_runtime,
        sagemakerjobruntime,
        sagemakertrainingsessionruntime,
        savingsplans,
        scheduler,
        schemas,
        secrets_manager,
        security_ir,
        securityagent,
        securityhub,
        securitylake,
        serverlessapplicationrepository,
        service_catalog,
        service_catalog_appregistry,
        service_quotas,
        servicediscovery,
        ses,
        sesv2,
        shield,
        signer,
        signer_data,
        signin,
        simpledbv2,
        snow_device_management,
        snowball,
        socialmessaging,
        ssm,
        ssm_contacts,
        ssm_guiconnect,
        ssm_incidents,
        ssm_quicksetup,
        ssm_sap,
        sso,
        sso_admin,
        sso_oidc,
        storage_gateway,
        supplychain,
        support,
        support_app,
        supportauthz,
        sustainability,
        swf,
        synthetics,
    ]
    .into_iter()
    .map(|service| tag_plans::apply(coverage_plans::apply(routing_plans::apply(service?)?)?))
    .collect()
}

#[cfg(test)]
mod tests;
