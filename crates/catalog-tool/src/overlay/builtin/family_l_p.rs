mod policy;

macro_rules! decision_groups {
    ($($action:ident $(($reason:expr))? => [$($op:ident),+ $(,)?],)*) => {
        &[$(super::policy::Group::$action(&[$(stringify!($op)),+] $(, $reason)?)),*]
    };
}

macro_rules! inventory {
    ($scope:ident $op:expr, $items:expr, $id:expr, $tokens:tt, $query:expr
        $(, tags: $tags:literal)? $(, bindings: $bindings:expr)? $(, fixed: $fixed:expr)?
        $(, exclude: $exclude:expr)? $(, page: $size:literal)? $(,)?) => {
        Resource {
            operation: $op, items: $items, id: $id, scope: $crate::overlay::Scope::$scope,
            tokens: inventory!(@tokens $tokens), query: $query,
            tags: inventory!(@optional $($tags)?),
            bindings: inventory!(@slice $($bindings)?), fixed: inventory!(@slice $($fixed)?),
            excluded: inventory!(@slice $($exclude)?), page_size: inventory!(@optional $($size)?),
        }
    };
    (@slice $value:expr) => { $value };
    (@slice) => { &[] };
    (@optional $value:expr) => { Some($value) };
    (@optional) => { None };
    (@tokens Next) => { Some(("NextToken", "NextToken")) };
    (@tokens LowerNext) => { Some(("nextToken", "nextToken")) };
    (@tokens Page) => { Some(("pageToken", "nextPageToken")) };
    (@tokens Marker) => { Some(("Marker", "Marker")) };
    (@tokens None) => { None };
    (@tokens ($input:literal, $output:literal)) => { Some(($input, $output)) };
}

macro_rules! define_overlay {
    ($service:literal $(, $resources:expr)?; $($decisions:tt)*) => {
        pub(super) fn overlay() -> Result<$crate::overlay::ServiceOverlay, $crate::overlay::NameError> {
            const GROUPS: &[super::policy::Group] = decision_groups! { $($decisions)* };
            const RESOURCES: &[super::policy::Resource] = define_overlay!(@resources $($resources)?);
            super::policy::compile($service, GROUPS, RESOURCES)
        }
    };
    (@resources $items:expr) => { $items };
    (@resources) => { &[] };
}

macro_rules! services {
    ($( $module:ident ),* $(,)?) => {
        $(mod $module;)*
        const SERVICES: &[Build] = &[$($module::overlay),*];
    };
}

use crate::overlay::{NameError, ServiceOverlay};

type Build = fn() -> Result<ServiceOverlay, NameError>;

services![
    lakeformation,
    lambda_core,
    lambda_microvms,
    lambda_web,
    launch_wizard,
    lex_model_building_service,
    lex_models_v2,
    lex_runtime_service,
    lex_runtime_v2,
    license_manager_linux_subscriptions,
    license_manager_user_subscriptions,
    license_manager,
    lightsail,
    location,
    lookoutequipment,
    m2,
    machine_learning,
    macie2,
    mailmanager,
    managedblockchain_query,
    managedblockchain,
    marketplace_agreement,
    marketplace_catalog,
    marketplace_commerce_analytics,
    marketplace_deployment,
    marketplace_discovery,
    marketplace_entitlement_service,
    marketplace_metering,
    marketplace_reporting,
    mediaconnect,
    mediaconvert,
    medialive,
    mediapackage_vod,
    mediapackage,
    mediapackagev2,
    mediastore_data,
    mediastore,
    mediatailor,
    medical_imaging,
    memorydb,
    mgn,
    migration_hub_refactor_spaces,
    migration_hub,
    migrationhub_config,
    migrationhuborchestrator,
    migrationhubstrategy,
    mpa,
    mq,
    mturk,
    mwaa_serverless,
    mwaa,
    neptune_graph,
    neptune,
    neptunedata,
    network_firewall,
    network_security_manager,
    networkflowmonitor,
    networkmanager,
    networkmonitor,
    notifications,
    notificationscontacts,
    nova_act,
    oam,
    observabilityadmin,
    odb,
    omics,
    opensearch,
    opensearchserverless,
    opensearchmemory,
    osis,
    outposts,
    partnercentral_account,
    partnercentral_benefits,
    partnercentral_channel,
    partnercentral_revenue_measurement,
    partnercentral_selling,
    partnercentral_marketing,
    payment_cryptography_data,
    payment_cryptography,
    pca_connector_ad,
    payments,
    pca_connector_scep,
    pcs,
    personalize_events,
    personalize_runtime,
    personalize,
    pi,
    pinpoint_email,
    pinpoint_sms_voice_v2,
    pinpoint_sms_voice,
    pinpoint,
    pipes,
    polly,
    pricing_plan_manager,
    pricing,
    proton,
];

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    SERVICES.iter().map(|build| build()).collect()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod consumer_tests;
