use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_policyusagetype_506f6c696379557361676554797065_15(value: &inventory_core::record::Value) -> Result<aws_sdk_iam::types::PolicyUsageType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_iam::types::PolicyUsageType::from(value.as_str())), _ => Err(input_value_error("PolicyUsageType")) } }
fn convert_booleantype_626f6f6c65616e54797065_11(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("booleanType")) } }
fn convert_markertype_6d61726b657254797065_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("markerType")) } }
fn convert_maxitemstype_6d61784974656d7354797065_12(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("maxItemsType")), _ => Err(input_value_error("maxItemsType")) } }
fn convert_policypathtype_706f6c6963795061746854797065_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("policyPathType")) } }
fn convert_policyscopetype_706f6c69637953636f706554797065_15(value: &inventory_core::record::Value) -> Result<aws_sdk_iam::types::PolicyScopeType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_iam::types::PolicyScopeType::from(value.as_str())), _ => Err(input_value_error("policyScopeType")) } }
pub(super) fn convert_list_policies(output: &aws_sdk_iam::operation::list_policies::ListPoliciesOutput, exclusions: &inventory_core::record::MemberExclusions, presence: &inventory_sdk_runtime::WirePresence) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    if presence.contains("IsTruncated") {
        let field_id = inventory_core::record::FieldId::new(13838).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
        if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
            let member = &output.is_truncated;
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_001::convert_shape_0029(member, 0)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15756).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.marker.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(19534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.policies.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_001::convert_shape_0037(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_policies();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[15756, 15984, 18106, 19012, 19600, 23879];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15756).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_marker(Some(convert_markertype_6d61726b657254797065_10(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15984).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_items(Some(convert_maxitemstype_6d61784974656d7354797065_12(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18106).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_only_attached(Some(convert_booleantype_626f6f6c65616e54797065_11(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(19012).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_path_prefix(Some(convert_policypathtype_706f6c6963795061746854797065_14(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(19600).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_policy_usage_filter(Some(convert_policyusagetype_506f6c696379557361676554797065_15(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23879).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_scope(Some(convert_policyscopetype_706f6c69637953636f706554797065_15(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let (presence, presence_interceptor) = inventory_sdk_runtime::wire_presence(inventory_sdk_runtime::WireProtocol::QueryXml, &["IsTruncated"]);
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).interceptor(presence_interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_policies(&output, &context.exclusions(), &presence);
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
