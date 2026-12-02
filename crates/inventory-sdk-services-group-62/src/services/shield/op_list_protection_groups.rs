use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_inclusionprotectiongroupfilters_496e636c7573696f6e50726f74656374696f6e47726f757046696c74657273_31(value: &inventory_core::record::Value) -> Result<aws_sdk_shield::types::InclusionProtectionGroupFilters, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[864, 19023, 20393, 22468]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_shield::types::InclusionProtectionGroupFilters::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(864).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_aggregations(Some(convert_protectiongroupaggregationfilters_50726f74656374696f6e47726f75704167677265676174696f6e46696c74657273_33(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(19023).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_patterns(Some(convert_protectiongrouppatternfilters_50726f74656374696f6e47726f75705061747465726e46696c74657273_29(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20393).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_protection_group_ids(Some(convert_protectiongroupidfilters_50726f74656374696f6e47726f7570496446696c74657273_24(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(22468).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_resource_types(Some(convert_protectedresourcetypefilters_50726f7465637465645265736f757263655479706546696c74657273_28(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("InclusionProtectionGroupFilters")) } }
fn convert_maxresults_4d6178526573756c7473_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResults")), _ => Err(input_value_error("MaxResults")) } }
fn convert_protectedresourcetypefilters_50726f7465637465645265736f757263655479706546696c74657273_28(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_shield::types::ProtectedResourceType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_protectedresourcetype_50726f7465637465645265736f7572636554797065_21).collect::<Result<Vec<aws_sdk_shield::types::ProtectedResourceType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ProtectedResourceTypeFilters")) } }
fn convert_protectedresourcetype_50726f7465637465645265736f7572636554797065_21(value: &inventory_core::record::Value) -> Result<aws_sdk_shield::types::ProtectedResourceType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_shield::types::ProtectedResourceType::from(value.as_str())), _ => Err(input_value_error("ProtectedResourceType")) } }
fn convert_protectiongroupaggregationfilters_50726f74656374696f6e47726f75704167677265676174696f6e46696c74657273_33(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_shield::types::ProtectionGroupAggregation>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_protectiongroupaggregation_50726f74656374696f6e47726f75704167677265676174696f6e_26).collect::<Result<Vec<aws_sdk_shield::types::ProtectionGroupAggregation>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ProtectionGroupAggregationFilters")) } }
fn convert_protectiongroupaggregation_50726f74656374696f6e47726f75704167677265676174696f6e_26(value: &inventory_core::record::Value) -> Result<aws_sdk_shield::types::ProtectionGroupAggregation, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_shield::types::ProtectionGroupAggregation::from(value.as_str())), _ => Err(input_value_error("ProtectionGroupAggregation")) } }
fn convert_protectiongroupidfilters_50726f74656374696f6e47726f7570496446696c74657273_24(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_protectiongroupid_50726f74656374696f6e47726f75704964_17).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ProtectionGroupIdFilters")) } }
fn convert_protectiongroupid_50726f74656374696f6e47726f75704964_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ProtectionGroupId")) } }
fn convert_protectiongrouppatternfilters_50726f74656374696f6e47726f75705061747465726e46696c74657273_29(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_shield::types::ProtectionGroupPattern>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_protectiongrouppattern_50726f74656374696f6e47726f75705061747465726e_22).collect::<Result<Vec<aws_sdk_shield::types::ProtectionGroupPattern>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ProtectionGroupPatternFilters")) } }
fn convert_protectiongrouppattern_50726f74656374696f6e47726f75705061747465726e_22(value: &inventory_core::record::Value) -> Result<aws_sdk_shield::types::ProtectionGroupPattern, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_shield::types::ProtectionGroupPattern::from(value.as_str())), _ => Err(input_value_error("ProtectionGroupPattern")) } }
fn convert_token_546f6b656e_5(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Token")) } }
pub(super) fn convert_list_protection_groups(output: &aws_sdk_shield::operation::list_protection_groups::ListProtectionGroupsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(20395).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.protection_groups;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0017(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_protection_groups();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[12805, 16053, 17477];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12805).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_inclusion_filters(Some(convert_inclusionprotectiongroupfilters_496e636c7573696f6e50726f74656374696f6e47726f757046696c74657273_31(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresults_4d6178526573756c7473_10(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_token_546f6b656e_5(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_protection_groups(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
