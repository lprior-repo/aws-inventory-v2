use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_aliasdescription_416c6961734465736372697074696f6e_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AliasDescription")) } }
fn convert_characterrestrictedname_436861726163746572526573747269637465644e616d65_23(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("CharacterRestrictedName")) } }
fn convert_routingconfigurationlist_526f7574696e67436f6e66696775726174696f6e4c697374_24(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_sfn::types::RoutingConfigurationListItem>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_routingconfigurationlistitem_526f7574696e67436f6e66696775726174696f6e4c6973744974656d_28).collect::<Result<Vec<aws_sdk_sfn::types::RoutingConfigurationListItem>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("RoutingConfigurationList")) } }
fn convert_routingconfigurationlistitem_526f7574696e67436f6e66696775726174696f6e4c6973744974656d_28(value: &inventory_core::record::Value) -> Result<aws_sdk_sfn::types::RoutingConfigurationListItem, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[46319, 48891]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_sfn::types::RoutingConfigurationListItem::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46319).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_state_machine_version_arn(Some(convert_arn_41726e_3(field_value)?)), None => return Err(input_value_error("missing required field stateMachineVersionArn")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48891).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_weight(Some(convert_versionweight_56657273696f6e576569676874_13(field_value)?)), None => return Err(input_value_error("missing required field weight")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("RoutingConfigurationListItem")) } }
fn convert_arn_41726e_3(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Arn")) } }
fn convert_versionweight_56657273696f6e576569676874_13(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("VersionWeight")), _ => Err(input_value_error("VersionWeight")) } }
pub(super) fn convert_create_state_machine_alias(output: &aws_sdk_sfn::operation::create_state_machine_alias::CreateStateMachineAliasOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(34570).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.creation_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0000(member, 0)?)));
    }
    let field_id = inventory_core::record::FieldId::new(46315).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.state_machine_alias_arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_state_machine_alias();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[35469, 41185, 44671];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_aliasdescription_416c6961734465736372697074696f6e_16(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_characterrestrictedname_436861726163746572526573747269637465644e616d65_23(field_value)?)), None => return Err(input_value_error("missing required field name")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44671).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_routing_configuration(Some(convert_routingconfigurationlist_526f7574696e67436f6e66696775726174696f6e4c697374_24(field_value)?)), None => return Err(input_value_error("missing required field routingConfiguration")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_state_machine_alias(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
