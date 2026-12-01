use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_authorizertype_417574686f72697a657254797065_14(value: &inventory_core::record::Value) -> Result<aws_sdk_apigateway::types::AuthorizerType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_apigateway::types::AuthorizerType::from(value.as_str())), _ => Err(input_value_error("AuthorizerType")) } }
fn convert_jwtconfigurationinput_4a7774436f6e66696775726174696f6e496e707574_21(value: &inventory_core::record::Value) -> Result<aws_sdk_apigateway::types::JwtConfigurationInput, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[50217, 50426]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_apigateway::types::JwtConfigurationInput::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(50217).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_default_algorithms(Some(convert_listofjwtsigningalgorithm_4c6973744f664a77745369676e696e67416c676f726974686d_25(field_value)?)), None if true => return Err(input_value_error("missing required field defaultAlgorithms")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(50426).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_issuers(Some(convert_listofjwtissuerinput_4c6973744f664a7774497373756572496e707574_20(field_value)?)), None if true => return Err(input_value_error("missing required field issuers")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("JwtConfigurationInput")) } }
fn convert_listofarns_4c6973744f6641524e73_10(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_providerarn_50726f766964657241524e_11(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ListOfARNs")) } }
fn convert_listofjwtissuerinput_4c6973744f664a7774497373756572496e707574_20(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_apigateway::types::JwtIssuerInput>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_jwtissuerinput_4a7774497373756572496e707574_14(value)).collect::<Result<Vec<aws_sdk_apigateway::types::JwtIssuerInput>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ListOfJwtIssuerInput")) } }
fn convert_jwtissuerinput_4a7774497373756572496e707574_14(value: &inventory_core::record::Value) -> Result<aws_sdk_apigateway::types::JwtIssuerInput, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[32193, 39262, 49969]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_apigateway::types::JwtIssuerInput::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32193).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_audiences(Some(convert_listofstring_4c6973744f66537472696e67_12(field_value)?)), None if true => return Err(input_value_error("missing required field audiences")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39262).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_issuer(Some(convert_string_537472696e67_6(field_value)?)), None if true => return Err(input_value_error("missing required field issuer")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(49969).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_additional_claims(Some(convert_listofjwtadditionalclaim_4c6973744f664a77744164646974696f6e616c436c61696d_24(field_value)?)), None if false => return Err(input_value_error("missing required field additionalClaims")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("JwtIssuerInput")) } }
fn convert_listofjwtadditionalclaim_4c6973744f664a77744164646974696f6e616c436c61696d_24(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_apigateway::types::JwtAdditionalClaim>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_jwtadditionalclaim_4a77744164646974696f6e616c436c61696d_18(value)).collect::<Result<Vec<aws_sdk_apigateway::types::JwtAdditionalClaim>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ListOfJwtAdditionalClaim")) } }
fn convert_jwtadditionalclaim_4a77744164646974696f6e616c436c61696d_18(value: &inventory_core::record::Value) -> Result<aws_sdk_apigateway::types::JwtAdditionalClaim, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[33432, 37484, 44153, 50303]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_apigateway::types::JwtAdditionalClaim::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33432).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_claim_name(Some(convert_string_537472696e67_6(field_value)?)), None if true => return Err(input_value_error("missing required field claimName")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37484).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_format(Some(convert_jwtclaimformat_4a7774436c61696d466f726d6174_14(field_value)?)), None if true => return Err(input_value_error("missing required field format")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44153).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_required(Some(convert_boolean_426f6f6c65616e_7(field_value)?)), None if false => return Err(input_value_error("missing required field required")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(50303).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_expected_values(Some(convert_listofstring_4c6973744f66537472696e67_12(field_value)?)), None if false => return Err(input_value_error("missing required field expectedValues")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("JwtAdditionalClaim")) } }
fn convert_boolean_426f6f6c65616e_7(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("Boolean")) } }
fn convert_jwtclaimformat_4a7774436c61696d466f726d6174_14(value: &inventory_core::record::Value) -> Result<aws_sdk_apigateway::types::JwtClaimFormat, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_apigateway::types::JwtClaimFormat::from(value.as_str())), _ => Err(input_value_error("JwtClaimFormat")) } }
fn convert_listofjwtsigningalgorithm_4c6973744f664a77745369676e696e67416c676f726974686d_25(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_apigateway::types::JwtSigningAlgorithm>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_jwtsigningalgorithm_4a77745369676e696e67416c676f726974686d_19(value)).collect::<Result<Vec<aws_sdk_apigateway::types::JwtSigningAlgorithm>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ListOfJwtSigningAlgorithm")) } }
fn convert_jwtsigningalgorithm_4a77745369676e696e67416c676f726974686d_19(value: &inventory_core::record::Value) -> Result<aws_sdk_apigateway::types::JwtSigningAlgorithm, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_apigateway::types::JwtSigningAlgorithm::from(value.as_str())), _ => Err(input_value_error("JwtSigningAlgorithm")) } }
fn convert_listofstring_4c6973744f66537472696e67_12(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_string_537472696e67_6(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ListOfString")) } }
fn convert_nullableinteger_4e756c6c61626c65496e7465676572_15(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("NullableInteger")), _ => Err(input_value_error("NullableInteger")) } }
fn convert_providerarn_50726f766964657241524e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ProviderARN")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
pub(super) fn convert_create_authorizer(output: &aws_sdk_apigateway::operation::create_authorizer::CreateAuthorizerOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(32254).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.auth_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(32301).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.authorizer_credentials.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(32306).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.authorizer_result_ttl_in_seconds.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0040(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(32308).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.authorizer_uri.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(38192).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.identity_source.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(38199).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.identity_validation_expression.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(43138).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.provider_arns.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0023(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(48037).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.r#type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0004(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(50433).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.jwt_configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0020(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_authorizer();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[32254, 32301, 32306, 32308, 38192, 38199, 41185, 43138, 44417, 48037, 50433];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32254).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_auth_type(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field authType")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32301).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_authorizer_credentials(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field authorizerCredentials")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32306).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_authorizer_result_ttl_in_seconds(Some(convert_nullableinteger_4e756c6c61626c65496e7465676572_15(field_value)?)), None if false => return Err(input_value_error("missing required field authorizerResultTtlInSeconds")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32308).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_authorizer_uri(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field authorizerUri")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(38192).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_identity_source(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field identitySource")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(38199).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_identity_validation_expression(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field identityValidationExpression")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_string_537472696e67_6(field_value)?)), None if true => return Err(input_value_error("missing required field name")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43138).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_provider_arns(Some(convert_listofarns_4c6973744f6641524e73_10(field_value)?)), None if false => return Err(input_value_error("missing required field providerARNs")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44417).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_rest_api_id(Some(convert_string_537472696e67_6(field_value)?)), None if true => return Err(input_value_error("missing required field restApiId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48037).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_type(Some(convert_authorizertype_417574686f72697a657254797065_14(field_value)?)), None if true => return Err(input_value_error("missing required field type")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(50433).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_jwt_configuration(Some(convert_jwtconfigurationinput_4a7774436f6e66696775726174696f6e496e707574_21(field_value)?)), None if false => return Err(input_value_error("missing required field jwtConfiguration")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_authorizer(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
