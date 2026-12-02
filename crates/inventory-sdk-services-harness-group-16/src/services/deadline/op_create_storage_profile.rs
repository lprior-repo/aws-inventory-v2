use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_clienttoken_436c69656e74546f6b656e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ClientToken")) } }
fn convert_farmid_4661726d4964_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("FarmId")) } }
fn convert_filesystemlocationslist_46696c6553797374656d4c6f636174696f6e734c697374_23(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_deadline::types::FileSystemLocation>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_filesystemlocation_46696c6553797374656d4c6f636174696f6e_18).collect::<Result<Vec<aws_sdk_deadline::types::FileSystemLocation>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("FileSystemLocationsList")) } }
fn convert_filesystemlocation_46696c6553797374656d4c6f636174696f6e_18(value: &inventory_core::record::Value) -> Result<aws_sdk_deadline::types::FileSystemLocation, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[41185, 42275, 48037]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_deadline::types::FileSystemLocation::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_filesystemlocationname_46696c6553797374656d4c6f636174696f6e4e616d65_22(field_value)?)), None => return Err(input_value_error("missing required field name")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42275).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_path(Some(convert_pathstring_50617468537472696e67_10(field_value)?)), None => return Err(input_value_error("missing required field path")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48037).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_type(Some(convert_filesystemlocationtype_46696c6553797374656d4c6f636174696f6e54797065_22(field_value)?)), None => return Err(input_value_error("missing required field type")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("FileSystemLocation")) } }
fn convert_filesystemlocationname_46696c6553797374656d4c6f636174696f6e4e616d65_22(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("FileSystemLocationName")) } }
fn convert_filesystemlocationtype_46696c6553797374656d4c6f636174696f6e54797065_22(value: &inventory_core::record::Value) -> Result<aws_sdk_deadline::types::FileSystemLocationType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_deadline::types::FileSystemLocationType::from(value.as_str())), _ => Err(input_value_error("FileSystemLocationType")) } }
fn convert_pathstring_50617468537472696e67_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PathString")) } }
fn convert_resourcename_5265736f757263654e616d65_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceName")) } }
fn convert_storageprofileoperatingsystemfamily_53746f7261676550726f66696c654f7065726174696e6753797374656d46616d696c79_35(value: &inventory_core::record::Value) -> Result<aws_sdk_deadline::types::StorageProfileOperatingSystemFamily, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_deadline::types::StorageProfileOperatingSystemFamily::from(value.as_str())), _ => Err(input_value_error("StorageProfileOperatingSystemFamily")) } }
pub(super) fn convert_create_storage_profile(output: &aws_sdk_deadline::operation::create_storage_profile::CreateStorageProfileOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(46478).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.storage_profile_id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_storage_profile();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[33496, 35743, 37132, 37227, 41927];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33496).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_clienttoken_436c69656e74546f6b656e_11(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35743).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_display_name(Some(convert_resourcename_5265736f757263654e616d65_12(field_value)?)), None => return Err(input_value_error("missing required field displayName")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37132).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_farm_id(Some(convert_farmid_4661726d4964_6(field_value)?)), None => return Err(input_value_error("missing required field farmId")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37227).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_file_system_locations(Some(convert_filesystemlocationslist_46696c6553797374656d4c6f636174696f6e734c697374_23(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41927).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_os_family(Some(convert_storageprofileoperatingsystemfamily_53746f7261676550726f66696c654f7065726174696e6753797374656d46616d696c79_35(field_value)?)), None => return Err(input_value_error("missing required field osFamily")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_storage_profile(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
