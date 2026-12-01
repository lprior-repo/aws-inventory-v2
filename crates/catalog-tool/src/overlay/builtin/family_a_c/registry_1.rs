use super::{
    api_gateway_0 as api_gateway,
    support::{NameError, ServiceOverlay, service},
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        super::support::model_deferred_service(
            "amplify",
            [super::amplify_0::part_0()?],
            super::amplify_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "amplifybackend",
            [super::amplifybackend_0::part_0()?],
            super::amplifybackend_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "amplifyuibuilder",
            [super::amplifyuibuilder_0::part_0()?],
            super::amplifyuibuilder_0::MODEL_DEFERRALS,
        )?,
        api_gateway()?,
        service(
            "apigatewaymanagementapi",
            [super::apigatewaymanagementapi_0::part_0()?]
                .into_iter()
                .flatten()
                .collect(),
        )?,
        super::support::model_deferred_service(
            "apigatewayv2",
            [
                super::apigatewayv2_0::part_0()?,
                super::apigatewayv2_0::part_1()?,
                super::apigatewayv2_0::part_2()?,
                super::apigatewayv2_0::part_3()?,
                super::apigatewayv2_0::part_4()?,
            ],
            super::apigatewayv2_0::MODEL_DEFERRALS,
        )?,
        service(
            "app-mesh",
            [super::app_mesh_0::part_0()?, super::app_mesh_0::part_1()?]
                .into_iter()
                .flatten()
                .collect(),
        )?,
        super::support::model_deferred_service(
            "appconfig",
            [
                super::appconfig_0::part_0()?,
                super::appconfig_0::part_1()?,
                super::appconfig_0::part_2()?,
            ],
            super::appconfig_0::MODEL_DEFERRALS,
        )?,
        service(
            "appconfigdata",
            [super::appconfigdata_0::part_0()?]
                .into_iter()
                .flatten()
                .collect(),
        )?,
        super::support::model_deferred_service(
            "appfabric",
            [super::appfabric_0::part_0()?, super::appfabric_0::part_1()?],
            super::appfabric_0::MODEL_DEFERRALS,
        )?,
    ])
}

fn api_gateway() -> Result<ServiceOverlay, NameError> {
    let reviewed = [
        api_gateway::part_0()?,
        api_gateway::part_1()?,
        api_gateway::part_2()?,
        api_gateway::part_3()?,
        api_gateway::part_4()?,
    ];
    super::support::model_deferred_service("api-gateway", reviewed, api_gateway::MODEL_DEFERRALS)
}
