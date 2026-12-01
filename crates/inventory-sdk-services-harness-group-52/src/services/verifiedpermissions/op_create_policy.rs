use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_idempotencytoken_4964656d706f74656e6379546f6b656e_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("IdempotencyToken")) } }
fn convert_policydefinition_506f6c696379446566696e6974696f6e_16(value: &inventory_core::record::Value) -> Result<aws_sdk_verifiedpermissions::types::PolicyDefinition, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("PolicyDefinition"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 46343 => Ok(aws_sdk_verifiedpermissions::types::PolicyDefinition::Static(convert_staticpolicydefinition_537461746963506f6c696379446566696e6974696f6e_22(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 47209 => Ok(aws_sdk_verifiedpermissions::types::PolicyDefinition::TemplateLinked(convert_templatelinkedpolicydefinition_54656d706c6174654c696e6b6564506f6c696379446566696e6974696f6e_30(value)?)), _ => Err(input_value_error("PolicyDefinition")) } }, _ => Err(input_value_error("PolicyDefinition")) } }
fn convert_policyname_506f6c6963794e616d65_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PolicyName")) } }
fn convert_policystoreid_506f6c69637953746f72654964_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PolicyStoreId")) } }
fn convert_staticpolicydefinition_537461746963506f6c696379446566696e6974696f6e_22(value: &inventory_core::record::Value) -> Result<aws_sdk_verifiedpermissions::types::StaticPolicyDefinition, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[35469, 46337]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_verifiedpermissions::types::StaticPolicyDefinition::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_staticpolicydescription_537461746963506f6c6963794465736372697074696f6e_23(field_value)?)), None if false => return Err(input_value_error("missing required field description")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46337).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_statement(Some(convert_policystatement_506f6c69637953746174656d656e74_15(field_value)?)), None if true => return Err(input_value_error("missing required field statement")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("StaticPolicyDefinition")) } }
fn convert_policystatement_506f6c69637953746174656d656e74_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PolicyStatement")) } }
fn convert_staticpolicydescription_537461746963506f6c6963794465736372697074696f6e_23(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StaticPolicyDescription")) } }
fn convert_templatelinkedpolicydefinition_54656d706c6174654c696e6b6564506f6c696379446566696e6974696f6e_30(value: &inventory_core::record::Value) -> Result<aws_sdk_verifiedpermissions::types::TemplateLinkedPolicyDefinition, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[42637, 42851, 44246]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_verifiedpermissions::types::TemplateLinkedPolicyDefinition::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42637).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_policy_template_id(Some(convert_policytemplateid_506f6c69637954656d706c6174654964_16(field_value)?)), None if true => return Err(input_value_error("missing required field policyTemplateId")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42851).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_principal(Some(convert_entityidentifier_456e746974794964656e746966696572_16(field_value)?)), None if false => return Err(input_value_error("missing required field principal")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44246).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_resource(Some(convert_entityidentifier_456e746974794964656e746966696572_16(field_value)?)), None if false => return Err(input_value_error("missing required field resource")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("TemplateLinkedPolicyDefinition")) } }
fn convert_entityidentifier_456e746974794964656e746966696572_16(value: &inventory_core::record::Value) -> Result<aws_sdk_verifiedpermissions::types::EntityIdentifier, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[36380, 36391]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_verifiedpermissions::types::EntityIdentifier::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(36380).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_entity_id(Some(convert_entityid_456e746974794964_8(field_value)?)), None if true => return Err(input_value_error("missing required field entityId")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(36391).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_entity_type(Some(convert_entitytype_456e7469747954797065_10(field_value)?)), None if true => return Err(input_value_error("missing required field entityType")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("EntityIdentifier")) } }
fn convert_entityid_456e746974794964_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("EntityId")) } }
fn convert_entitytype_456e7469747954797065_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("EntityType")) } }
fn convert_policytemplateid_506f6c69637954656d706c6174654964_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PolicyTemplateId")) } }
pub(super) fn convert_create_policy(output: &aws_sdk_verifiedpermissions::operation::create_policy::CreatePolicyOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(30913).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.actions.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0002(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(34562).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.created_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0015(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(36044).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.effect.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0009(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(39766).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.last_updated_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0015(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(42617).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.policy_id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(42633).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.policy_store_id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(42640).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.policy_type;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0013(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(42851).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.principal.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0006(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(44246).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.resource.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0006(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_policy();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[33496, 35278, 41185, 42633];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33496).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_idempotencytoken_4964656d706f74656e6379546f6b656e_16(field_value)?)), None if false => return Err(input_value_error("missing required field clientToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35278).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_definition(Some(convert_policydefinition_506f6c696379446566696e6974696f6e_16(field_value)?)), None if true => return Err(input_value_error("missing required field definition")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_policyname_506f6c6963794e616d65_10(field_value)?)), None if false => return Err(input_value_error("missing required field name")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42633).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_policy_store_id(Some(convert_policystoreid_506f6c69637953746f72654964_13(field_value)?)), None if true => return Err(input_value_error("missing required field policyStoreId")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_policy(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
