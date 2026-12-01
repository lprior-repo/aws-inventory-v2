use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_asoftimestamp_41734f6654696d657374616d70_13(value: &inventory_core::record::Value) -> Result<aws_sdk_invoicing::primitives::DateTime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Time(value) => Ok(aws_sdk_invoicing::primitives::DateTime::from_secs_and_nanos(value.seconds(), value.nanoseconds())), _ => Err(input_value_error("AsOfTimestamp")) } }
fn convert_filters_46696c74657273_7(value: &inventory_core::record::Value) -> Result<aws_sdk_invoicing::types::Filters, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[317, 2945, 13527, 17156]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_invoicing::types::Filters::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(317).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_accounts(Some(convert_accountidlist_4163636f756e7449644c697374_13(field_value)?)), None if false => return Err(input_value_error("missing required field Accounts")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(2945).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_bill_source_accounts(Some(convert_accountidlist_4163636f756e7449644c697374_13(field_value)?)), None if false => return Err(input_value_error("missing required field BillSourceAccounts")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(13527).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_invoice_receivers(Some(convert_accountidlist_4163636f756e7449644c697374_13(field_value)?)), None if false => return Err(input_value_error("missing required field InvoiceReceivers")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17156).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_names(Some(convert_invoiceunitnames_496e766f696365556e69744e616d6573_16(field_value)?)), None if false => return Err(input_value_error("missing required field Names")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("Filters")) } }
fn convert_accountidlist_4163636f756e7449644c697374_13(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_accountidstring_4163636f756e744964537472696e67_15(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("AccountIdList")) } }
fn convert_accountidstring_4163636f756e744964537472696e67_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AccountIdString")) } }
fn convert_invoiceunitnames_496e766f696365556e69744e616d6573_16(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_invoiceunitname_496e766f696365556e69744e616d65_15(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("InvoiceUnitNames")) } }
fn convert_invoiceunitname_496e766f696365556e69744e616d65_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("InvoiceUnitName")) } }
fn convert_maxresultsinteger_4d6178526573756c7473496e7465676572_17(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResultsInteger")), _ => Err(input_value_error("MaxResultsInteger")) } }
fn convert_nexttokenstring_4e657874546f6b656e537472696e67_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextTokenString")) } }
pub(super) fn convert_list_invoice_units(output: &aws_sdk_invoicing::operation::list_invoice_units::ListInvoiceUnitsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(13532).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.invoice_units.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0011(member, 0, exclusions, excluded_fields)?)));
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
    let builder = client.list_invoice_units();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[1699, 10655, 16053, 17477];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1699).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_as_of(Some(convert_asoftimestamp_41734f6654696d657374616d70_13(field_value)?)), None if false => return Err(input_value_error("missing required field AsOf")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_filters_46696c74657273_7(field_value)?)), None if false => return Err(input_value_error("missing required field Filters")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresultsinteger_4d6178526573756c7473496e7465676572_17(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttokenstring_4e657874546f6b656e537472696e67_15(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_invoice_units(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
