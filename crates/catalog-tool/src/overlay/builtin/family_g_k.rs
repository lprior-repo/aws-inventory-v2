macro_rules! ops {
    ($($operation:ident)*) => { &[$(stringify!($operation)),*] };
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
