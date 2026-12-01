use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_description_4465736372697074696f6e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Description")) } }
fn convert_flagkey_466c61674b6579_7(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("FlagKey")) } }
fn convert_identifier_4964656e746966696572_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Identifier")) } }
fn convert_namewithreservedawsprefix_4e616d65576974685265736572766564417773507265666978_25(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NameWithReservedAwsPrefix")) } }
fn convert_rule_52756c65_4(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Rule")) } }
fn convert_tagmap_5461674d6170_6(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("TagMap")), }; Ok((convert_tagkey_5461674b6579_6(&key_value)?, convert_tagvalue_54616756616c7565_8(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagMap")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
fn convert_treatmentinput_54726561746d656e74496e707574_14(value: &inventory_core::record::Value) -> Result<aws_sdk_appconfig::types::TreatmentInput, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[7534, 10819, 30325]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_appconfig::types::TreatmentInput::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_description_4465736372697074696f6e_11(field_value)?)), None if false => return Err(input_value_error("missing required field Description")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10819).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_flag_value(Some(convert_flagvalue_466c616756616c7565_9(field_value)?)), None if true => return Err(input_value_error("missing required field FlagValue")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30325).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_weight(Some(convert_weight_576569676874_6(field_value)?)), None if true => return Err(input_value_error("missing required field Weight")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("TreatmentInput")) } }
fn convert_flagvalue_466c616756616c7565_9(value: &inventory_core::record::Value) -> Result<aws_sdk_appconfig::types::FlagValue, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[2002, 8970]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_appconfig::types::FlagValue::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(2002).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_attribute_values(Some(convert_attributevaluemap_41747472696275746556616c75654d6170_17(field_value)?)), None if false => return Err(input_value_error("missing required field AttributeValues")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(8970).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_enabled(Some(convert_boolean_426f6f6c65616e_7(field_value)?)), None if true => return Err(input_value_error("missing required field Enabled")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("FlagValue")) } }
fn convert_attributevaluemap_41747472696275746556616c75654d6170_17(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, aws_sdk_appconfig::types::AttributeValue>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("AttributeValueMap")), }; Ok((convert_attributekey_4174747269627574654b6579_12(&key_value)?, convert_attributevalue_41747472696275746556616c7565_14(value)?)) }).collect::<Result<std::collections::HashMap<String, aws_sdk_appconfig::types::AttributeValue>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("AttributeValueMap")) } }
fn convert_attributekey_4174747269627574654b6579_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AttributeKey")) } }
fn convert_attributevalue_41747472696275746556616c7565_14(value: &inventory_core::record::Value) -> Result<aws_sdk_appconfig::types::AttributeValue, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("AttributeValue"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 3082 => Ok(aws_sdk_appconfig::types::AttributeValue::BooleanValue(convert_boolean_426f6f6c65616e_7(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 17749 => Ok(aws_sdk_appconfig::types::AttributeValue::NumberArray(convert_numberlist_4e756d6265724c697374_10(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 17856 => Ok(aws_sdk_appconfig::types::AttributeValue::NumberValue(convert_double_446f75626c65_6(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 26487 => Ok(aws_sdk_appconfig::types::AttributeValue::StringArray(convert_stringlist_537472696e674c697374_10(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 26507 => Ok(aws_sdk_appconfig::types::AttributeValue::StringValue(convert_attributestring_417474726962757465537472696e67_15(value)?)), _ => Err(input_value_error("AttributeValue")) } }, _ => Err(input_value_error("AttributeValue")) } }
fn convert_attributestring_417474726962757465537472696e67_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AttributeString")) } }
fn convert_boolean_426f6f6c65616e_7(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("Boolean")) } }
fn convert_double_446f75626c65_6(value: &inventory_core::record::Value) -> Result<f64, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Float(value) => { let number = value.to_f64(); if number.is_finite() { Ok(number) } else { Err(input_value_error("Double")) } }, _ => Err(input_value_error("Double")) } }
fn convert_numberlist_4e756d6265724c697374_10(value: &inventory_core::record::Value) -> Result<Vec<f64>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_double_446f75626c65_6(value)).collect::<Result<Vec<f64>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("NumberList")) } }
fn convert_stringlist_537472696e674c697374_10(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_attributestring_417474726962757465537472696e67_15(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("StringList")) } }
fn convert_treatmentinputlist_54726561746d656e74496e7075744c697374_18(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_appconfig::types::TreatmentInput>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_treatmentinput_54726561746d656e74496e707574_14(value)).collect::<Result<Vec<aws_sdk_appconfig::types::TreatmentInput>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TreatmentInputList")) } }
fn convert_weight_576569676874_6(value: &inventory_core::record::Value) -> Result<f32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Float(value) => { let number = value.to_f64(); if number.is_finite() { let converted = number as f32; if converted.is_finite() { Ok(converted) } else { Err(input_value_error("Weight")) } } else { Err(input_value_error("Weight")) } }, _ => Err(input_value_error("Weight")) } }
pub(super) fn convert_create_experiment_definition(output: &aws_sdk_appconfig::operation::create_experiment_definition::CreateExperimentDefinitionOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1446).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.application_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2012).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.audience_description.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2015).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.audience_rule.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4993).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.configuration_profile_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5537).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.control.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0036(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5964).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.created_at.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0021(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9337).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.environment_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10818).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.flag_key.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12207).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.hypothesis.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14306).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.kms_key_identifier.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14823).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.launch_criteria.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26218).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0014(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28619).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.treatments.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0038(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29092).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.updated_at.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0021(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_experiment_definition();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[1447, 2012, 2015, 4994, 5537, 9338, 10818, 12207, 14823, 17136, 27120, 28619];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1447).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_application_identifier(Some(convert_identifier_4964656e746966696572_10(field_value)?)), None if true => return Err(input_value_error("missing required field ApplicationIdentifier")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(2012).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_audience_description(Some(convert_description_4465736372697074696f6e_11(field_value)?)), None if false => return Err(input_value_error("missing required field AudienceDescription")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(2015).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_audience_rule(Some(convert_rule_52756c65_4(field_value)?)), None if true => return Err(input_value_error("missing required field AudienceRule")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4994).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_configuration_profile_identifier(Some(convert_identifier_4964656e746966696572_10(field_value)?)), None if true => return Err(input_value_error("missing required field ConfigurationProfileIdentifier")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5537).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_control(Some(convert_treatmentinput_54726561746d656e74496e707574_14(field_value)?)), None if true => return Err(input_value_error("missing required field Control")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9338).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_environment_identifier(Some(convert_identifier_4964656e746966696572_10(field_value)?)), None if true => return Err(input_value_error("missing required field EnvironmentIdentifier")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10818).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_flag_key(Some(convert_flagkey_466c61674b6579_7(field_value)?)), None if true => return Err(input_value_error("missing required field FlagKey")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12207).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_hypothesis(Some(convert_description_4465736372697074696f6e_11(field_value)?)), None if false => return Err(input_value_error("missing required field Hypothesis")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14823).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_launch_criteria(Some(convert_description_4465736372697074696f6e_11(field_value)?)), None if false => return Err(input_value_error("missing required field LaunchCriteria")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_namewithreservedawsprefix_4e616d65576974685265736572766564417773507265666978_25(field_value)?)), None if true => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tagmap_5461674d6170_6(field_value)?)), None if false => return Err(input_value_error("missing required field Tags")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(28619).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_treatments(Some(convert_treatmentinputlist_54726561746d656e74496e7075744c697374_18(field_value)?)), None if true => return Err(input_value_error("missing required field Treatments")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_experiment_definition(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
