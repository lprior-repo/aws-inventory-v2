macro_rules! listing {
    ($operation:ident => $($plan:tt)+) => {
        (stringify!($operation), listing!($($plan)+)?)
    };
    ($items:expr, $identity:expr, $token:expr, $members:expr
        $(, bind: ($input:expr, $parent:expr, $field:expr))?
        $(, fixed: ($key:expr, $value:expr))?
        $(, tags: $tags:expr)? $(,)?) => {{
        let plan = super::policy::enumerate($items, $identity, &$token)?;
        $(let plan = super::policy::bind(plan, $input, $parent, $field)?;)?
        $(let plan = super::policy::fixed(plan, $key, $value)?;)?
        $(let plan = super::policy::tags(plan, $tags)?;)?
        super::policy::query(plan, $members)
    }};
}

macro_rules! regional {
    ($operation:ident => $items:literal, $identity:ident($id:literal $(, $field:literal)*), $token:expr) => {
        super::policy::regional_query(
            stringify!($operation), $items, super::policy::$identity($id)?, &$token, &[$id $(, $field)*],
        )
    };
}

macro_rules! reviewed_service {
    ($service:literal, $approved:expr;
        defer $reason:expr => [$($deferred:ident)*];
        $($denial:ident => [$($denied:ident)*];)*
    ) => {
        pub(super) fn overlay() -> Result<$crate::overlay::ServiceOverlay, $crate::overlay::NameError> {
            super::policy::finish(
                $service, $approved, &[$(stringify!($deferred)),*], $reason,
                &[$(($crate::classes::DenyReason::$denial, &[$(stringify!($denied)),*])),*],
            )
        }
    };
}

macro_rules! services {
    ($($module:ident),* $(,)?) => {
        $(mod $module;)*
        const BUILDERS: &[Builder] = &[$($module::overlay),*];
    };
}

mod policy;
#[cfg(test)]
pub(super) mod tests;

use crate::overlay::{NameError, ServiceOverlay};

type Builder = fn() -> Result<ServiceOverlay, NameError>;

services![
    gamelift,
    gameliftstreams,
    geo_maps,
    geo_places,
    geo_routes,
    glacier,
    global_accelerator,
    glue,
    grafana,
    greengrass,
    greengrassv2,
    groundstation,
    guardduty,
    health,
    healthlake,
    iam_toolbox,
    identitystore,
    imagebuilder,
    inspector,
    inspector_scan,
    inspector2,
    interconnect,
    internetmonitor,
    invoicing,
    iot,
    iot_data_plane,
    iot_jobs_data_plane,
    iot_managed_integrations,
    iot_wireless,
    iotdeviceadvisor,
    iotfleetwise,
    iotsecuretunneling,
    iotsitewise,
    iotthingsgraph,
    iottwinmaker,
    ivs,
    ivs_realtime,
    ivschat,
    kafka,
    kafkaconnect,
    kendra,
    kendra_ranking,
    keyspaces,
    keyspacesstreams,
    kinesis,
    kinesis_analytics,
    kinesis_analytics_v2,
    kinesis_video,
    kinesis_video_archived_media,
    kinesis_video_media,
    kinesis_video_signaling,
    kinesis_video_webrtc_storage,
];

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    BUILDERS.iter().map(|build| build()).collect()
}
