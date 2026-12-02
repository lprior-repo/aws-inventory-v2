use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_globalinferencegatewayidentifier_476c6f62616c496e666572656e6365476174657761794964656e746966696572_32(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("GlobalInferenceGatewayIdentifier")) } }
fn convert_globalinferencegatewaymaxresults_476c6f62616c496e666572656e6365476174657761794d6178526573756c7473_32(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("GlobalInferenceGatewayMaxResults")), _ => Err(input_value_error("GlobalInferenceGatewayMaxResults")) } }
fn convert_globalinferencegatewaymemberfilters_476c6f62616c496e666572656e6365476174657761794d656d62657246696c74657273_35(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_sagemaker::types::GlobalInferenceGatewayMemberFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_globalinferencegatewaymemberfilter_476c6f62616c496e666572656e6365476174657761794d656d62657246696c746572_34).collect::<Result<Vec<aws_sdk_sagemaker::types::GlobalInferenceGatewayMemberFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("GlobalInferenceGatewayMemberFilters")) } }
fn convert_globalinferencegatewaymemberfilter_476c6f62616c496e666572656e6365476174657761794d656d62657246696c746572_34(value: &inventory_core::record::Value) -> Result<aws_sdk_sagemaker::types::GlobalInferenceGatewayMemberFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[17136, 29631]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_sagemaker::types::GlobalInferenceGatewayMemberFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_globalinferencegatewaymemberfiltername_476c6f62616c496e666572656e6365476174657761794d656d62657246696c7465724e616d65_38(field_value)?)), None => return Err(input_value_error("missing required field Name")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29631).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_value(Some(convert_globalinferencegatewaymemberfiltervalue_476c6f62616c496e666572656e6365476174657761794d656d62657246696c74657256616c7565_39(field_value)?)), None => return Err(input_value_error("missing required field Value")), }; Ok(builder.build()) }, _ => Err(input_value_error("GlobalInferenceGatewayMemberFilter")) } }
fn convert_globalinferencegatewaymemberfiltername_476c6f62616c496e666572656e6365476174657761794d656d62657246696c7465724e616d65_38(value: &inventory_core::record::Value) -> Result<aws_sdk_sagemaker::types::GlobalInferenceGatewayMemberFilterName, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_sagemaker::types::GlobalInferenceGatewayMemberFilterName::from(value.as_str())), _ => Err(input_value_error("GlobalInferenceGatewayMemberFilterName")) } }
fn convert_globalinferencegatewaymemberfiltervalue_476c6f62616c496e666572656e6365476174657761794d656d62657246696c74657256616c7565_39(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("GlobalInferenceGatewayMemberFilterValue")) } }
fn convert_globalinferencegatewaynexttoken_476c6f62616c496e666572656e6365476174657761794e657874546f6b656e_31(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("GlobalInferenceGatewayNextToken")) } }
pub(super) fn convert_list_inference_gateways(output: &aws_sdk_sagemaker::operation::list_inference_gateways::ListInferenceGatewaysOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(49439).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.inference_gateway_summaries.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_003::convert_shape_0139(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_inference_gateways();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[10655, 12330, 16053, 17477];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_globalinferencegatewaymemberfilters_476c6f62616c496e666572656e6365476174657761794d656d62657246696c74657273_35(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12330).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_identifier(Some(convert_globalinferencegatewayidentifier_476c6f62616c496e666572656e6365476174657761794964656e746966696572_32(field_value)?)), None => return Err(input_value_error("missing required field Identifier")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_globalinferencegatewaymaxresults_476c6f62616c496e666572656e6365476174657761794d6178526573756c7473_32(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_globalinferencegatewaynexttoken_476c6f62616c496e666572656e6365476174657761794e657874546f6b656e_31(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_inference_gateways(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
