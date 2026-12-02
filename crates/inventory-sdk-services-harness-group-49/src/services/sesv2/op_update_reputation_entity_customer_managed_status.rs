use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_reputationentityreference_52657075746174696f6e456e746974795265666572656e6365_25(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ReputationEntityReference")) } }
fn convert_reputationentitytype_52657075746174696f6e456e7469747954797065_20(value: &inventory_core::record::Value) -> Result<aws_sdk_sesv2::types::ReputationEntityType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_sesv2::types::ReputationEntityType::from(value.as_str())), _ => Err(input_value_error("ReputationEntityType")) } }
fn convert_sendingstatus_53656e64696e67537461747573_13(value: &inventory_core::record::Value) -> Result<aws_sdk_sesv2::types::SendingStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_sesv2::types::SendingStatus::from(value.as_str())), _ => Err(input_value_error("SendingStatus")) } }
pub(super) fn convert_update_reputation_entity_customer_managed_status() -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let fields = std::collections::BTreeMap::new();
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.update_reputation_entity_customer_managed_status();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[21944, 21945, 24337];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(21944).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_reputation_entity_reference(Some(convert_reputationentityreference_52657075746174696f6e456e746974795265666572656e6365_25(field_value)?)), None => return Err(input_value_error("missing required field ReputationEntityReference")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(21945).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_reputation_entity_type(Some(convert_reputationentitytype_52657075746174696f6e456e7469747954797065_20(field_value)?)), None => return Err(input_value_error("missing required field ReputationEntityType")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24337).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sending_status(Some(convert_sendingstatus_53656e64696e67537461747573_13(field_value)?)), None => return Err(input_value_error("missing required field SendingStatus")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_update_reputation_entity_customer_managed_status();
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
