use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_anomalydetectorids_416e6f6d616c794465746563746f72496473_18(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_anomalydetectorid_416e6f6d616c794465746563746f724964_17(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("AnomalyDetectorIds")) } }
fn convert_anomalydetectorid_416e6f6d616c794465746563746f724964_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AnomalyDetectorId")) } }
fn convert_anomalydetectortypes_416e6f6d616c794465746563746f725479706573_20(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_cloudwatch::types::AnomalyDetectorType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_anomalydetectortype_416e6f6d616c794465746563746f7254797065_19(value)).collect::<Result<Vec<aws_sdk_cloudwatch::types::AnomalyDetectorType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("AnomalyDetectorTypes")) } }
fn convert_anomalydetectortype_416e6f6d616c794465746563746f7254797065_19(value: &inventory_core::record::Value) -> Result<aws_sdk_cloudwatch::types::AnomalyDetectorType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_cloudwatch::types::AnomalyDetectorType::from(value.as_str())), _ => Err(input_value_error("AnomalyDetectorType")) } }
fn convert_dimensions_44696d656e73696f6e73_10(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_cloudwatch::types::Dimension>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_dimension_44696d656e73696f6e_9(value)).collect::<Result<Vec<aws_sdk_cloudwatch::types::Dimension>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("Dimensions")) } }
fn convert_dimension_44696d656e73696f6e_9(value: &inventory_core::record::Value) -> Result<aws_sdk_cloudwatch::types::Dimension, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[17136, 29631]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_cloudwatch::types::Dimension::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_dimensionname_44696d656e73696f6e4e616d65_13(field_value)?)), None if true => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29631).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_value(Some(convert_dimensionvalue_44696d656e73696f6e56616c7565_14(field_value)?)), None if true => return Err(input_value_error("missing required field Value")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("Dimension")) } }
fn convert_dimensionname_44696d656e73696f6e4e616d65_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DimensionName")) } }
fn convert_dimensionvalue_44696d656e73696f6e56616c7565_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DimensionValue")) } }
fn convert_maxreturnedresultscount_4d617852657475726e6564526573756c7473436f756e74_23(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxReturnedResultsCount")), _ => Err(input_value_error("MaxReturnedResultsCount")) } }
fn convert_metricname_4d65747269634e616d65_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("MetricName")) } }
fn convert_namespace_4e616d657370616365_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Namespace")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
pub(super) fn convert_describe_anomaly_detectors(output: &aws_sdk_cloudwatch::operation::describe_anomaly_detectors::DescribeAnomalyDetectorsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1258).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.anomaly_detectors.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0030(member, 0, exclusions, excluded_fields)?)));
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
    let builder = client.describe_anomaly_detectors();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[1256, 1257, 7907, 16053, 16506, 17159, 17477];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1256).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_anomaly_detector_ids(Some(convert_anomalydetectorids_416e6f6d616c794465746563746f72496473_18(field_value)?)), None if false => return Err(input_value_error("missing required field AnomalyDetectorIds")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1257).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_anomaly_detector_types(Some(convert_anomalydetectortypes_416e6f6d616c794465746563746f725479706573_20(field_value)?)), None if false => return Err(input_value_error("missing required field AnomalyDetectorTypes")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7907).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_dimensions(Some(convert_dimensions_44696d656e73696f6e73_10(field_value)?)), None if false => return Err(input_value_error("missing required field Dimensions")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxreturnedresultscount_4d617852657475726e6564526573756c7473436f756e74_23(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16506).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_metric_name(Some(convert_metricname_4d65747269634e616d65_10(field_value)?)), None if false => return Err(input_value_error("missing required field MetricName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17159).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_namespace(Some(convert_namespace_4e616d657370616365_9(field_value)?)), None if false => return Err(input_value_error("missing required field Namespace")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_describe_anomaly_detectors(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
