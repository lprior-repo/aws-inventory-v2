use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_hostname_486f73744e616d65_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("HostName")) } }
fn convert_providertype_50726f766964657254797065_12(value: &inventory_core::record::Value) -> Result<aws_sdk_codestarconnections::types::ProviderType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_codestarconnections::types::ProviderType::from(value.as_str())), _ => Err(input_value_error("ProviderType")) } }
fn convert_taglist_5461674c697374_7(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_codestarconnections::types::Tag>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_tag_546167_3).collect::<Result<Vec<aws_sdk_codestarconnections::types::Tag>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagList")) } }
fn convert_tag_546167_3(value: &inventory_core::record::Value) -> Result<aws_sdk_codestarconnections::types::Tag, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[14138, 29631]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_codestarconnections::types::Tag::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14138).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_tagkey_5461674b6579_6(field_value)?)), None => return Err(input_value_error("missing required field Key")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29631).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_value(Some(convert_tagvalue_54616756616c7565_8(field_value)?)), None => return Err(input_value_error("missing required field Value")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("Tag")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
fn convert_url_55726c_3(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Url")) } }
fn convert_vpcconfiguration_567063436f6e66696775726174696f6e_16(value: &inventory_core::record::Value) -> Result<aws_sdk_codestarconnections::types::VpcConfiguration, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[24131, 26617, 27964, 30111]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_codestarconnections::types::VpcConfiguration::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24131).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_security_group_ids(Some(convert_securitygroupids_536563757269747947726f7570496473_16(field_value)?)), None => return Err(input_value_error("missing required field SecurityGroupIds")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26617).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_subnet_ids(Some(convert_subnetids_5375626e6574496473_9(field_value)?)), None => return Err(input_value_error("missing required field SubnetIds")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27964).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tls_certificate(Some(convert_tlscertificate_546c734365727469666963617465_14(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30111).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_vpc_id(Some(convert_vpcid_5670634964_5(field_value)?)), None => return Err(input_value_error("missing required field VpcId")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("VpcConfiguration")) } }
fn convert_securitygroupids_536563757269747947726f7570496473_16(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_securitygroupid_536563757269747947726f75704964_15).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("SecurityGroupIds")) } }
fn convert_securitygroupid_536563757269747947726f75704964_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SecurityGroupId")) } }
fn convert_subnetids_5375626e6574496473_9(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_subnetid_5375626e65744964_8).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("SubnetIds")) } }
fn convert_subnetid_5375626e65744964_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SubnetId")) } }
fn convert_tlscertificate_546c734365727469666963617465_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TlsCertificate")) } }
fn convert_vpcid_5670634964_5(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("VpcId")) } }
pub(super) fn convert_create_host(output: &aws_sdk_codestarconnections::operation::create_host::CreateHostOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(11995).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.host_arn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0003(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_host();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[17136, 20425, 20432, 27120, 30064];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_hostname_486f73744e616d65_8(field_value)?)), None => return Err(input_value_error("missing required field Name")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20425).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_provider_endpoint(Some(convert_url_55726c_3(field_value)?)), None => return Err(input_value_error("missing required field ProviderEndpoint")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20432).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_provider_type(Some(convert_providertype_50726f766964657254797065_12(field_value)?)), None => return Err(input_value_error("missing required field ProviderType")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_taglist_5461674c697374_7(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30064).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_vpc_configuration(Some(convert_vpcconfiguration_567063436f6e66696775726174696f6e_16(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_host(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
