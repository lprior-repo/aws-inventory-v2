use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_long_4c6f6e67_4(value: &inventory_core::record::Value) -> Result<i64, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i64>::try_from(*value).map_err(|_| input_value_error("Long")), _ => Err(input_value_error("Long")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_usagelimitbreachaction_55736167654c696d6974427265616368416374696f6e_22(value: &inventory_core::record::Value) -> Result<aws_sdk_redshiftserverless::types::UsageLimitBreachAction, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_redshiftserverless::types::UsageLimitBreachAction::from(value.as_str())), _ => Err(input_value_error("UsageLimitBreachAction")) } }
fn convert_usagelimitperiod_55736167654c696d6974506572696f64_16(value: &inventory_core::record::Value) -> Result<aws_sdk_redshiftserverless::types::UsageLimitPeriod, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_redshiftserverless::types::UsageLimitPeriod::from(value.as_str())), _ => Err(input_value_error("UsageLimitPeriod")) } }
fn convert_usagelimitusagetype_55736167654c696d6974557361676554797065_19(value: &inventory_core::record::Value) -> Result<aws_sdk_redshiftserverless::types::UsageLimitUsageType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_redshiftserverless::types::UsageLimitUsageType::from(value.as_str())), _ => Err(input_value_error("UsageLimitUsageType")) } }
pub(super) fn convert_create_usage_limit(output: &aws_sdk_redshiftserverless::operation::create_usage_limit::CreateUsageLimitOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(48270).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.usage_limit.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0036(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_usage_limit();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[31512, 32915, 42417, 44249, 48286];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(31512).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_amount(Some(convert_long_4c6f6e67_4(field_value)?)), None => return Err(input_value_error("missing required field amount")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32915).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_breach_action(Some(convert_usagelimitbreachaction_55736167654c696d6974427265616368416374696f6e_22(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42417).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_period(Some(convert_usagelimitperiod_55736167654c696d6974506572696f64_16(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44249).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_resource_arn(Some(convert_string_537472696e67_6(field_value)?)), None => return Err(input_value_error("missing required field resourceArn")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48286).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_usage_type(Some(convert_usagelimitusagetype_55736167654c696d6974557361676554797065_19(field_value)?)), None => return Err(input_value_error("missing required field usageType")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_usage_limit(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
