use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_clienttoken_436c69656e74546f6b656e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ClientToken")) } }
fn convert_cloudconnectordescription_436c6f7564436f6e6e6563746f724465736372697074696f6e_25(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("CloudConnectorDescription")) } }
fn convert_displayname_446973706c61794e616d65_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DisplayName")) } }
fn convert_endpointconfig_456e64706f696e74436f6e666967_14(value: &inventory_core::record::Value) -> Result<aws_sdk_iotmanagedintegrations::types::EndpointConfig, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[39543]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_iotmanagedintegrations::types::EndpointConfig::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39543).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_lambda(Some(convert_lambdaconfig_4c616d626461436f6e666967_12(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("EndpointConfig")) } }
fn convert_endpointtype_456e64706f696e7454797065_12(value: &inventory_core::record::Value) -> Result<aws_sdk_iotmanagedintegrations::types::EndpointType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_iotmanagedintegrations::types::EndpointType::from(value.as_str())), _ => Err(input_value_error("EndpointType")) } }
fn convert_lambdaconfig_4c616d626461436f6e666967_12(value: &inventory_core::record::Value) -> Result<aws_sdk_iotmanagedintegrations::types::LambdaConfig, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[31832]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_iotmanagedintegrations::types::LambdaConfig::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(31832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_arn(Some(convert_lambdaarn_4c616d62646141726e_9(field_value)?)), None => return Err(input_value_error("missing required field arn")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("LambdaConfig")) } }
fn convert_lambdaarn_4c616d62646141726e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("LambdaArn")) } }
pub(super) fn convert_create_cloud_connector(output: &aws_sdk_iotmanagedintegrations::operation::create_cloud_connector::CreateCloudConnectorOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_cloud_connector();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[4299, 7534, 9129, 9183, 17136];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4299).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_clienttoken_436c69656e74546f6b656e_11(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_cloudconnectordescription_436c6f7564436f6e6e6563746f724465736372697074696f6e_25(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9129).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_endpoint_config(Some(convert_endpointconfig_456e64706f696e74436f6e666967_14(field_value)?)), None => return Err(input_value_error("missing required field EndpointConfig")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9183).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_endpoint_type(Some(convert_endpointtype_456e64706f696e7454797065_12(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_displayname_446973706c61794e616d65_11(field_value)?)), None => return Err(input_value_error("missing required field Name")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_cloud_connector(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
