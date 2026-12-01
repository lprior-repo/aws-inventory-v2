use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_capabilitylist_4361706162696c6974794c697374_14(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_lambdamicrovms::types::Capability>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_capability_4361706162696c697479_10(value)).collect::<Result<Vec<aws_sdk_lambdamicrovms::types::Capability>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("CapabilityList")) } }
fn convert_capability_4361706162696c697479_10(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::Capability, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lambdamicrovms::types::Capability::from(value.as_str())), _ => Err(input_value_error("Capability")) } }
fn convert_codeartifact_436f64654172746966616374_12(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::CodeArtifact, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("CodeArtifact"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 48255 => Ok(aws_sdk_lambdamicrovms::types::CodeArtifact::Uri(convert_nonblankstring_4e6f6e426c616e6b537472696e67_14(value)?)), _ => Err(input_value_error("CodeArtifact")) } }, _ => Err(input_value_error("CodeArtifact")) } }
fn convert_cpuconfigurationlist_437075436f6e66696775726174696f6e4c697374_20(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_lambdamicrovms::types::CpuConfiguration>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_cpuconfiguration_437075436f6e66696775726174696f6e_16(value)).collect::<Result<Vec<aws_sdk_lambdamicrovms::types::CpuConfiguration>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("CpuConfigurationList")) } }
fn convert_cpuconfiguration_437075436f6e66696775726174696f6e_16(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::CpuConfiguration, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[31814]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lambdamicrovms::types::CpuConfiguration::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(31814).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_architecture(Some(convert_architecture_417263686974656374757265_12(field_value)?)), None if true => return Err(input_value_error("missing required field architecture")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("CpuConfiguration")) } }
fn convert_architecture_417263686974656374757265_12(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::Architecture, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lambdamicrovms::types::Architecture::from(value.as_str())), _ => Err(input_value_error("Architecture")) } }
fn convert_environmentvariablemap_456e7669726f6e6d656e745661726961626c654d6170_22(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("EnvironmentVariableMap")), }; Ok((convert_environmentvariablekey_456e7669726f6e6d656e745661726961626c654b6579_22(&key_value)?, convert_environmentvariablevalue_456e7669726f6e6d656e745661726961626c6556616c7565_24(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("EnvironmentVariableMap")) } }
fn convert_environmentvariablekey_456e7669726f6e6d656e745661726961626c654b6579_22(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("EnvironmentVariableKey")) } }
fn convert_environmentvariablevalue_456e7669726f6e6d656e745661726961626c6556616c7565_24(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("EnvironmentVariableValue")) } }
fn convert_hooks_486f6f6b73_5(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::Hooks, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[40889, 40892, 42655]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lambdamicrovms::types::Hooks::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40889).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_microvm_hooks(Some(convert_microvmhooks_4d6963726f766d486f6f6b73_12(field_value)?)), None if false => return Err(input_value_error("missing required field microvmHooks")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40892).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_microvm_image_hooks(Some(convert_microvmimagehooks_4d6963726f766d496d616765486f6f6b73_17(field_value)?)), None if false => return Err(input_value_error("missing required field microvmImageHooks")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_port(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field port")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("Hooks")) } }
fn convert_imagename_496d6167654e616d65_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ImageName")) } }
fn convert_integer_496e7465676572_7(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("Integer")), _ => Err(input_value_error("Integer")) } }
fn convert_kmskeyidentifier_4b6d734b65794964656e746966696572_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("KmsKeyIdentifier")) } }
fn convert_logging_4c6f6767696e67_7(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::Logging, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("Logging"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 33577 => Ok(aws_sdk_lambdamicrovms::types::Logging::CloudWatch(convert_cloudwatchlogging_436c6f756457617463684c6f6767696e67_17(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 35686 => Ok(aws_sdk_lambdamicrovms::types::Logging::Disabled(convert_loggingdisabled_4c6f6767696e6744697361626c6564_15(value)?)), _ => Err(input_value_error("Logging")) } }, _ => Err(input_value_error("Logging")) } }
fn convert_cloudwatchlogging_436c6f756457617463684c6f6767696e67_17(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::CloudWatchLogging, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[40159, 40188]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lambdamicrovms::types::CloudWatchLogging::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40159).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_log_group(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field logGroup")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40188).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_log_stream(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field logStream")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("CloudWatchLogging")) } }
fn convert_loggingdisabled_4c6f6767696e6744697361626c6564_15(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::LoggingDisabled, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lambdamicrovms::types::LoggingDisabled::builder();  Ok(builder.build()) }, _ => Err(input_value_error("LoggingDisabled")) } }
fn convert_microvmhooks_4d6963726f766d486f6f6b73_12(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::MicrovmHooks, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[44456, 44457, 44739, 44765, 46816, 46817, 47246, 47252]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lambdamicrovms::types::MicrovmHooks::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44456).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_resume(Some(convert_hookstate_486f6f6b5374617465_9(field_value)?)), None if false => return Err(input_value_error("missing required field resume")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44457).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_resume_timeout_in_seconds(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field resumeTimeoutInSeconds")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44739).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_run(Some(convert_hookstate_486f6f6b5374617465_9(field_value)?)), None if false => return Err(input_value_error("missing required field run")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44765).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_run_timeout_in_seconds(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field runTimeoutInSeconds")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46816).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_suspend(Some(convert_hookstate_486f6f6b5374617465_9(field_value)?)), None if false => return Err(input_value_error("missing required field suspend")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46817).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_suspend_timeout_in_seconds(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field suspendTimeoutInSeconds")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47246).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_terminate(Some(convert_hookstate_486f6f6b5374617465_9(field_value)?)), None if false => return Err(input_value_error("missing required field terminate")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47252).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_terminate_timeout_in_seconds(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field terminateTimeoutInSeconds")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("MicrovmHooks")) } }
fn convert_hookstate_486f6f6b5374617465_9(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::HookState, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lambdamicrovms::types::HookState::from(value.as_str())), _ => Err(input_value_error("HookState")) } }
fn convert_microvmimagehooks_4d6963726f766d496d616765486f6f6b73_17(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::MicrovmImageHooks, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[43510, 43511, 48450, 48457]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lambdamicrovms::types::MicrovmImageHooks::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43510).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_ready(Some(convert_hookstate_486f6f6b5374617465_9(field_value)?)), None if false => return Err(input_value_error("missing required field ready")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43511).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_ready_timeout_in_seconds(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field readyTimeoutInSeconds")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48450).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_validate(Some(convert_hookstate_486f6f6b5374617465_9(field_value)?)), None if false => return Err(input_value_error("missing required field validate")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48457).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_validate_timeout_in_seconds(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field validateTimeoutInSeconds")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("MicrovmImageHooks")) } }
fn convert_networkconnectorlist_4e6574776f726b436f6e6e6563746f724c697374_20(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_networkconnector_4e6574776f726b436f6e6e6563746f72_16(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("NetworkConnectorList")) } }
fn convert_networkconnector_4e6574776f726b436f6e6e6563746f72_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NetworkConnector")) } }
fn convert_nonblankstring_4e6f6e426c616e6b537472696e67_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NonBlankString")) } }
fn convert_resourceslist_5265736f75726365734c697374_13(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_lambdamicrovms::types::Resources>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_resources_5265736f7572636573_9(value)).collect::<Result<Vec<aws_sdk_lambdamicrovms::types::Resources>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ResourcesList")) } }
fn convert_resources_5265736f7572636573_9(value: &inventory_core::record::Value) -> Result<aws_sdk_lambdamicrovms::types::Resources, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[40956]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lambdamicrovms::types::Resources::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40956).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_minimum_memory_in_mib(Some(convert_integer_496e7465676572_7(field_value)?)), None if true => return Err(input_value_error("missing required field minimumMemoryInMiB")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("Resources")) } }
fn convert_rolearn_526f6c6541726e_7(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("RoleArn")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_tags_54616773_4(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("Tags")), }; Ok((convert_tagkey_5461674b6579_6(&key_value)?, convert_tagvalue_54616756616c7565_8(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("Tags")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
fn convert_version_56657273696f6e_7(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Version")) } }
pub(super) fn convert_create_microvm_image(output: &aws_sdk_lambdamicrovms::operation::create_microvm_image::CreateMicrovmImageOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(31067).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.additional_os_capabilities.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0002(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(32583).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.base_image_arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(32584).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.base_image_version.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(32977).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.build_role_arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(33623).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.code_artifact.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0004(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(34508).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.cpu_configurations.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0006(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(34552).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.created_at;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0030(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.description.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(36077).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.egress_network_connectors.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0021(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(36454).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.environment_variables.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0008(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(38009).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.hooks.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0011(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(38239).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.image_arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(38318).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.image_version;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(39483).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.kms_key_identifier.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(39793).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.latest_active_image_version.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(39811).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.latest_failed_image_version.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(40203).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.logging.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0015(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(44349).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.resources.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0024(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(46304).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.state;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0019(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.tags.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0029(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(48198).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.updated_at.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0030(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_microvm_image();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[31067, 32583, 32584, 32977, 33496, 33623, 34508, 35469, 36077, 36454, 38009, 39483, 40203, 41185, 44349, 46936];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(31067).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_additional_os_capabilities(Some(convert_capabilitylist_4361706162696c6974794c697374_14(field_value)?)), None if false => return Err(input_value_error("missing required field additionalOsCapabilities")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32583).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_base_image_arn(Some(convert_nonblankstring_4e6f6e426c616e6b537472696e67_14(field_value)?)), None if true => return Err(input_value_error("missing required field baseImageArn")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32584).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_base_image_version(Some(convert_version_56657273696f6e_7(field_value)?)), None if false => return Err(input_value_error("missing required field baseImageVersion")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32977).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_build_role_arn(Some(convert_rolearn_526f6c6541726e_7(field_value)?)), None if true => return Err(input_value_error("missing required field buildRoleArn")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33496).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field clientToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33623).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_code_artifact(Some(convert_codeartifact_436f64654172746966616374_12(field_value)?)), None if true => return Err(input_value_error("missing required field codeArtifact")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(34508).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_cpu_configurations(Some(convert_cpuconfigurationlist_437075436f6e66696775726174696f6e4c697374_20(field_value)?)), None if false => return Err(input_value_error("missing required field cpuConfigurations")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field description")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(36077).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_egress_network_connectors(Some(convert_networkconnectorlist_4e6574776f726b436f6e6e6563746f724c697374_20(field_value)?)), None if false => return Err(input_value_error("missing required field egressNetworkConnectors")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(36454).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_environment_variables(Some(convert_environmentvariablemap_456e7669726f6e6d656e745661726961626c654d6170_22(field_value)?)), None if false => return Err(input_value_error("missing required field environmentVariables")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(38009).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_hooks(Some(convert_hooks_486f6f6b73_5(field_value)?)), None if false => return Err(input_value_error("missing required field hooks")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39483).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_kms_key_identifier(Some(convert_kmskeyidentifier_4b6d734b65794964656e746966696572_16(field_value)?)), None if false => return Err(input_value_error("missing required field kmsKeyIdentifier")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40203).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_logging(Some(convert_logging_4c6f6767696e67_7(field_value)?)), None if false => return Err(input_value_error("missing required field logging")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_imagename_496d6167654e616d65_9(field_value)?)), None if true => return Err(input_value_error("missing required field name")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44349).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_resources(Some(convert_resourceslist_5265736f75726365734c697374_13(field_value)?)), None if false => return Err(input_value_error("missing required field resources")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tags_54616773_4(field_value)?)), None if false => return Err(input_value_error("missing required field tags")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_microvm_image(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
