use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    appflow_0, appintegrations_0, application_auto_scaling_0, application_discovery_service_0,
    application_insights_0, application_signals_0, applicationcostprofiler_0, appmonetization_0,
    apprunner_0, appstream_0, appsync_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "appflow",
            &[appflow_0::part_0],
            &[appflow_0::REVIEWS],
            appflow_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "appintegrations",
            &[appintegrations_0::part_0, appintegrations_0::part_1],
            &[],
            appintegrations_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "application-auto-scaling",
            &[application_auto_scaling_0::part_0],
            &[application_auto_scaling_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "application-discovery-service",
            &[application_discovery_service_0::part_0],
            &[application_discovery_service_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "application-insights",
            &[
                application_insights_0::part_0,
                application_insights_0::part_1,
            ],
            &[application_insights_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "application-signals",
            &[application_signals_0::part_0],
            &[application_signals_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "applicationcostprofiler",
            &[applicationcostprofiler_0::part_0],
            &[applicationcostprofiler_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "appmonetization",
            &[appmonetization_0::part_0],
            &[],
            appmonetization_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "apprunner",
            &[
                apprunner_0::part_0,
                apprunner_0::part_1,
                apprunner_0::part_2,
            ],
            &[apprunner_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "appstream",
            &[appstream_0::part_1, appstream_0::part_2],
            &[appstream_0::REVIEWS],
            appstream_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "appsync",
            &[appsync_0::part_0, appsync_0::part_1, appsync_0::part_2],
            &[appsync_0::REVIEWS],
            appsync_0::MODEL_DEFERRALS,
        )?,
    ])
}
