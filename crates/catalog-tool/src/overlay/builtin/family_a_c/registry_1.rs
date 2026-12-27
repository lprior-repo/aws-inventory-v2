use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    amplify_0, amplifybackend_0, amplifyuibuilder_0, api_gateway_0, apigatewaymanagementapi_0,
    apigatewayv2_0, app_mesh_0, appconfig_0, appconfigdata_0, appfabric_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "amplify",
            &[amplify_0::part_0],
            &[],
            amplify_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "amplifybackend",
            &[amplifybackend_0::part_0],
            &[],
            amplifybackend_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "amplifyuibuilder",
            &[amplifyuibuilder_0::part_0],
            &[],
            amplifyuibuilder_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "api-gateway",
            &[
                api_gateway_0::part_1,
                api_gateway_0::part_2,
                api_gateway_0::part_3,
                api_gateway_0::part_4,
            ],
            &[api_gateway_0::REVIEWS],
            api_gateway_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "apigatewaymanagementapi",
            &[],
            &[apigatewaymanagementapi_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "apigatewayv2",
            &[
                apigatewayv2_0::part_0,
                apigatewayv2_0::part_1,
                apigatewayv2_0::part_2,
                apigatewayv2_0::part_3,
                apigatewayv2_0::part_4,
            ],
            &[apigatewayv2_0::REVIEWS],
            apigatewayv2_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "app-mesh",
            &[app_mesh_0::part_0, app_mesh_0::part_1],
            &[app_mesh_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "appconfig",
            &[
                appconfig_0::part_0,
                appconfig_0::part_1,
                appconfig_0::part_2,
            ],
            &[appconfig_0::REVIEWS],
            appconfig_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("appconfigdata", &[], &[appconfigdata_0::REVIEWS], &[])?,
        reviewed_service(
            "appfabric",
            &[appfabric_0::part_0],
            &[appfabric_0::REVIEWS],
            appfabric_0::MODEL_DEFERRALS,
        )?,
    ])
}
