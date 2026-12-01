use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_nonblankandlengthconstraintstring_4e6f6e426c616e6b416e644c656e677468436f6e73747261696e74537472696e67_33(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NonBlankAndLengthConstraintString")) } }
fn convert_nonzeroandmaxstring_4e6f6e5a65726f416e644d6178537472696e67_19(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NonZeroAndMaxString")) } }
fn convert_routingstrategy_526f7574696e675374726174656779_15(value: &inventory_core::record::Value) -> Result<aws_sdk_gamelift::types::RoutingStrategy, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[10836, 16371, 28770]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_gamelift::types::RoutingStrategy::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10836).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_fleet_id(Some(convert_fleetid_466c6565744964_7(field_value)?)), None if false => return Err(input_value_error("missing required field FleetId")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16371).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_message(Some(convert_freetext_4672656554657874_8(field_value)?)), None if false => return Err(input_value_error("missing required field Message")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(28770).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_type(Some(convert_routingstrategytype_526f7574696e67537472617465677954797065_19(field_value)?)), None if false => return Err(input_value_error("missing required field Type")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("RoutingStrategy")) } }
fn convert_fleetid_466c6565744964_7(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("FleetId")) } }
fn convert_freetext_4672656554657874_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("FreeText")) } }
fn convert_routingstrategytype_526f7574696e67537472617465677954797065_19(value: &inventory_core::record::Value) -> Result<aws_sdk_gamelift::types::RoutingStrategyType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_gamelift::types::RoutingStrategyType::from(value.as_str())), _ => Err(input_value_error("RoutingStrategyType")) } }
fn convert_taglist_5461674c697374_7(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_gamelift::types::Tag>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_tag_546167_3(value)).collect::<Result<Vec<aws_sdk_gamelift::types::Tag>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagList")) } }
fn convert_tag_546167_3(value: &inventory_core::record::Value) -> Result<aws_sdk_gamelift::types::Tag, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[14138, 29631]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_gamelift::types::Tag::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14138).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_tagkey_5461674b6579_6(field_value)?)), None if true => return Err(input_value_error("missing required field Key")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29631).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_value(Some(convert_tagvalue_54616756616c7565_8(field_value)?)), None if true => return Err(input_value_error("missing required field Value")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("Tag")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
pub(super) fn convert_create_alias(output: &aws_sdk_gamelift::operation::create_alias::CreateAliasOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(935).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.alias.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0000(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_alias();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[7534, 17136, 23068, 27120];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_nonzeroandmaxstring_4e6f6e5a65726f416e644d6178537472696e67_19(field_value)?)), None if false => return Err(input_value_error("missing required field Description")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_nonblankandlengthconstraintstring_4e6f6e426c616e6b416e644c656e677468436f6e73747261696e74537472696e67_33(field_value)?)), None if true => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23068).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_routing_strategy(Some(convert_routingstrategy_526f7574696e675374726174656779_15(field_value)?)), None if true => return Err(input_value_error("missing required field RoutingStrategy")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_taglist_5461674c697374_7(field_value)?)), None if false => return Err(input_value_error("missing required field Tags")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_alias(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
