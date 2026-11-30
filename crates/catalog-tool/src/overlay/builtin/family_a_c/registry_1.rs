use super::{
    api_gateway_0 as api_gateway,
    support::{NameError, ServiceOverlay, service},
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        service(
            "amplify",
            [super::amplify_0::part_0()?]
                .into_iter()
                .flatten()
                .collect(),
        )?,
        service(
            "amplifybackend",
            [super::amplifybackend_0::part_0()?]
                .into_iter()
                .flatten()
                .collect(),
        )?,
        service(
            "amplifyuibuilder",
            [super::amplifyuibuilder_0::part_0()?]
                .into_iter()
                .flatten()
                .collect(),
        )?,
        api_gateway()?,
        service(
            "apigatewaymanagementapi",
            [super::apigatewaymanagementapi_0::part_0()?]
                .into_iter()
                .flatten()
                .collect(),
        )?,
        service(
            "apigatewayv2",
            [
                super::apigatewayv2_0::part_0()?,
                super::apigatewayv2_0::part_1()?,
                super::apigatewayv2_0::part_2()?,
                super::apigatewayv2_0::part_3()?,
            ]
            .into_iter()
            .flatten()
            .collect(),
        )?,
        service(
            "app-mesh",
            [super::app_mesh_0::part_0()?, super::app_mesh_0::part_1()?]
                .into_iter()
                .flatten()
                .collect(),
        )?,
        service(
            "appconfig",
            [
                super::appconfig_0::part_0()?,
                super::appconfig_0::part_1()?,
                super::appconfig_0::part_2()?,
            ]
            .into_iter()
            .flatten()
            .collect(),
        )?,
        service(
            "appconfigdata",
            [super::appconfigdata_0::part_0()?]
                .into_iter()
                .flatten()
                .collect(),
        )?,
        service(
            "appfabric",
            [super::appfabric_0::part_0()?, super::appfabric_0::part_1()?]
                .into_iter()
                .flatten()
                .collect(),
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
    let model_deferrals = api_gateway::MODEL_DEFERRALS
        .iter()
        .map(|operation| (*operation, crate::overlay::model_defer::deferred()));
    service(
        "api-gateway",
        reviewed
            .into_iter()
            .flatten()
            .chain(model_deferrals)
            .collect(),
    )
}
