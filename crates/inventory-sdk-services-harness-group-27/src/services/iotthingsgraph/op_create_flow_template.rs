use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_definitiondocument_446566696e6974696f6e446f63756d656e74_18(value: &inventory_core::record::Value) -> Result<aws_sdk_iotthingsgraph::types::DefinitionDocument, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[39591, 47344]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_iotthingsgraph::types::DefinitionDocument::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39591).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_language(Some(convert_definitionlanguage_446566696e6974696f6e4c616e6775616765_18(field_value)?)), None => return Err(input_value_error("missing required field language")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47344).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_text(Some(convert_definitiontext_446566696e6974696f6e54657874_14(field_value)?)), None => return Err(input_value_error("missing required field text")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("DefinitionDocument")) } }
fn convert_definitionlanguage_446566696e6974696f6e4c616e6775616765_18(value: &inventory_core::record::Value) -> Result<aws_sdk_iotthingsgraph::types::DefinitionLanguage, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_iotthingsgraph::types::DefinitionLanguage::from(value.as_str())), _ => Err(input_value_error("DefinitionLanguage")) } }
fn convert_definitiontext_446566696e6974696f6e54657874_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DefinitionText")) } }
fn convert_version_56657273696f6e_7(value: &inventory_core::record::Value) -> Result<i64, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i64>::try_from(*value).map_err(|_| input_value_error("Version")), _ => Err(input_value_error("Version")) } }
pub(super) fn convert_create_flow_template(output: &aws_sdk_iotthingsgraph::operation::create_flow_template::CreateFlowTemplateOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(46730).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.summary.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0000(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


#[expect(deprecated, reason = "AWS marks this API deprecated; inventory still exercises it")]
pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_flow_template();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[33842, 35278];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33842).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_compatible_namespace_version(Some(convert_version_56657273696f6e_7(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35278).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_definition(Some(convert_definitiondocument_446566696e6974696f6e446f63756d656e74_18(field_value)?)), None => return Err(input_value_error("missing required field definition")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_flow_template(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
