use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_clusternetworksettingscreaterequest_436c75737465724e6574776f726b53657474696e677343726561746552657175657374_35(value: &inventory_core::record::Value) -> Result<aws_sdk_medialive::types::ClusterNetworkSettingsCreateRequest, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[7207, 13401]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_medialive::types::ClusterNetworkSettingsCreateRequest::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7207).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_default_route(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(13401).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_interface_mappings(Some(convert_listofinterfacemappingcreaterequest_5f5f6c6973744f66496e746572666163654d617070696e6743726561746552657175657374_37(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ClusterNetworkSettingsCreateRequest")) } }
fn convert_clustertype_436c757374657254797065_11(value: &inventory_core::record::Value) -> Result<aws_sdk_medialive::types::ClusterType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_medialive::types::ClusterType::from(value.as_str())), _ => Err(input_value_error("ClusterType")) } }
fn convert_tags_54616773_4(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("Tags")), }; Ok((convert_string_5f5f737472696e67_8(&key_value)?, convert_string_5f5f737472696e67_8(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("Tags")) } }
fn convert_listofinterfacemappingcreaterequest_5f5f6c6973744f66496e746572666163654d617070696e6743726561746552657175657374_37(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_medialive::types::InterfaceMappingCreateRequest>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_interfacemappingcreaterequest_496e746572666163654d617070696e6743726561746552657175657374_29).collect::<Result<Vec<aws_sdk_medialive::types::InterfaceMappingCreateRequest>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("__listOfInterfaceMappingCreateRequest")) } }
fn convert_interfacemappingcreaterequest_496e746572666163654d617070696e6743726561746552657175657374_29(value: &inventory_core::record::Value) -> Result<aws_sdk_medialive::types::InterfaceMappingCreateRequest, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[15398, 17275]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_medialive::types::InterfaceMappingCreateRequest::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15398).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_logical_interface_name(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17275).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_network_id(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("InterfaceMappingCreateRequest")) } }
fn convert_string_5f5f737472696e67_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("__string")) } }
pub(super) fn convert_create_cluster(output: &aws_sdk_medialive::operation::create_cluster::CreateClusterOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1663).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.arn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(4022).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.channel_ids.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_016::convert_shape_0696(member, 0)?)));
    }
    let field_id = inventory_core::record::FieldId::new(4477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.cluster_type.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_003::convert_shape_0107(member, 0)?)));
    }
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(13274).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.instance_role_arn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.name.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(17347).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.network_settings.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_002::convert_shape_0105(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_002::convert_shape_0106(member, 0)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_cluster();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[4477, 13274, 17136, 17347, 21966, 27120];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_cluster_type(Some(convert_clustertype_436c757374657254797065_11(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(13274).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_instance_role_arn(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17347).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_network_settings(Some(convert_clusternetworksettingscreaterequest_436c75737465724e6574776f726b53657474696e677343726561746552657175657374_35(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(21966).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_request_id(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tags_54616773_4(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_cluster(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
