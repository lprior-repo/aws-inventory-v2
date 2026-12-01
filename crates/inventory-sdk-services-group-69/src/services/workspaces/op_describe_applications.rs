use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_computelist_436f6d707574654c697374_11(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_workspaces::types::Compute>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_compute_436f6d70757465_7(value)).collect::<Result<Vec<aws_sdk_workspaces::types::Compute>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ComputeList")) } }
fn convert_compute_436f6d70757465_7(value: &inventory_core::record::Value) -> Result<aws_sdk_workspaces::types::Compute, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_workspaces::types::Compute::from(value.as_str())), _ => Err(input_value_error("Compute")) } }
fn convert_limit_4c696d6974_5(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("Limit")), _ => Err(input_value_error("Limit")) } }
fn convert_operatingsystemnamelist_4f7065726174696e6753797374656d4e616d654c697374_23(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_workspaces::types::OperatingSystemName>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_operatingsystemname_4f7065726174696e6753797374656d4e616d65_19(value)).collect::<Result<Vec<aws_sdk_workspaces::types::OperatingSystemName>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("OperatingSystemNameList")) } }
fn convert_operatingsystemname_4f7065726174696e6753797374656d4e616d65_19(value: &inventory_core::record::Value) -> Result<aws_sdk_workspaces::types::OperatingSystemName, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_workspaces::types::OperatingSystemName::from(value.as_str())), _ => Err(input_value_error("OperatingSystemName")) } }
fn convert_paginationtoken_506167696e6174696f6e546f6b656e_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PaginationToken")) } }
fn convert_workspaceapplicationidlist_576f726b53706163654170706c69636174696f6e49644c697374_26(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_workspaceapplicationid_576f726b53706163654170706c69636174696f6e4964_22(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("WorkSpaceApplicationIdList")) } }
fn convert_workspaceapplicationid_576f726b53706163654170706c69636174696f6e4964_22(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("WorkSpaceApplicationId")) } }
fn convert_workspaceapplicationlicensetype_576f726b53706163654170706c69636174696f6e4c6963656e736554797065_31(value: &inventory_core::record::Value) -> Result<aws_sdk_workspaces::types::WorkSpaceApplicationLicenseType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_workspaces::types::WorkSpaceApplicationLicenseType::from(value.as_str())), _ => Err(input_value_error("WorkSpaceApplicationLicenseType")) } }
fn convert_workspaceapplicationowner_576f726b53706163654170706c69636174696f6e4f776e6572_25(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("WorkSpaceApplicationOwner")) } }
pub(super) fn convert_describe_applications(output: &aws_sdk_workspaces::operation::describe_applications::DescribeApplicationsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1525).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.applications.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0186(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.describe_applications();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[1449, 4893, 15001, 16053, 17477, 18166, 18665];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1449).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_application_ids(Some(convert_workspaceapplicationidlist_576f726b53706163654170706c69636174696f6e49644c697374_26(field_value)?)), None if false => return Err(input_value_error("missing required field ApplicationIds")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4893).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_compute_type_names(Some(convert_computelist_436f6d707574654c697374_11(field_value)?)), None if false => return Err(input_value_error("missing required field ComputeTypeNames")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15001).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_license_type(Some(convert_workspaceapplicationlicensetype_576f726b53706163654170706c69636174696f6e4c6963656e736554797065_31(field_value)?)), None if false => return Err(input_value_error("missing required field LicenseType")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_limit_4c696d6974_5(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_paginationtoken_506167696e6174696f6e546f6b656e_15(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18166).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_operating_system_names(Some(convert_operatingsystemnamelist_4f7065726174696e6753797374656d4e616d654c697374_23(field_value)?)), None if false => return Err(input_value_error("missing required field OperatingSystemNames")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_owner(Some(convert_workspaceapplicationowner_576f726b53706163654170706c69636174696f6e4f776e6572_25(field_value)?)), None if false => return Err(input_value_error("missing required field Owner")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_describe_applications(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
