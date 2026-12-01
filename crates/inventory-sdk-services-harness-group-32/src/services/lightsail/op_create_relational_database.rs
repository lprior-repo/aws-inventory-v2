use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_resourcename_5265736f757263654e616d65_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceName")) } }
fn convert_sensitivestring_53656e736974697665537472696e67_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SensitiveString")) } }
fn convert_taglist_5461674c697374_7(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_lightsail::types::Tag>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_tag_546167_3(value)).collect::<Result<Vec<aws_sdk_lightsail::types::Tag>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagList")) } }
fn convert_tag_546167_3(value: &inventory_core::record::Value) -> Result<aws_sdk_lightsail::types::Tag, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[39430, 48484]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lightsail::types::Tag::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39430).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_tagkey_5461674b6579_6(field_value)?)), None if false => return Err(input_value_error("missing required field key")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48484).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_value(Some(convert_tagvalue_54616756616c7565_8(field_value)?)), None if false => return Err(input_value_error("missing required field value")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("Tag")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
fn convert_boolean_626f6f6c65616e_7(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("boolean")) } }
fn convert_string_737472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("string")) } }
pub(super) fn convert_create_relational_database(output: &aws_sdk_lightsail::operation::create_relational_database::CreateRelationalDatabaseOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(41822).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.operations.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0050(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_relational_database();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[32430, 40436, 40438, 40439, 42759, 42761, 43224, 43844, 43845, 43848, 46936];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32430).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_availability_zone(Some(convert_string_737472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field availabilityZone")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40436).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_master_database_name(Some(convert_string_737472696e67_6(field_value)?)), None if true => return Err(input_value_error("missing required field masterDatabaseName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40438).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_master_user_password(Some(convert_sensitivestring_53656e736974697665537472696e67_15(field_value)?)), None if false => return Err(input_value_error("missing required field masterUserPassword")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40439).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_master_username(Some(convert_string_737472696e67_6(field_value)?)), None if true => return Err(input_value_error("missing required field masterUsername")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42759).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_preferred_backup_window(Some(convert_string_737472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field preferredBackupWindow")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42761).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_preferred_maintenance_window(Some(convert_string_737472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field preferredMaintenanceWindow")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43224).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_publicly_accessible(Some(convert_boolean_626f6f6c65616e_7(field_value)?)), None if false => return Err(input_value_error("missing required field publiclyAccessible")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43844).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_relational_database_blueprint_id(Some(convert_string_737472696e67_6(field_value)?)), None if true => return Err(input_value_error("missing required field relationalDatabaseBlueprintId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43845).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_relational_database_bundle_id(Some(convert_string_737472696e67_6(field_value)?)), None if true => return Err(input_value_error("missing required field relationalDatabaseBundleId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43848).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_relational_database_name(Some(convert_resourcename_5265736f757263654e616d65_12(field_value)?)), None if true => return Err(input_value_error("missing required field relationalDatabaseName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_taglist_5461674c697374_7(field_value)?)), None if false => return Err(input_value_error("missing required field tags")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_relational_database(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
