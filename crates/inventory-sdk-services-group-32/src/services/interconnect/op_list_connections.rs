use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_attachpoint_417474616368506f696e74_11(value: &inventory_core::record::Value) -> Result<aws_sdk_interconnect::types::AttachPoint, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("AttachPoint"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 31832 => Ok(aws_sdk_interconnect::types::AttachPoint::Arn(convert_amazonresourcename_416d617a6f6e5265736f757263654e616d65_18(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 35654 => Ok(aws_sdk_interconnect::types::AttachPoint::DirectConnectGateway(convert_directconnectgatewayattachpoint_446972656374436f6e6e65637447617465776179417474616368506f696e74_31(value)?)), _ => Err(input_value_error("AttachPoint")) } }, _ => Err(input_value_error("AttachPoint")) } }
fn convert_amazonresourcename_416d617a6f6e5265736f757263654e616d65_18(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AmazonResourceName")) } }
fn convert_connectionstate_436f6e6e656374696f6e5374617465_15(value: &inventory_core::record::Value) -> Result<aws_sdk_interconnect::types::ConnectionState, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_interconnect::types::ConnectionState::from(value.as_str())), _ => Err(input_value_error("ConnectionState")) } }
fn convert_directconnectgatewayattachpoint_446972656374436f6e6e65637447617465776179417474616368506f696e74_31(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DirectConnectGatewayAttachPoint")) } }
fn convert_environmentid_456e7669726f6e6d656e744964_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("EnvironmentId")) } }
fn convert_maxresults_4d6178526573756c7473_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResults")), _ => Err(input_value_error("MaxResults")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
fn convert_provider_50726f7669646572_8(value: &inventory_core::record::Value) -> Result<aws_sdk_interconnect::types::Provider, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("Provider"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 33565 => Ok(aws_sdk_interconnect::types::Provider::CloudServiceProvider(convert_cloudserviceprovider_436c6f75645365727669636550726f7669646572_20(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 39669 => Ok(aws_sdk_interconnect::types::Provider::LastMileProvider(convert_lastmileprovider_4c6173744d696c6550726f7669646572_16(value)?)), _ => Err(input_value_error("Provider")) } }, _ => Err(input_value_error("Provider")) } }
fn convert_cloudserviceprovider_436c6f75645365727669636550726f7669646572_20(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("CloudServiceProvider")) } }
fn convert_lastmileprovider_4c6173744d696c6550726f7669646572_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("LastMileProvider")) } }
pub(super) fn convert_list_connections(output: &aws_sdk_interconnect::operation::list_connections::ListConnectionsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(34151).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.connections.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0009(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_connections();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[32100, 36434, 40582, 41342, 43137, 46304];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32100).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_attach_point(Some(convert_attachpoint_417474616368506f696e74_11(field_value)?)), None if false => return Err(input_value_error("missing required field attachPoint")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(36434).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_environment_id(Some(convert_environmentid_456e7669726f6e6d656e744964_13(field_value)?)), None if false => return Err(input_value_error("missing required field environmentId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresults_4d6178526573756c7473_10(field_value)?)), None if false => return Err(input_value_error("missing required field maxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None if false => return Err(input_value_error("missing required field nextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43137).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_provider(Some(convert_provider_50726f7669646572_8(field_value)?)), None if false => return Err(input_value_error("missing required field provider")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46304).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_state(Some(convert_connectionstate_436f6e6e656374696f6e5374617465_15(field_value)?)), None if false => return Err(input_value_error("missing required field state")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_connections(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
