use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_configarn_436f6e66696741726e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ConfigArn")) } }
fn convert_dataflowedgelist_44617461666c6f77456467654c697374_16(value: &inventory_core::record::Value) -> Result<Converteddataflowedgelist44617461666c6f77456467654c69737416, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_dataflowedge_44617461666c6f7745646765_12).collect::<Result<Vec<Vec<String>>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DataflowEdgeList")) } }
type Converteddataflowedgelist44617461666c6f77456467654c69737416 = Vec<Vec<String>>;
fn convert_dataflowedge_44617461666c6f7745646765_12(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_configarn_436f6e66696741726e_9).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DataflowEdge")) } }
fn convert_durationinseconds_4475726174696f6e496e5365636f6e6473_17(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("DurationInSeconds")), _ => Err(input_value_error("DurationInSeconds")) } }
fn convert_kmskey_4b6d734b6579_6(value: &inventory_core::record::Value) -> Result<aws_sdk_groundstation::types::KmsKey, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("KmsKey"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 39469 => Ok(aws_sdk_groundstation::types::KmsKey::KmsAliasArn(convert_keyaliasarn_4b6579416c69617341726e_11(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 39470 => Ok(aws_sdk_groundstation::types::KmsKey::KmsAliasName(convert_keyaliasname_4b6579416c6961734e616d65_12(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 39481 => Ok(aws_sdk_groundstation::types::KmsKey::KmsKeyArn(convert_keyarn_4b657941726e_6(value)?)), _ => Err(input_value_error("KmsKey")) } }, _ => Err(input_value_error("KmsKey")) } }
fn convert_keyaliasarn_4b6579416c69617341726e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("KeyAliasArn")) } }
fn convert_keyaliasname_4b6579416c6961734e616d65_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("KeyAliasName")) } }
fn convert_keyarn_4b657941726e_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("KeyArn")) } }
fn convert_positivedurationinseconds_506f7369746976654475726174696f6e496e5365636f6e6473_25(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("PositiveDurationInSeconds")), _ => Err(input_value_error("PositiveDurationInSeconds")) } }
fn convert_rolearn_526f6c6541726e_7(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("RoleArn")) } }
fn convert_safename_536166654e616d65_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SafeName")) } }
fn convert_tagsmap_546167734d6170_7(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("TagsMap")), }; Ok((convert_string_737472696e67_6(&key_value)?, convert_string_737472696e67_6(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagsMap")) } }
fn convert_string_737472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("string")) } }
pub(super) fn convert_create_mission_profile(output: &aws_sdk_groundstation::operation::create_mission_profile::CreateMissionProfileOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(40992).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.mission_profile_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_mission_profile();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[34250, 34251, 35041, 40968, 41185, 46535, 46536, 46936, 47182, 47852];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(34250).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_contact_post_pass_duration_seconds(Some(convert_durationinseconds_4475726174696f6e496e5365636f6e6473_17(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(34251).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_contact_pre_pass_duration_seconds(Some(convert_durationinseconds_4475726174696f6e496e5365636f6e6473_17(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35041).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_dataflow_edges(Some(convert_dataflowedgelist_44617461666c6f77456467654c697374_16(field_value)?)), None => return Err(input_value_error("missing required field dataflowEdges")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40968).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_minimum_viable_contact_duration_seconds(Some(convert_positivedurationinseconds_506f7369746976654475726174696f6e496e5365636f6e6473_25(field_value)?)), None => return Err(input_value_error("missing required field minimumViableContactDurationSeconds")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_safename_536166654e616d65_8(field_value)?)), None => return Err(input_value_error("missing required field name")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46535).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_streams_kms_key(Some(convert_kmskey_4b6d734b6579_6(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46536).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_streams_kms_role(Some(convert_rolearn_526f6c6541726e_7(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tagsmap_546167734d6170_7(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47182).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_telemetry_sink_config_arn(Some(convert_configarn_436f6e66696741726e_9(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47852).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tracking_config_arn(Some(convert_configarn_436f6e66696741726e_9(field_value)?)), None => return Err(input_value_error("missing required field trackingConfigArn")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_mission_profile(&output, &context.exclusions());
    let conversion_ns = inventory_sdk_runtime::duration_ns(conversion_started.elapsed());
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
