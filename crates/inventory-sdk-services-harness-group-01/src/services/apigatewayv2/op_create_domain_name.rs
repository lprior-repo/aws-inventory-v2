use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_domainnameconfigurations_446f6d61696e4e616d65436f6e66696775726174696f6e73_24(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_apigatewayv2::types::DomainNameConfiguration>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_domainnameconfiguration_446f6d61696e4e616d65436f6e66696775726174696f6e_23(value)).collect::<Result<Vec<aws_sdk_apigatewayv2::types::DomainNameConfiguration>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DomainNameConfigurations")) } }
fn convert_domainnameconfiguration_446f6d61696e4e616d65436f6e66696775726174696f6e_23(value: &inventory_core::record::Value) -> Result<aws_sdk_apigatewayv2::types::DomainNameConfiguration, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[1307, 3881, 3911, 3931, 8298, 8299, 9183, 12037, 13561, 18687, 24149]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_apigatewayv2::types::DomainNameConfiguration::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_api_gateway_domain_name(Some(convert___string_5f5f737472696e67_8(field_value)?)), None if false => return Err(input_value_error("missing required field ApiGatewayDomainName")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3881).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_certificate_arn(Some(convert_arn_41726e_3(field_value)?)), None if false => return Err(input_value_error("missing required field CertificateArn")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3911).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_certificate_name(Some(convert_stringwithlengthbetween1and128_537472696e67576974684c656e6774684265747765656e31416e64313238_30(field_value)?)), None if false => return Err(input_value_error("missing required field CertificateName")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3931).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_certificate_upload_date(Some(convert___timestampiso8601_5f5f74696d657374616d7049736f38363031_18(field_value)?)), None if false => return Err(input_value_error("missing required field CertificateUploadDate")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(8298).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_domain_name_status(Some(convert_domainnamestatus_446f6d61696e4e616d65537461747573_16(field_value)?)), None if false => return Err(input_value_error("missing required field DomainNameStatus")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(8299).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_domain_name_status_message(Some(convert___string_5f5f737472696e67_8(field_value)?)), None if false => return Err(input_value_error("missing required field DomainNameStatusMessage")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9183).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_endpoint_type(Some(convert_endpointtype_456e64706f696e7454797065_12(field_value)?)), None if false => return Err(input_value_error("missing required field EndpointType")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12037).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_hosted_zone_id(Some(convert___string_5f5f737472696e67_8(field_value)?)), None if false => return Err(input_value_error("missing required field HostedZoneId")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(13561).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_ip_address_type(Some(convert_ipaddresstype_49704164647265737354797065_13(field_value)?)), None if false => return Err(input_value_error("missing required field IpAddressType")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18687).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_ownership_verification_certificate_arn(Some(convert_arn_41726e_3(field_value)?)), None if false => return Err(input_value_error("missing required field OwnershipVerificationCertificateArn")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24149).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_security_policy(Some(convert_securitypolicy_5365637572697479506f6c696379_14(field_value)?)), None if false => return Err(input_value_error("missing required field SecurityPolicy")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("DomainNameConfiguration")) } }
fn convert_arn_41726e_3(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Arn")) } }
fn convert_domainnamestatus_446f6d61696e4e616d65537461747573_16(value: &inventory_core::record::Value) -> Result<aws_sdk_apigatewayv2::types::DomainNameStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_apigatewayv2::types::DomainNameStatus::from(value.as_str())), _ => Err(input_value_error("DomainNameStatus")) } }
fn convert_endpointtype_456e64706f696e7454797065_12(value: &inventory_core::record::Value) -> Result<aws_sdk_apigatewayv2::types::EndpointType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_apigatewayv2::types::EndpointType::from(value.as_str())), _ => Err(input_value_error("EndpointType")) } }
fn convert_ipaddresstype_49704164647265737354797065_13(value: &inventory_core::record::Value) -> Result<aws_sdk_apigatewayv2::types::IpAddressType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_apigatewayv2::types::IpAddressType::from(value.as_str())), _ => Err(input_value_error("IpAddressType")) } }
fn convert_mutualtlsauthenticationinput_4d757475616c546c7341757468656e7469636174696f6e496e707574_28(value: &inventory_core::record::Value) -> Result<aws_sdk_apigatewayv2::types::MutualTlsAuthenticationInput, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[28719, 28720]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_apigatewayv2::types::MutualTlsAuthenticationInput::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(28719).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_truststore_uri(Some(convert_uriwithlengthbetween1and2048_557269576974684c656e6774684265747765656e31416e6432303438_28(field_value)?)), None if false => return Err(input_value_error("missing required field TruststoreUri")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(28720).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_truststore_version(Some(convert_stringwithlengthbetween1and64_537472696e67576974684c656e6774684265747765656e31416e643634_29(field_value)?)), None if false => return Err(input_value_error("missing required field TruststoreVersion")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("MutualTlsAuthenticationInput")) } }
fn convert_routingmode_526f7574696e674d6f6465_11(value: &inventory_core::record::Value) -> Result<aws_sdk_apigatewayv2::types::RoutingMode, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_apigatewayv2::types::RoutingMode::from(value.as_str())), _ => Err(input_value_error("RoutingMode")) } }
fn convert_securitypolicy_5365637572697479506f6c696379_14(value: &inventory_core::record::Value) -> Result<aws_sdk_apigatewayv2::types::SecurityPolicy, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_apigatewayv2::types::SecurityPolicy::from(value.as_str())), _ => Err(input_value_error("SecurityPolicy")) } }
fn convert_stringwithlengthbetween1and128_537472696e67576974684c656e6774684265747765656e31416e64313238_30(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StringWithLengthBetween1And128")) } }
fn convert_stringwithlengthbetween1and512_537472696e67576974684c656e6774684265747765656e31416e64353132_30(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StringWithLengthBetween1And512")) } }
fn convert_stringwithlengthbetween1and64_537472696e67576974684c656e6774684265747765656e31416e643634_29(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StringWithLengthBetween1And64")) } }
fn convert_tags_54616773_4(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("Tags")), }; Ok((convert___string_5f5f737472696e67_8(&key_value)?, convert_stringwithlengthbetween1and1600_537472696e67576974684c656e6774684265747765656e31416e6431363030_31(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("Tags")) } }
fn convert_stringwithlengthbetween1and1600_537472696e67576974684c656e6774684265747765656e31416e6431363030_31(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StringWithLengthBetween1And1600")) } }
fn convert_uriwithlengthbetween1and2048_557269576974684c656e6774684265747765656e31416e6432303438_28(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("UriWithLengthBetween1And2048")) } }
fn convert___string_5f5f737472696e67_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("__string")) } }
fn convert___timestampiso8601_5f5f74696d657374616d7049736f38363031_18(value: &inventory_core::record::Value) -> Result<aws_sdk_apigatewayv2::primitives::DateTime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Time(value) => Ok(aws_sdk_apigatewayv2::primitives::DateTime::from_secs_and_nanos(value.seconds(), value.nanoseconds())), _ => Err(input_value_error("__timestampIso8601")) } }
pub(super) fn convert_create_domain_name(output: &aws_sdk_apigatewayv2::operation::create_domain_name::CreateDomainNameOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1324).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.api_mapping_selection_expression.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(8294).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.domain_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(8295).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.domain_name_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(8296).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.domain_name_configurations.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0013(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17114).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.mutual_tls_authentication.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0023(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23048).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.routing_mode.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0032(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.tags.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0045(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_domain_name();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[8294, 8296, 17114, 23048, 27120];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(8294).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_domain_name(Some(convert_stringwithlengthbetween1and512_537472696e67576974684c656e6774684265747765656e31416e64353132_30(field_value)?)), None if true => return Err(input_value_error("missing required field DomainName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(8296).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_domain_name_configurations(Some(convert_domainnameconfigurations_446f6d61696e4e616d65436f6e66696775726174696f6e73_24(field_value)?)), None if false => return Err(input_value_error("missing required field DomainNameConfigurations")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17114).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_mutual_tls_authentication(Some(convert_mutualtlsauthenticationinput_4d757475616c546c7341757468656e7469636174696f6e496e707574_28(field_value)?)), None if false => return Err(input_value_error("missing required field MutualTlsAuthentication")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23048).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_routing_mode(Some(convert_routingmode_526f7574696e674d6f6465_11(field_value)?)), None if false => return Err(input_value_error("missing required field RoutingMode")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tags_54616773_4(field_value)?)), None if false => return Err(input_value_error("missing required field Tags")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_domain_name(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
