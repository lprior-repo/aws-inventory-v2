use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_documentfilterlist_446f63756d656e7446696c7465724c697374_18(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_ssm::types::DocumentFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_documentfilter_446f63756d656e7446696c746572_14).collect::<Result<Vec<aws_sdk_ssm::types::DocumentFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DocumentFilterList")) } }
fn convert_documentfilter_446f63756d656e7446696c746572_14(value: &inventory_core::record::Value) -> Result<aws_sdk_ssm::types::DocumentFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[39430, 48484]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_ssm::types::DocumentFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39430).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_documentfilterkey_446f63756d656e7446696c7465724b6579_17(field_value)?)), None => return Err(input_value_error("missing required field key")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48484).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_value(Some(convert_documentfiltervalue_446f63756d656e7446696c74657256616c7565_19(field_value)?)), None => return Err(input_value_error("missing required field value")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("DocumentFilter")) } }
fn convert_documentfilterkey_446f63756d656e7446696c7465724b6579_17(value: &inventory_core::record::Value) -> Result<aws_sdk_ssm::types::DocumentFilterKey, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_ssm::types::DocumentFilterKey::from(value.as_str())), _ => Err(input_value_error("DocumentFilterKey")) } }
fn convert_documentfiltervalue_446f63756d656e7446696c74657256616c7565_19(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DocumentFilterValue")) } }
fn convert_documentkeyvaluesfilterlist_446f63756d656e744b657956616c75657346696c7465724c697374_27(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_ssm::types::DocumentKeyValuesFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_documentkeyvaluesfilter_446f63756d656e744b657956616c75657346696c746572_23).collect::<Result<Vec<aws_sdk_ssm::types::DocumentKeyValuesFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DocumentKeyValuesFilterList")) } }
fn convert_documentkeyvaluesfilter_446f63756d656e744b657956616c75657346696c746572_23(value: &inventory_core::record::Value) -> Result<aws_sdk_ssm::types::DocumentKeyValuesFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[14138, 29665]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_ssm::types::DocumentKeyValuesFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14138).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_documentkeyvaluesfilterkey_446f63756d656e744b657956616c75657346696c7465724b6579_26(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_values(Some(convert_documentkeyvaluesfiltervalues_446f63756d656e744b657956616c75657346696c74657256616c756573_29(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("DocumentKeyValuesFilter")) } }
fn convert_documentkeyvaluesfilterkey_446f63756d656e744b657956616c75657346696c7465724b6579_26(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DocumentKeyValuesFilterKey")) } }
fn convert_documentkeyvaluesfiltervalues_446f63756d656e744b657956616c75657346696c74657256616c756573_29(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_documentkeyvaluesfiltervalue_446f63756d656e744b657956616c75657346696c74657256616c7565_28).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DocumentKeyValuesFilterValues")) } }
fn convert_documentkeyvaluesfiltervalue_446f63756d656e744b657956616c75657346696c74657256616c7565_28(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DocumentKeyValuesFilterValue")) } }
fn convert_maxresults_4d6178526573756c7473_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResults")), _ => Err(input_value_error("MaxResults")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
pub(super) fn convert_list_documents(output: &aws_sdk_ssm::operation::list_documents::ListDocumentsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(8205).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.document_identifiers.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_001::convert_shape_0036(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_documents();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[8196, 10655, 16053, 17477];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(8196).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_document_filter_list(Some(convert_documentfilterlist_446f63756d656e7446696c7465724c697374_18(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_documentkeyvaluesfilterlist_446f63756d656e744b657956616c75657346696c7465724c697374_27(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresults_4d6178526573756c7473_10(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_documents(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
