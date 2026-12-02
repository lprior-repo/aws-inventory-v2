use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_booleantype_426f6f6c65616e54797065_11(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("BooleanType")) } }
fn convert_customkeystoreidtype_437573746f6d4b657953746f7265496454797065_20(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("CustomKeyStoreIdType")) } }
#[expect(deprecated, reason = "AWS marks this API deprecated; inventory still exercises it")]
fn convert_customermasterkeyspec_437573746f6d65724d61737465724b657953706563_21(value: &inventory_core::record::Value) -> Result<aws_sdk_kms::types::CustomerMasterKeySpec, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_kms::types::CustomerMasterKeySpec::from(value.as_str())), _ => Err(input_value_error("CustomerMasterKeySpec")) } }
fn convert_descriptiontype_4465736372697074696f6e54797065_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DescriptionType")) } }
fn convert_keyspec_4b657953706563_7(value: &inventory_core::record::Value) -> Result<aws_sdk_kms::types::KeySpec, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_kms::types::KeySpec::from(value.as_str())), _ => Err(input_value_error("KeySpec")) } }
fn convert_keyusagetype_4b6579557361676554797065_12(value: &inventory_core::record::Value) -> Result<aws_sdk_kms::types::KeyUsageType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_kms::types::KeyUsageType::from(value.as_str())), _ => Err(input_value_error("KeyUsageType")) } }
fn convert_nullablebooleantype_4e756c6c61626c65426f6f6c65616e54797065_19(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("NullableBooleanType")) } }
fn convert_origintype_4f726967696e54797065_10(value: &inventory_core::record::Value) -> Result<aws_sdk_kms::types::OriginType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_kms::types::OriginType::from(value.as_str())), _ => Err(input_value_error("OriginType")) } }
fn convert_policytype_506f6c69637954797065_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PolicyType")) } }
fn convert_taglist_5461674c697374_7(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_kms::types::Tag>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_tag_546167_3).collect::<Result<Vec<aws_sdk_kms::types::Tag>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagList")) } }
fn convert_tag_546167_3(value: &inventory_core::record::Value) -> Result<aws_sdk_kms::types::Tag, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[27087, 27112]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_kms::types::Tag::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27087).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tag_key(Some(convert_tagkeytype_5461674b657954797065_10(field_value)?)), None => return Err(input_value_error("missing required field TagKey")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27112).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tag_value(Some(convert_tagvaluetype_54616756616c756554797065_12(field_value)?)), None => return Err(input_value_error("missing required field TagValue")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("Tag")) } }
fn convert_tagkeytype_5461674b657954797065_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKeyType")) } }
fn convert_tagvaluetype_54616756616c756554797065_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValueType")) } }
fn convert_xkskeyidtype_586b734b6579496454797065_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("XksKeyIdType")) } }
pub(super) fn convert_create_key(output: &aws_sdk_kms::operation::create_key::CreateKeyOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(14193).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.key_metadata.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0011(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


#[expect(deprecated, reason = "AWS marks this API deprecated; inventory still exercises it")]
pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_key();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[3348, 6265, 6353, 7534, 14228, 14239, 17054, 18392, 19536, 27120, 30605];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3348).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_bypass_policy_lockout_safety_check(Some(convert_booleantype_426f6f6c65616e54797065_11(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(6265).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_custom_key_store_id(Some(convert_customkeystoreidtype_437573746f6d4b657953746f7265496454797065_20(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(6353).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_customer_master_key_spec(Some(convert_customermasterkeyspec_437573746f6d65724d61737465724b657953706563_21(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_descriptiontype_4465736372697074696f6e54797065_15(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14228).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key_spec(Some(convert_keyspec_4b657953706563_7(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14239).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key_usage(Some(convert_keyusagetype_4b6579557361676554797065_12(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17054).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_multi_region(Some(convert_nullablebooleantype_4e756c6c61626c65426f6f6c65616e54797065_19(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18392).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_origin(Some(convert_origintype_4f726967696e54797065_10(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(19536).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_policy(Some(convert_policytype_506f6c69637954797065_10(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_taglist_5461674c697374_7(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30605).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_xks_key_id(Some(convert_xkskeyidtype_586b734b6579496454797065_12(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_key(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
