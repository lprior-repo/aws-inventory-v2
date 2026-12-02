use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_imageassociatedresourcetypelist_496d6167654173736f6369617465645265736f75726365547970654c697374_31(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_workspaces::types::ImageAssociatedResourceType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_imageassociatedresourcetype_496d6167654173736f6369617465645265736f7572636554797065_27).collect::<Result<Vec<aws_sdk_workspaces::types::ImageAssociatedResourceType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ImageAssociatedResourceTypeList")) } }
fn convert_imageassociatedresourcetype_496d6167654173736f6369617465645265736f7572636554797065_27(value: &inventory_core::record::Value) -> Result<aws_sdk_workspaces::types::ImageAssociatedResourceType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_workspaces::types::ImageAssociatedResourceType::from(value.as_str())), _ => Err(input_value_error("ImageAssociatedResourceType")) } }
fn convert_workspaceimageid_576f726b7370616365496d6167654964_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("WorkspaceImageId")) } }
pub(super) fn convert_describe_image_associations(output: &aws_sdk_workspaces::operation::describe_image_associations::DescribeImageAssociationsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1867).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.associations.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_001::convert_shape_0075(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.describe_image_associations();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[1819, 12471];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1819).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_associated_resource_types(Some(convert_imageassociatedresourcetypelist_496d6167654173736f6369617465645265736f75726365547970654c697374_31(field_value)?)), None => return Err(input_value_error("missing required field AssociatedResourceTypes")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12471).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_image_id(Some(convert_workspaceimageid_576f726b7370616365496d6167654964_16(field_value)?)), None => return Err(input_value_error("missing required field ImageId")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_describe_image_associations(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
