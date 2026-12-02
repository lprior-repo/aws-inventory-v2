use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_format_466f726d6174_6(value: &inventory_core::record::Value) -> Result<aws_sdk_applicationcostprofiler::types::Format, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_applicationcostprofiler::types::Format::from(value.as_str())), _ => Err(input_value_error("Format")) } }
fn convert_reportdescription_5265706f72744465736372697074696f6e_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ReportDescription")) } }
fn convert_reportfrequency_5265706f72744672657175656e6379_15(value: &inventory_core::record::Value) -> Result<aws_sdk_applicationcostprofiler::types::ReportFrequency, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_applicationcostprofiler::types::ReportFrequency::from(value.as_str())), _ => Err(input_value_error("ReportFrequency")) } }
fn convert_reportid_5265706f72744964_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ReportId")) } }
fn convert_s3location_53334c6f636174696f6e_10(value: &inventory_core::record::Value) -> Result<aws_sdk_applicationcostprofiler::types::S3Location, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[32931, 42766]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_applicationcostprofiler::types::S3Location::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32931).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_bucket(Some(convert_s3bucket_53334275636b6574_8(field_value)?)), None => return Err(input_value_error("missing required field bucket")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42766).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_prefix(Some(convert_s3prefix_5333507265666978_8(field_value)?)), None => return Err(input_value_error("missing required field prefix")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("S3Location")) } }
fn convert_s3bucket_53334275636b6574_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("S3Bucket")) } }
fn convert_s3prefix_5333507265666978_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("S3Prefix")) } }
pub(super) fn convert_put_report_definition(output: &aws_sdk_applicationcostprofiler::operation::put_report_definition::PutReportDefinitionOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(44052).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.report_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.put_report_definition();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[35538, 37484, 44036, 44043, 44052];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35538).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_destination_s3_location(Some(convert_s3location_53334c6f636174696f6e_10(field_value)?)), None => return Err(input_value_error("missing required field destinationS3Location")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37484).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_format(Some(convert_format_466f726d6174_6(field_value)?)), None => return Err(input_value_error("missing required field format")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44036).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_report_description(Some(convert_reportdescription_5265706f72744465736372697074696f6e_17(field_value)?)), None => return Err(input_value_error("missing required field reportDescription")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44043).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_report_frequency(Some(convert_reportfrequency_5265706f72744672657175656e6379_15(field_value)?)), None => return Err(input_value_error("missing required field reportFrequency")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44052).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_report_id(Some(convert_reportid_5265706f72744964_8(field_value)?)), None => return Err(input_value_error("missing required field reportId")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_put_report_definition(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
