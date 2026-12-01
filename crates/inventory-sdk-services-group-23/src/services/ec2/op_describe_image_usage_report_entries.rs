use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_boolean_426f6f6c65616e_7(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("Boolean")) } }
fn convert_describeimageusagereportentriesmaxresults_4465736372696265496d61676555736167655265706f7274456e74726965734d6178526573756c7473_41(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("DescribeImageUsageReportEntriesMaxResults")), _ => Err(input_value_error("DescribeImageUsageReportEntriesMaxResults")) } }
fn convert_describeimageusagereportsimageidstringlist_4465736372696265496d61676555736167655265706f727473496d6167654964537472696e674c697374_42(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_imageid_496d6167654964_7(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DescribeImageUsageReportsImageIdStringList")) } }
fn convert_filterlist_46696c7465724c697374_10(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_ec2::types::Filter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_filter_46696c746572_6(value)).collect::<Result<Vec<aws_sdk_ec2::types::Filter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("FilterList")) } }
fn convert_filter_46696c746572_6(value: &inventory_core::record::Value) -> Result<aws_sdk_ec2::types::Filter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[17136, 29665]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_ec2::types::Filter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_values(Some(convert_valuestringlist_56616c7565537472696e674c697374_15(field_value)?)), None if false => return Err(input_value_error("missing required field Values")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("Filter")) } }
fn convert_imageid_496d6167654964_7(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ImageId")) } }
fn convert_imageusagereportidstringlist_496d61676555736167655265706f72744964537472696e674c697374_28(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_imageusagereportid_496d61676555736167655265706f72744964_18(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ImageUsageReportIdStringList")) } }
fn convert_imageusagereportid_496d61676555736167655265706f72744964_18(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ImageUsageReportId")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_valuestringlist_56616c7565537472696e674c697374_15(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_string_537472696e67_6(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ValueStringList")) } }
pub(super) fn convert_describe_image_usage_report_entries(output: &aws_sdk_ec2::operation::describe_image_usage_report_entries::DescribeImageUsageReportEntriesOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(12513).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.image_usage_report_entries.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0397(member, 0, exclusions, excluded_fields)?)));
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
    let builder = client.describe_image_usage_report_entries();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[8393, 10655, 12473, 16053, 17477, 21887];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(8393).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_dry_run(Some(convert_boolean_426f6f6c65616e_7(field_value)?)), None if false => return Err(input_value_error("missing required field DryRun")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_filterlist_46696c7465724c697374_10(field_value)?)), None if false => return Err(input_value_error("missing required field Filters")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12473).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_image_ids(Some(convert_describeimageusagereportsimageidstringlist_4465736372696265496d61676555736167655265706f727473496d6167654964537472696e674c697374_42(field_value)?)), None if false => return Err(input_value_error("missing required field ImageIds")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_describeimageusagereportentriesmaxresults_4465736372696265496d61676555736167655265706f7274456e74726965734d6178526573756c7473_41(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(21887).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_report_ids(Some(convert_imageusagereportidstringlist_496d61676555736167655265706f72744964537472696e674c697374_28(field_value)?)), None if false => return Err(input_value_error("missing required field ReportIds")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_describe_image_usage_report_entries(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
