use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_environmentaccountconnectionrequesteraccounttype_456e7669726f6e6d656e744163636f756e74436f6e6e656374696f6e5265717565737465724163636f756e7454797065_48(value: &inventory_core::record::Value) -> Result<aws_sdk_proton::types::EnvironmentAccountConnectionRequesterAccountType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_proton::types::EnvironmentAccountConnectionRequesterAccountType::from(value.as_str())), _ => Err(input_value_error("EnvironmentAccountConnectionRequesterAccountType")) } }
fn convert_environmentaccountconnectionstatuslist_456e7669726f6e6d656e744163636f756e74436f6e6e656374696f6e5374617475734c697374_38(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_proton::types::EnvironmentAccountConnectionStatus>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_environmentaccountconnectionstatus_456e7669726f6e6d656e744163636f756e74436f6e6e656374696f6e537461747573_34).collect::<Result<Vec<aws_sdk_proton::types::EnvironmentAccountConnectionStatus>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("EnvironmentAccountConnectionStatusList")) } }
fn convert_environmentaccountconnectionstatus_456e7669726f6e6d656e744163636f756e74436f6e6e656374696f6e537461747573_34(value: &inventory_core::record::Value) -> Result<aws_sdk_proton::types::EnvironmentAccountConnectionStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_proton::types::EnvironmentAccountConnectionStatus::from(value.as_str())), _ => Err(input_value_error("EnvironmentAccountConnectionStatus")) } }
fn convert_maxpageresults_4d617850616765526573756c7473_14(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxPageResults")), _ => Err(input_value_error("MaxPageResults")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
fn convert_resourcename_5265736f757263654e616d65_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceName")) } }
pub(super) fn convert_list_environment_account_connections(output: &aws_sdk_proton::operation::list_environment_account_connections::ListEnvironmentAccountConnectionsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(36416).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.environment_account_connections;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0005(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


#[expect(deprecated, reason = "AWS marks this API deprecated; inventory still exercises it")]
pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_environment_account_connections();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[36437, 40582, 41342, 44132, 46390];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(36437).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_environment_name(Some(convert_resourcename_5265736f757263654e616d65_12(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxpageresults_4d617850616765526573756c7473_14(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44132).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_requested_by(Some(convert_environmentaccountconnectionrequesteraccounttype_456e7669726f6e6d656e744163636f756e74436f6e6e656374696f6e5265717565737465724163636f756e7454797065_48(field_value)?)), None => return Err(input_value_error("missing required field requestedBy")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46390).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_statuses(Some(convert_environmentaccountconnectionstatuslist_456e7669726f6e6d656e744163636f756e74436f6e6e656374696f6e5374617475734c697374_38(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_environment_account_connections(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
