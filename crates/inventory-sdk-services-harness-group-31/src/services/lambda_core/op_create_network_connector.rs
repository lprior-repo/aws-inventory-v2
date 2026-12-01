use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_clienttokenstring_436c69656e74546f6b656e537472696e67_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ClientTokenString")) } }
fn convert_networkconnectorconfiguration_4e6574776f726b436f6e6e6563746f72436f6e66696775726174696f6e_29(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdacore::types::NetworkConnectorConfiguration, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("NetworkConnectorConfiguration"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 30082 => Ok(aws_sdk_lambdacore::types::NetworkConnectorConfiguration::VpcEgressConfiguration(convert_networkconnectorvpcegressconfiguration_4e6574776f726b436f6e6e6563746f72567063456772657373436f6e66696775726174696f6e_38(value)?)), _ => Err(input_value_error("NetworkConnectorConfiguration")) } }, _ => Err(input_value_error("NetworkConnectorConfiguration")) } }
fn convert_networkconnectorname_4e6574776f726b436f6e6e6563746f724e616d65_20(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NetworkConnectorName")) } }
fn convert_networkconnectorrolearn_4e6574776f726b436f6e6e6563746f72526f6c6541726e_23(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NetworkConnectorRoleArn")) } }
fn convert_networkconnectortags_4e6574776f726b436f6e6e6563746f7254616773_20(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("NetworkConnectorTags")), }; Ok((convert_networkconnectortagkey_4e6574776f726b436f6e6e6563746f725461674b6579_22(&key_value)?, convert_networkconnectortagvalue_4e6574776f726b436f6e6e6563746f7254616756616c7565_24(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("NetworkConnectorTags")) } }
fn convert_networkconnectortagkey_4e6574776f726b436f6e6e6563746f725461674b6579_22(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NetworkConnectorTagKey")) } }
fn convert_networkconnectortagvalue_4e6574776f726b436f6e6e6563746f7254616756616c7565_24(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NetworkConnectorTagValue")) } }
fn convert_networkconnectorvpcegressconfiguration_4e6574776f726b436f6e6e6563746f72567063456772657373436f6e66696775726174696f6e_38(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdacore::types::NetworkConnectorVpcEgressConfiguration, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[1796, 17337, 24131, 26617, 49324]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lambdacore::types::NetworkConnectorVpcEgressConfiguration::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1796).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_associated_compute_resource_types(Some(convert_associatedcomputeresourcetypeslist_4173736f636961746564436f6d707574655265736f7572636554797065734c697374_34(field_value)?)), None if false => return Err(input_value_error("missing required field AssociatedComputeResourceTypes")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17337).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_network_protocol(Some(convert_networkprotocol_4e6574776f726b50726f746f636f6c_15(field_value)?)), None if false => return Err(input_value_error("missing required field NetworkProtocol")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24131).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_security_group_ids(Some(convert_networkconnectorsecuritygroupids_4e6574776f726b436f6e6e6563746f72536563757269747947726f7570496473_32(field_value)?)), None if false => return Err(input_value_error("missing required field SecurityGroupIds")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26617).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_subnet_ids(Some(convert_networkconnectorsubnetids_4e6574776f726b436f6e6e6563746f725375626e6574496473_25(field_value)?)), None if false => return Err(input_value_error("missing required field SubnetIds")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(49324).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_elastic_ip_configuration(Some(convert_elasticipconfiguration_456c61737469634970436f6e66696775726174696f6e_22(field_value)?)), None if false => return Err(input_value_error("missing required field ElasticIpConfiguration")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("NetworkConnectorVpcEgressConfiguration")) } }
fn convert_associatedcomputeresourcetypeslist_4173736f636961746564436f6d707574655265736f7572636554797065734c697374_34(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_lambdacore::types::ComputeResourceType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_computeresourcetype_436f6d707574655265736f7572636554797065_19(value)).collect::<Result<Vec<aws_sdk_lambdacore::types::ComputeResourceType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("AssociatedComputeResourceTypesList")) } }
fn convert_computeresourcetype_436f6d707574655265736f7572636554797065_19(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdacore::types::ComputeResourceType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lambdacore::types::ComputeResourceType::from(value.as_str())), _ => Err(input_value_error("ComputeResourceType")) } }
fn convert_elasticipconfiguration_456c61737469634970436f6e66696775726174696f6e_22(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdacore::types::ElasticIpConfiguration, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[28770]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lambdacore::types::ElasticIpConfiguration::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(28770).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_type(Some(convert_elasticiptype_456c6173746963497054797065_13(field_value)?)), None if true => return Err(input_value_error("missing required field Type")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("ElasticIpConfiguration")) } }
fn convert_elasticiptype_456c6173746963497054797065_13(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdacore::types::ElasticIpType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lambdacore::types::ElasticIpType::from(value.as_str())), _ => Err(input_value_error("ElasticIpType")) } }
fn convert_networkconnectorsecuritygroupids_4e6574776f726b436f6e6e6563746f72536563757269747947726f7570496473_32(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_networkconnectorsecuritygroupid_4e6574776f726b436f6e6e6563746f72536563757269747947726f75704964_31(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("NetworkConnectorSecurityGroupIds")) } }
fn convert_networkconnectorsecuritygroupid_4e6574776f726b436f6e6e6563746f72536563757269747947726f75704964_31(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NetworkConnectorSecurityGroupId")) } }
fn convert_networkconnectorsubnetids_4e6574776f726b436f6e6e6563746f725375626e6574496473_25(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_networkconnectorsubnetid_4e6574776f726b436f6e6e6563746f725375626e65744964_24(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("NetworkConnectorSubnetIds")) } }
fn convert_networkconnectorsubnetid_4e6574776f726b436f6e6e6563746f725375626e65744964_24(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NetworkConnectorSubnetId")) } }
fn convert_networkprotocol_4e6574776f726b50726f746f636f6c_15(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdacore::types::NetworkProtocol, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lambdacore::types::NetworkProtocol::from(value.as_str())), _ => Err(input_value_error("NetworkProtocol")) } }
pub(super) fn convert_create_network_connector(output: &aws_sdk_lambdacore::operation::create_network_connector::CreateNetworkConnectorOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1663).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(4957).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0005(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(18197).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.operator_role.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.state.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0011(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29780).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.version.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0014(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29782).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.version_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_network_connector();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[4299, 4957, 17136, 18197, 27120];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4299).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_clienttokenstring_436c69656e74546f6b656e537472696e67_17(field_value)?)), None if false => return Err(input_value_error("missing required field ClientToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4957).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_configuration(Some(convert_networkconnectorconfiguration_4e6574776f726b436f6e6e6563746f72436f6e66696775726174696f6e_29(field_value)?)), None if true => return Err(input_value_error("missing required field Configuration")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_networkconnectorname_4e6574776f726b436f6e6e6563746f724e616d65_20(field_value)?)), None if true => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18197).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_operator_role(Some(convert_networkconnectorrolearn_4e6574776f726b436f6e6e6563746f72526f6c6541726e_23(field_value)?)), None if false => return Err(input_value_error("missing required field OperatorRole")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_networkconnectortags_4e6574776f726b436f6e6e6563746f7254616773_20(field_value)?)), None if false => return Err(input_value_error("missing required field Tags")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_network_connector(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
