use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_maxrecordsizeinkib_4d61785265636f726453697a65496e4b6942_18(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxRecordSizeInKiB")), _ => Err(input_value_error("MaxRecordSizeInKiB")) } }
fn convert_naturalintegerobject_4e61747572616c496e74656765724f626a656374_20(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("NaturalIntegerObject")), _ => Err(input_value_error("NaturalIntegerObject")) } }
fn convert_positiveintegerobject_506f736974697665496e74656765724f626a656374_21(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("PositiveIntegerObject")), _ => Err(input_value_error("PositiveIntegerObject")) } }
fn convert_recorddistributionstrategy_5265636f7264446973747269627574696f6e5374726174656779_26(value: &inventory_core::record::Value) -> Result<aws_sdk_kinesis::types::RecordDistributionStrategy, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_kinesis::types::RecordDistributionStrategy::from(value.as_str())), _ => Err(input_value_error("RecordDistributionStrategy")) } }
fn convert_streammodedetails_53747265616d4d6f646544657461696c73_17(value: &inventory_core::record::Value) -> Result<aws_sdk_kinesis::types::StreamModeDetails, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[26429]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_kinesis::types::StreamModeDetails::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26429).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_stream_mode(Some(convert_streammode_53747265616d4d6f6465_10(field_value)?)), None => return Err(input_value_error("missing required field StreamMode")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("StreamModeDetails")) } }
fn convert_streammode_53747265616d4d6f6465_10(value: &inventory_core::record::Value) -> Result<aws_sdk_kinesis::types::StreamMode, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_kinesis::types::StreamMode::from(value.as_str())), _ => Err(input_value_error("StreamMode")) } }
fn convert_streamname_53747265616d4e616d65_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StreamName")) } }
fn convert_tagmap_5461674d6170_6(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("TagMap")), }; Ok((convert_tagkey_5461674b6579_6(&key_value)?, convert_tagvalue_54616756616c7565_8(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagMap")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
pub(super) fn convert_create_stream() -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let fields = std::collections::BTreeMap::new();
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_stream();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[16046, 21176, 24714, 26430, 26431, 27120, 30224];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16046).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_record_size_in_kib(Some(convert_maxrecordsizeinkib_4d61785265636f726453697a65496e4b6942_18(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(21176).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_record_distribution_strategy(Some(convert_recorddistributionstrategy_5265636f7264446973747269627574696f6e5374726174656779_26(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24714).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_shard_count(Some(convert_positiveintegerobject_506f736974697665496e74656765724f626a656374_21(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26430).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_stream_mode_details(Some(convert_streammodedetails_53747265616d4d6f646544657461696c73_17(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26431).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_stream_name(Some(convert_streamname_53747265616d4e616d65_10(field_value)?)), None => return Err(input_value_error("missing required field StreamName")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tagmap_5461674d6170_6(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30224).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_warm_throughput_mibps(Some(convert_naturalintegerobject_4e61747572616c496e74656765724f626a656374_20(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_stream();
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
