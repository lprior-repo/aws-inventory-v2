use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_boolean_426f6f6c65616e_7(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("Boolean")) } }
fn convert_flexcostallocationpolicyid_466c6578436f7374416c6c6f636174696f6e506f6c6963794964_26(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("FlexCostAllocationPolicyId")) } }
fn convert_flexcostallocationversionstoincludelist_466c6578436f7374416c6c6f636174696f6e56657273696f6e73546f496e636c7564654c697374_39(value: &inventory_core::record::Value) -> Result<Vec<i32>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_flexcostallocationpolicyversionnumber_466c6578436f7374416c6c6f636174696f6e506f6c69637956657273696f6e4e756d626572_37).collect::<Result<Vec<i32>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("FlexCostAllocationVersionsToIncludeList")) } }
fn convert_flexcostallocationpolicyversionnumber_466c6578436f7374416c6c6f636174696f6e506f6c69637956657273696f6e4e756d626572_37(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("FlexCostAllocationPolicyVersionNumber")), _ => Err(input_value_error("FlexCostAllocationPolicyVersionNumber")) } }
pub(super) fn convert_get_networking_flex_cost_allocation_policy_versions(output: &aws_sdk_ec2::operation::get_networking_flex_cost_allocation_policy_versions::GetNetworkingFlexCostAllocationPolicyVersionsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(10362).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.fca_policy_versions.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_008::convert_shape_0314(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.get_networking_flex_cost_allocation_policy_versions();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[8393, 10360, 29811];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(8393).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_dry_run(Some(convert_boolean_426f6f6c65616e_7(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10360).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_fca_policy_id(Some(convert_flexcostallocationpolicyid_466c6578436f7374416c6c6f636174696f6e506f6c6963794964_26(field_value)?)), None => return Err(input_value_error("missing required field FcaPolicyId")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29811).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_versions_to_include(Some(convert_flexcostallocationversionstoincludelist_466c6578436f7374416c6c6f636174696f6e56657273696f6e73546f496e636c7564654c697374_39(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_get_networking_flex_cost_allocation_policy_versions(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
