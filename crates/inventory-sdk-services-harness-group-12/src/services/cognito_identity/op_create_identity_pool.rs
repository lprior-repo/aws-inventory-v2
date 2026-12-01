use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_classicflow_436c6173736963466c6f77_11(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("ClassicFlow")) } }
fn convert_cognitoidentityproviderlist_436f676e69746f4964656e7469747950726f76696465724c697374_27(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_cognitoidentity::types::CognitoIdentityProvider>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_cognitoidentityprovider_436f676e69746f4964656e7469747950726f7669646572_23(value)).collect::<Result<Vec<aws_sdk_cognitoidentity::types::CognitoIdentityProvider>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("CognitoIdentityProviderList")) } }
fn convert_cognitoidentityprovider_436f676e69746f4964656e7469747950726f7669646572_23(value: &inventory_core::record::Value) -> Result<aws_sdk_cognitoidentity::types::CognitoIdentityProvider, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[4267, 20428, 24419]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_cognitoidentity::types::CognitoIdentityProvider::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4267).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_id(Some(convert_cognitoidentityproviderclientid_436f676e69746f4964656e7469747950726f7669646572436c69656e744964_31(field_value)?)), None if false => return Err(input_value_error("missing required field ClientId")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20428).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_provider_name(Some(convert_cognitoidentityprovidername_436f676e69746f4964656e7469747950726f76696465724e616d65_27(field_value)?)), None if false => return Err(input_value_error("missing required field ProviderName")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24419).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_server_side_token_check(Some(convert_cognitoidentityprovidertokencheck_436f676e69746f4964656e7469747950726f7669646572546f6b656e436865636b_33(field_value)?)), None if false => return Err(input_value_error("missing required field ServerSideTokenCheck")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("CognitoIdentityProvider")) } }
fn convert_cognitoidentityproviderclientid_436f676e69746f4964656e7469747950726f7669646572436c69656e744964_31(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("CognitoIdentityProviderClientId")) } }
fn convert_cognitoidentityprovidername_436f676e69746f4964656e7469747950726f76696465724e616d65_27(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("CognitoIdentityProviderName")) } }
fn convert_cognitoidentityprovidertokencheck_436f676e69746f4964656e7469747950726f7669646572546f6b656e436865636b_33(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("CognitoIdentityProviderTokenCheck")) } }
fn convert_developerprovidername_446576656c6f70657250726f76696465724e616d65_21(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DeveloperProviderName")) } }
fn convert_identitypoolname_4964656e74697479506f6f6c4e616d65_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("IdentityPoolName")) } }
fn convert_identitypooltagstype_4964656e74697479506f6f6c5461677354797065_20(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("IdentityPoolTagsType")), }; Ok((convert_tagkeystype_5461674b65797354797065_11(&key_value)?, convert_tagvaluetype_54616756616c756554797065_12(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("IdentityPoolTagsType")) } }
fn convert_identitypoolunauthenticated_4964656e74697479506f6f6c556e61757468656e74696361746564_27(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("IdentityPoolUnauthenticated")) } }
fn convert_identityproviders_4964656e7469747950726f766964657273_17(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("IdentityProviders")), }; Ok((convert_identityprovidername_4964656e7469747950726f76696465724e616d65_20(&key_value)?, convert_identityproviderid_4964656e7469747950726f76696465724964_18(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("IdentityProviders")) } }
fn convert_identityproviderid_4964656e7469747950726f76696465724964_18(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("IdentityProviderId")) } }
fn convert_identityprovidername_4964656e7469747950726f76696465724e616d65_20(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("IdentityProviderName")) } }
fn convert_oidcproviderlist_4f49444350726f76696465724c697374_16(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_arnstring_41524e537472696e67_9(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("OIDCProviderList")) } }
fn convert_arnstring_41524e537472696e67_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ARNString")) } }
fn convert_samlproviderlist_53414d4c50726f76696465724c697374_16(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_arnstring_41524e537472696e67_9(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("SAMLProviderList")) } }
fn convert_tagkeystype_5461674b65797354797065_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKeysType")) } }
fn convert_tagvaluetype_54616756616c756554797065_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValueType")) } }
pub(super) fn convert_create_identity_pool(output: &aws_sdk_cognitoidentity::operation::create_identity_pool::CreateIdentityPoolOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1004).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.allow_classic_flow.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0001(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(1042).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.allow_unauthenticated_identities;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0011(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(4559).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.cognito_identity_providers.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0004(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(7779).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.developer_provider_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12362).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.identity_pool_id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(12363).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.identity_pool_name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(12364).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.identity_pool_tags.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0010(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18131).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.open_id_connect_provider_arns.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0015(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23569).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.saml_provider_arns.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0016(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.supported_login_providers.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0014(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_identity_pool();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[1004, 1042, 4559, 7779, 12363, 12364, 18131, 23569, 26832];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1004).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_allow_classic_flow(Some(convert_classicflow_436c6173736963466c6f77_11(field_value)?)), None if false => return Err(input_value_error("missing required field AllowClassicFlow")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1042).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_allow_unauthenticated_identities(Some(convert_identitypoolunauthenticated_4964656e74697479506f6f6c556e61757468656e74696361746564_27(field_value)?)), None if true => return Err(input_value_error("missing required field AllowUnauthenticatedIdentities")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4559).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_cognito_identity_providers(Some(convert_cognitoidentityproviderlist_436f676e69746f4964656e7469747950726f76696465724c697374_27(field_value)?)), None if false => return Err(input_value_error("missing required field CognitoIdentityProviders")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7779).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_developer_provider_name(Some(convert_developerprovidername_446576656c6f70657250726f76696465724e616d65_21(field_value)?)), None if false => return Err(input_value_error("missing required field DeveloperProviderName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12363).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_identity_pool_name(Some(convert_identitypoolname_4964656e74697479506f6f6c4e616d65_16(field_value)?)), None if true => return Err(input_value_error("missing required field IdentityPoolName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12364).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_identity_pool_tags(Some(convert_identitypooltagstype_4964656e74697479506f6f6c5461677354797065_20(field_value)?)), None if false => return Err(input_value_error("missing required field IdentityPoolTags")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18131).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_open_id_connect_provider_arns(Some(convert_oidcproviderlist_4f49444350726f76696465724c697374_16(field_value)?)), None if false => return Err(input_value_error("missing required field OpenIdConnectProviderARNs")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23569).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_saml_provider_arns(Some(convert_samlproviderlist_53414d4c50726f76696465724c697374_16(field_value)?)), None if false => return Err(input_value_error("missing required field SamlProviderARNs")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_supported_login_providers(Some(convert_identityproviders_4964656e7469747950726f766964657273_17(field_value)?)), None if false => return Err(input_value_error("missing required field SupportedLoginProviders")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_identity_pool(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
