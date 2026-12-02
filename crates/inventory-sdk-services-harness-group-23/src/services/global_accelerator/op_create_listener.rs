use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_clientaffinity_436c69656e74416666696e697479_14(value: &inventory_core::record::Value) -> Result<aws_sdk_globalaccelerator::types::ClientAffinity, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_globalaccelerator::types::ClientAffinity::from(value.as_str())), _ => Err(input_value_error("ClientAffinity")) } }
fn convert_genericstring_47656e65726963537472696e67_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("GenericString")) } }
fn convert_idempotencytoken_4964656d706f74656e6379546f6b656e_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("IdempotencyToken")) } }
fn convert_portranges_506f727452616e676573_10(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_globalaccelerator::types::PortRange>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_portrange_506f727452616e6765_9).collect::<Result<Vec<aws_sdk_globalaccelerator::types::PortRange>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("PortRanges")) } }
fn convert_portrange_506f727452616e6765_9(value: &inventory_core::record::Value) -> Result<aws_sdk_globalaccelerator::types::PortRange, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[11135, 27986]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_globalaccelerator::types::PortRange::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(11135).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_from_port(Some(convert_portnumber_506f72744e756d626572_10(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27986).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_to_port(Some(convert_portnumber_506f72744e756d626572_10(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("PortRange")) } }
fn convert_portnumber_506f72744e756d626572_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("PortNumber")), _ => Err(input_value_error("PortNumber")) } }
fn convert_protocol_50726f746f636f6c_8(value: &inventory_core::record::Value) -> Result<aws_sdk_globalaccelerator::types::Protocol, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_globalaccelerator::types::Protocol::from(value.as_str())), _ => Err(input_value_error("Protocol")) } }
pub(super) fn convert_create_listener(output: &aws_sdk_globalaccelerator::operation::create_listener::CreateListenerOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(15153).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.listener.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0022(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_listener();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[106, 4232, 12322, 19651, 20405];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(106).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_accelerator_arn(Some(convert_genericstring_47656e65726963537472696e67_13(field_value)?)), None => return Err(input_value_error("missing required field AcceleratorArn")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4232).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_affinity(Some(convert_clientaffinity_436c69656e74416666696e697479_14(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12322).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_idempotency_token(Some(convert_idempotencytoken_4964656d706f74656e6379546f6b656e_16(field_value)?)), None => return Err(input_value_error("missing required field IdempotencyToken")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(19651).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_port_ranges(Some(convert_portranges_506f727452616e676573_10(field_value)?)), None => return Err(input_value_error("missing required field PortRanges")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20405).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_protocol(Some(convert_protocol_50726f746f636f6c_8(field_value)?)), None => return Err(input_value_error("missing required field Protocol")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_listener(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
