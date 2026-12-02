use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_resourceserveridentifiertype_5265736f757263655365727665724964656e74696669657254797065_28(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceServerIdentifierType")) } }
fn convert_resourceservernametype_5265736f757263655365727665724e616d6554797065_22(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceServerNameType")) } }
fn convert_resourceserverscopelisttype_5265736f7572636553657276657253636f70654c69737454797065_27(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_cognitoidentityprovider::types::ResourceServerScopeType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_resourceserverscopetype_5265736f7572636553657276657253636f706554797065_23).collect::<Result<Vec<aws_sdk_cognitoidentityprovider::types::ResourceServerScopeType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ResourceServerScopeListType")) } }
fn convert_resourceserverscopetype_5265736f7572636553657276657253636f706554797065_23(value: &inventory_core::record::Value) -> Result<aws_sdk_cognitoidentityprovider::types::ResourceServerScopeType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[23882, 23885]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_cognitoidentityprovider::types::ResourceServerScopeType::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23882).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_scope_description(Some(convert_resourceserverscopedescriptiontype_5265736f7572636553657276657253636f70654465736372697074696f6e54797065_34(field_value)?)), None => return Err(input_value_error("missing required field ScopeDescription")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23885).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_scope_name(Some(convert_resourceserverscopenametype_5265736f7572636553657276657253636f70654e616d6554797065_27(field_value)?)), None => return Err(input_value_error("missing required field ScopeName")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("ResourceServerScopeType")) } }
fn convert_resourceserverscopedescriptiontype_5265736f7572636553657276657253636f70654465736372697074696f6e54797065_34(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceServerScopeDescriptionType")) } }
fn convert_resourceserverscopenametype_5265736f7572636553657276657253636f70654e616d6554797065_27(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceServerScopeNameType")) } }
fn convert_userpoolidtype_55736572506f6f6c496454797065_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("UserPoolIdType")) } }
pub(super) fn convert_create_resource_server(output: &aws_sdk_cognitoidentityprovider::operation::create_resource_server::CreateResourceServerOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(22410).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.resource_server.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_001::convert_shape_0080(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_resource_server();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[12330, 17136, 23889, 29461];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12330).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_identifier(Some(convert_resourceserveridentifiertype_5265736f757263655365727665724964656e74696669657254797065_28(field_value)?)), None => return Err(input_value_error("missing required field Identifier")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_resourceservernametype_5265736f757263655365727665724e616d6554797065_22(field_value)?)), None => return Err(input_value_error("missing required field Name")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23889).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_scopes(Some(convert_resourceserverscopelisttype_5265736f7572636553657276657253636f70654c69737454797065_27(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29461).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_user_pool_id(Some(convert_userpoolidtype_55736572506f6f6c496454797065_14(field_value)?)), None => return Err(input_value_error("missing required field UserPoolId")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_resource_server(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
