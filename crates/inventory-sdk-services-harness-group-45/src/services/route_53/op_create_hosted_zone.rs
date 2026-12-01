use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_changeguardrails_4368616e676547756172647261696c73_16(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_route53::types::ChangeGuardrail>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_changeguardrail_4368616e676547756172647261696c_15(value)).collect::<Result<Vec<aws_sdk_route53::types::ChangeGuardrail>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ChangeGuardrails")) } }
fn convert_changeguardrail_4368616e676547756172647261696c_15(value: &inventory_core::record::Value) -> Result<aws_sdk_route53::types::ChangeGuardrail, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[17136, 26218]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_route53::types::ChangeGuardrail::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_changeguardrailname_4368616e676547756172647261696c4e616d65_19(field_value)?)), None if true => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26218).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_status(Some(convert_changeguardrailstatus_4368616e676547756172647261696c537461747573_21(field_value)?)), None if true => return Err(input_value_error("missing required field Status")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("ChangeGuardrail")) } }
fn convert_changeguardrailname_4368616e676547756172647261696c4e616d65_19(value: &inventory_core::record::Value) -> Result<aws_sdk_route53::types::ChangeGuardrailName, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_route53::types::ChangeGuardrailName::from(value.as_str())), _ => Err(input_value_error("ChangeGuardrailName")) } }
fn convert_changeguardrailstatus_4368616e676547756172647261696c537461747573_21(value: &inventory_core::record::Value) -> Result<aws_sdk_route53::types::ChangeGuardrailStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_route53::types::ChangeGuardrailStatus::from(value.as_str())), _ => Err(input_value_error("ChangeGuardrailStatus")) } }
fn convert_dnsname_444e534e616d65_7(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DNSName")) } }
fn convert_hostedzoneconfig_486f737465645a6f6e65436f6e666967_16(value: &inventory_core::record::Value) -> Result<aws_sdk_route53::types::HostedZoneConfig, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[4690, 20082, 49413]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_route53::types::HostedZoneConfig::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4690).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_comment(Some(convert_resourcedescription_5265736f757263654465736372697074696f6e_19(field_value)?)), None if false => return Err(input_value_error("missing required field Comment")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20082).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_private_zone(Some(convert_isprivatezone_4973507269766174655a6f6e65_13(field_value)?)), None if false => return Err(input_value_error("missing required field PrivateZone")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(49413).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_hosted_zone_tier(Some(convert_hostedzonetier_486f737465645a6f6e6554696572_14(field_value)?)), None if false => return Err(input_value_error("missing required field HostedZoneTier")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("HostedZoneConfig")) } }
fn convert_hostedzonetier_486f737465645a6f6e6554696572_14(value: &inventory_core::record::Value) -> Result<aws_sdk_route53::types::HostedZoneTier, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_route53::types::HostedZoneTier::from(value.as_str())), _ => Err(input_value_error("HostedZoneTier")) } }
fn convert_isprivatezone_4973507269766174655a6f6e65_13(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("IsPrivateZone")) } }
fn convert_nonce_4e6f6e6365_5(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Nonce")) } }
fn convert_publicdnsfallbackenabled_5075626c6963444e5346616c6c6261636b456e61626c6564_24(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("PublicDNSFallbackEnabled")) } }
fn convert_resourcedescription_5265736f757263654465736372697074696f6e_19(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceDescription")) } }
fn convert_resourceid_5265736f757263654964_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceId")) } }
fn convert_vpc_565043_3(value: &inventory_core::record::Value) -> Result<aws_sdk_route53::types::Vpc, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[29542, 29545]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_route53::types::Vpc::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29542).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_vpc_id(Some(convert_vpcid_5650434964_5(field_value)?)), None if false => return Err(input_value_error("missing required field VPCId")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29545).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_vpc_region(Some(convert_vpcregion_565043526567696f6e_9(field_value)?)), None if false => return Err(input_value_error("missing required field VPCRegion")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("VPC")) } }
fn convert_vpcid_5650434964_5(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("VPCId")) } }
fn convert_vpcregion_565043526567696f6e_9(value: &inventory_core::record::Value) -> Result<aws_sdk_route53::types::VpcRegion, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_route53::types::VpcRegion::from(value.as_str())), _ => Err(input_value_error("VPCRegion")) } }
pub(super) fn convert_create_hosted_zone(output: &aws_sdk_route53::operation::create_hosted_zone::CreateHostedZoneOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(3973).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.change_info.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0009(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(7295).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.delegation_set.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0019(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12033).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.hosted_zone.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0043(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15273).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.location;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(29533).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.vpc.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0091(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_hosted_zone();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[3527, 7296, 12035, 17136, 29533, 49229, 49331];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3527).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_caller_reference(Some(convert_nonce_4e6f6e6365_5(field_value)?)), None if true => return Err(input_value_error("missing required field CallerReference")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7296).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_delegation_set_id(Some(convert_resourceid_5265736f757263654964_10(field_value)?)), None if false => return Err(input_value_error("missing required field DelegationSetId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12035).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_hosted_zone_config(Some(convert_hostedzoneconfig_486f737465645a6f6e65436f6e666967_16(field_value)?)), None if false => return Err(input_value_error("missing required field HostedZoneConfig")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_dnsname_444e534e616d65_7(field_value)?)), None if true => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29533).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_vpc(Some(convert_vpc_565043_3(field_value)?)), None if false => return Err(input_value_error("missing required field VPC")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(49229).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_change_guardrails(Some(convert_changeguardrails_4368616e676547756172647261696c73_16(field_value)?)), None if false => return Err(input_value_error("missing required field ChangeGuardrails")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(49331).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_enable_public_dns_fallback(Some(convert_publicdnsfallbackenabled_5075626c6963444e5346616c6c6261636b456e61626c6564_24(field_value)?)), None if false => return Err(input_value_error("missing required field EnablePublicDNSFallback")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_hosted_zone(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
