use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_defaultpoliciestypevalues_44656661756c74506f6c69636965735479706556616c756573_25(value: &inventory_core::record::Value) -> Result<aws_sdk_dlm::types::DefaultPoliciesTypeValues, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_dlm::types::DefaultPoliciesTypeValues::from(value.as_str())), _ => Err(input_value_error("DefaultPoliciesTypeValues")) } }
fn convert_gettablepolicystatevalues_4765747461626c65506f6c696379537461746556616c756573_25(value: &inventory_core::record::Value) -> Result<aws_sdk_dlm::types::GettablePolicyStateValues, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_dlm::types::GettablePolicyStateValues::from(value.as_str())), _ => Err(input_value_error("GettablePolicyStateValues")) } }
fn convert_policyidlist_506f6c69637949644c697374_12(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_policyid_506f6c6963794964_8(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("PolicyIdList")) } }
fn convert_policyid_506f6c6963794964_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PolicyId")) } }
fn convert_resourcetypevalueslist_5265736f757263655479706556616c7565734c697374_22(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_dlm::types::ResourceTypeValues>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_resourcetypevalues_5265736f757263655479706556616c756573_18(value)).collect::<Result<Vec<aws_sdk_dlm::types::ResourceTypeValues>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ResourceTypeValuesList")) } }
fn convert_resourcetypevalues_5265736f757263655479706556616c756573_18(value: &inventory_core::record::Value) -> Result<aws_sdk_dlm::types::ResourceTypeValues, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_dlm::types::ResourceTypeValues::from(value.as_str())), _ => Err(input_value_error("ResourceTypeValues")) } }
fn convert_tagstoaddfilterlist_54616773546f41646446696c7465724c697374_19(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_tagfilter_54616746696c746572_9(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagsToAddFilterList")) } }
fn convert_tagfilter_54616746696c746572_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagFilter")) } }
fn convert_targettagsfilterlist_5461726765745461677346696c7465724c697374_20(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_tagfilter_54616746696c746572_9(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TargetTagsFilterList")) } }
pub(super) fn convert_get_lifecycle_policies(output: &aws_sdk_dlm::operation::get_lifecycle_policies::GetLifecyclePoliciesOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(19534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.policies.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0003(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.get_lifecycle_policies();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[7191, 19561, 22468, 26130, 27125, 27360];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7191).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_default_policy_type(Some(convert_defaultpoliciestypevalues_44656661756c74506f6c69636965735479706556616c756573_25(field_value)?)), None if false => return Err(input_value_error("missing required field DefaultPolicyType")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(19561).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_policy_ids(Some(convert_policyidlist_506f6c69637949644c697374_12(field_value)?)), None if false => return Err(input_value_error("missing required field PolicyIds")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(22468).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_resource_types(Some(convert_resourcetypevalueslist_5265736f757263655479706556616c7565734c697374_22(field_value)?)), None if false => return Err(input_value_error("missing required field ResourceTypes")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_state(Some(convert_gettablepolicystatevalues_4765747461626c65506f6c696379537461746556616c756573_25(field_value)?)), None if false => return Err(input_value_error("missing required field State")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27125).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags_to_add(Some(convert_tagstoaddfilterlist_54616773546f41646446696c7465724c697374_19(field_value)?)), None if false => return Err(input_value_error("missing required field TagsToAdd")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27360).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_target_tags(Some(convert_targettagsfilterlist_5461726765745461677346696c7465724c697374_20(field_value)?)), None if false => return Err(input_value_error("missing required field TargetTags")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_get_lifecycle_policies(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
