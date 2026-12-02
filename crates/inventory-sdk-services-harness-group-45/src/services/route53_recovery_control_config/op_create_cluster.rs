use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_networktype_4e6574776f726b54797065_11(value: &inventory_core::record::Value) -> Result<aws_sdk_route53recoverycontrolconfig::types::NetworkType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_route53recoverycontrolconfig::types::NetworkType::from(value.as_str())), _ => Err(input_value_error("NetworkType")) } }
fn convert_mapof_stringmin0max256patterns_5f5f6d61704f665f5f737472696e674d696e304d61783235365061747465726e53_33(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("__mapOf__stringMin0Max256PatternS")), }; Ok((convert_string_5f5f737472696e67_8(&key_value)?, convert_stringmin0max256patterns_5f5f737472696e674d696e304d61783235365061747465726e53_26(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("__mapOf__stringMin0Max256PatternS")) } }
fn convert_string_5f5f737472696e67_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("__string")) } }
fn convert_stringmin0max256patterns_5f5f737472696e674d696e304d61783235365061747465726e53_26(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("__stringMin0Max256PatternS")) } }
fn convert_stringmin1max64patterns_5f5f737472696e674d696e314d617836345061747465726e53_25(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("__stringMin1Max64PatternS")) } }
pub(super) fn convert_create_cluster(output: &aws_sdk_route53recoverycontrolconfig::operation::create_cluster::CreateClusterOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(4412).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.cluster.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0001(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_cluster();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[4299, 4441, 17356, 27120];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4299).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_stringmin1max64patterns_5f5f737472696e674d696e314d617836345061747465726e53_25(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4441).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_cluster_name(Some(convert_stringmin1max64patterns_5f5f737472696e674d696e314d617836345061747465726e53_25(field_value)?)), None => return Err(input_value_error("missing required field ClusterName")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17356).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_network_type(Some(convert_networktype_4e6574776f726b54797065_11(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_mapof_stringmin0max256patterns_5f5f6d61704f665f5f737472696e674d696e304d61783235365061747465726e53_33(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_cluster(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
