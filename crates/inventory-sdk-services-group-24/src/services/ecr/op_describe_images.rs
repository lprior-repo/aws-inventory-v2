use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_describeimagesfilter_4465736372696265496d6167657346696c746572_20(value: &inventory_core::record::Value) -> Result<aws_sdk_ecr::types::DescribeImagesFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[38304, 46932]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_ecr::types::DescribeImagesFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(38304).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_image_status(Some(convert_imagestatusfilter_496d61676553746174757346696c746572_17(field_value)?)), None if false => return Err(input_value_error("missing required field imageStatus")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46932).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tag_status(Some(convert_tagstatus_546167537461747573_9(field_value)?)), None if false => return Err(input_value_error("missing required field tagStatus")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("DescribeImagesFilter")) } }
fn convert_imageidentifierlist_496d6167654964656e7469666965724c697374_19(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_ecr::types::ImageIdentifier>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_imageidentifier_496d6167654964656e746966696572_15(value)).collect::<Result<Vec<aws_sdk_ecr::types::ImageIdentifier>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ImageIdentifierList")) } }
fn convert_imageidentifier_496d6167654964656e746966696572_15(value: &inventory_core::record::Value) -> Result<aws_sdk_ecr::types::ImageIdentifier, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[38246, 38306]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_ecr::types::ImageIdentifier::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(38246).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_image_digest(Some(convert_imagedigest_496d616765446967657374_11(field_value)?)), None if false => return Err(input_value_error("missing required field imageDigest")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(38306).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_image_tag(Some(convert_imagetag_496d616765546167_8(field_value)?)), None if false => return Err(input_value_error("missing required field imageTag")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ImageIdentifier")) } }
fn convert_imagedigest_496d616765446967657374_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ImageDigest")) } }
fn convert_imagestatusfilter_496d61676553746174757346696c746572_17(value: &inventory_core::record::Value) -> Result<aws_sdk_ecr::types::ImageStatusFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_ecr::types::ImageStatusFilter::from(value.as_str())), _ => Err(input_value_error("ImageStatusFilter")) } }
fn convert_imagetag_496d616765546167_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ImageTag")) } }
fn convert_maxresults_4d6178526573756c7473_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResults")), _ => Err(input_value_error("MaxResults")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
fn convert_registryid_52656769737472794964_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("RegistryId")) } }
fn convert_repositoryname_5265706f7369746f72794e616d65_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("RepositoryName")) } }
fn convert_tagstatus_546167537461747573_9(value: &inventory_core::record::Value) -> Result<aws_sdk_ecr::types::TagStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_ecr::types::TagStatus::from(value.as_str())), _ => Err(input_value_error("TagStatus")) } }
pub(super) fn convert_describe_images(output: &aws_sdk_ecr::operation::describe_images::DescribeImagesOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(38245).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.image_details.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0011(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.describe_images();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[37248, 38258, 40582, 41342, 43805, 44081];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37248).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter(Some(convert_describeimagesfilter_4465736372696265496d6167657346696c746572_20(field_value)?)), None if false => return Err(input_value_error("missing required field filter")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(38258).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_image_ids(Some(convert_imageidentifierlist_496d6167654964656e7469666965724c697374_19(field_value)?)), None if false => return Err(input_value_error("missing required field imageIds")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresults_4d6178526573756c7473_10(field_value)?)), None if false => return Err(input_value_error("missing required field maxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None if false => return Err(input_value_error("missing required field nextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43805).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_registry_id(Some(convert_registryid_52656769737472794964_10(field_value)?)), None if false => return Err(input_value_error("missing required field registryId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44081).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_repository_name(Some(convert_repositoryname_5265706f7369746f72794e616d65_14(field_value)?)), None if true => return Err(input_value_error("missing required field repositoryName")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_describe_images(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
