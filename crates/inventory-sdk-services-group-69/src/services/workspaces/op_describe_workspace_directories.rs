use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_describeworkspacedirectoriesfilterlist_4465736372696265576f726b73706163654469726563746f7269657346696c7465724c697374_38(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_workspaces::types::DescribeWorkspaceDirectoriesFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_describeworkspacedirectoriesfilter_4465736372696265576f726b73706163654469726563746f7269657346696c746572_34(value)).collect::<Result<Vec<aws_sdk_workspaces::types::DescribeWorkspaceDirectoriesFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DescribeWorkspaceDirectoriesFilterList")) } }
fn convert_describeworkspacedirectoriesfilter_4465736372696265576f726b73706163654469726563746f7269657346696c746572_34(value: &inventory_core::record::Value) -> Result<aws_sdk_workspaces::types::DescribeWorkspaceDirectoriesFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[17136, 29665]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_workspaces::types::DescribeWorkspaceDirectoriesFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_describeworkspacedirectoriesfiltername_4465736372696265576f726b73706163654469726563746f7269657346696c7465724e616d65_38(field_value)?)), None if true => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_values(Some(convert_describeworkspacedirectoriesfiltervalues_4465736372696265576f726b73706163654469726563746f7269657346696c74657256616c756573_40(field_value)?)), None if true => return Err(input_value_error("missing required field Values")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("DescribeWorkspaceDirectoriesFilter")) } }
fn convert_describeworkspacedirectoriesfiltername_4465736372696265576f726b73706163654469726563746f7269657346696c7465724e616d65_38(value: &inventory_core::record::Value) -> Result<aws_sdk_workspaces::types::DescribeWorkspaceDirectoriesFilterName, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_workspaces::types::DescribeWorkspaceDirectoriesFilterName::from(value.as_str())), _ => Err(input_value_error("DescribeWorkspaceDirectoriesFilterName")) } }
fn convert_describeworkspacedirectoriesfiltervalues_4465736372696265576f726b73706163654469726563746f7269657346696c74657256616c756573_40(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_describeworkspacedirectoriesfiltervalue_4465736372696265576f726b73706163654469726563746f7269657346696c74657256616c7565_39(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DescribeWorkspaceDirectoriesFilterValues")) } }
fn convert_describeworkspacedirectoriesfiltervalue_4465736372696265576f726b73706163654469726563746f7269657346696c74657256616c7565_39(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DescribeWorkspaceDirectoriesFilterValue")) } }
fn convert_directoryidlist_4469726563746f727949644c697374_15(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_directoryid_4469726563746f72794964_11(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DirectoryIdList")) } }
fn convert_directoryid_4469726563746f72794964_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DirectoryId")) } }
fn convert_limit_4c696d6974_5(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("Limit")), _ => Err(input_value_error("Limit")) } }
fn convert_paginationtoken_506167696e6174696f6e546f6b656e_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PaginationToken")) } }
fn convert_workspacedirectorynamelist_576f726b73706163654469726563746f72794e616d654c697374_26(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_workspacedirectoryname_576f726b73706163654469726563746f72794e616d65_22(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("WorkspaceDirectoryNameList")) } }
fn convert_workspacedirectoryname_576f726b73706163654469726563746f72794e616d65_22(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("WorkspaceDirectoryName")) } }
pub(super) fn convert_describe_workspace_directories(output: &aws_sdk_workspaces::operation::describe_workspace_directories::DescribeWorkspaceDirectoriesOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(7925).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.directories.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0088(member, 0, exclusions, excluded_fields)?)));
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
    let builder = client.describe_workspace_directories();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[7933, 10655, 15038, 17477, 30504];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7933).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_directory_ids(Some(convert_directoryidlist_4469726563746f727949644c697374_15(field_value)?)), None if false => return Err(input_value_error("missing required field DirectoryIds")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_describeworkspacedirectoriesfilterlist_4465736372696265576f726b73706163654469726563746f7269657346696c7465724c697374_38(field_value)?)), None if false => return Err(input_value_error("missing required field Filters")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15038).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_limit(Some(convert_limit_4c696d6974_5(field_value)?)), None if false => return Err(input_value_error("missing required field Limit")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_paginationtoken_506167696e6174696f6e546f6b656e_15(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30504).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_workspace_directory_names(Some(convert_workspacedirectorynamelist_576f726b73706163654469726563746f72794e616d654c697374_26(field_value)?)), None if false => return Err(input_value_error("missing required field WorkspaceDirectoryNames")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_describe_workspace_directories(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
