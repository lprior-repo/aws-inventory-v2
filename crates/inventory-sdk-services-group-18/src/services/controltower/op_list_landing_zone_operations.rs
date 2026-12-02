use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_landingzoneoperationfilter_4c616e64696e675a6f6e654f7065726174696f6e46696c746572_26(value: &inventory_core::record::Value) -> Result<aws_sdk_controltower::types::LandingZoneOperationFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[46390, 48050]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_controltower::types::LandingZoneOperationFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46390).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_statuses(Some(convert_landingzoneoperationstatuses_4c616e64696e675a6f6e654f7065726174696f6e5374617475736573_28(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48050).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_types(Some(convert_landingzoneoperationtypes_4c616e64696e675a6f6e654f7065726174696f6e5479706573_25(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("LandingZoneOperationFilter")) } }
fn convert_landingzoneoperationstatuses_4c616e64696e675a6f6e654f7065726174696f6e5374617475736573_28(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_controltower::types::LandingZoneOperationStatus>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_landingzoneoperationstatus_4c616e64696e675a6f6e654f7065726174696f6e537461747573_26).collect::<Result<Vec<aws_sdk_controltower::types::LandingZoneOperationStatus>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("LandingZoneOperationStatuses")) } }
fn convert_landingzoneoperationstatus_4c616e64696e675a6f6e654f7065726174696f6e537461747573_26(value: &inventory_core::record::Value) -> Result<aws_sdk_controltower::types::LandingZoneOperationStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_controltower::types::LandingZoneOperationStatus::from(value.as_str())), _ => Err(input_value_error("LandingZoneOperationStatus")) } }
fn convert_landingzoneoperationtypes_4c616e64696e675a6f6e654f7065726174696f6e5479706573_25(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_controltower::types::LandingZoneOperationType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_landingzoneoperationtype_4c616e64696e675a6f6e654f7065726174696f6e54797065_24).collect::<Result<Vec<aws_sdk_controltower::types::LandingZoneOperationType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("LandingZoneOperationTypes")) } }
fn convert_landingzoneoperationtype_4c616e64696e675a6f6e654f7065726174696f6e54797065_24(value: &inventory_core::record::Value) -> Result<aws_sdk_controltower::types::LandingZoneOperationType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_controltower::types::LandingZoneOperationType::from(value.as_str())), _ => Err(input_value_error("LandingZoneOperationType")) } }
fn convert_listlandingzoneoperationsmaxresults_4c6973744c616e64696e675a6f6e654f7065726174696f6e734d6178526573756c7473_35(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("ListLandingZoneOperationsMaxResults")), _ => Err(input_value_error("ListLandingZoneOperationsMaxResults")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
pub(super) fn convert_list_landing_zone_operations(output: &aws_sdk_controltower::operation::list_landing_zone_operations::ListLandingZoneOperationsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(39589).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.landing_zone_operations;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0023(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_landing_zone_operations();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[37248, 40582, 41342];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37248).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter(Some(convert_landingzoneoperationfilter_4c616e64696e675a6f6e654f7065726174696f6e46696c746572_26(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_listlandingzoneoperationsmaxresults_4c6973744c616e64696e675a6f6e654f7065726174696f6e734d6178526573756c7473_35(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_string_537472696e67_6(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_landing_zone_operations(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
