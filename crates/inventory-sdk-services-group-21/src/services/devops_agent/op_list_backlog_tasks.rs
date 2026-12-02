use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_agentspaceidentifier_4167656e7453706163654964656e746966696572_20(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AgentSpaceIdentifier")) } }
fn convert_integer_496e7465676572_7(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("Integer")), _ => Err(input_value_error("Integer")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
fn convert_taskfilter_5461736b46696c746572_10(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsagent::types::TaskFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[34551, 34556, 42847, 42867, 46358, 47138]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_devopsagent::types::TaskFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(34551).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_created_after(Some(convert_backlogtimestamp_4261636b4c6f6754696d657374616d70_16(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(34556).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_created_before(Some(convert_backlogtimestamp_4261636b4c6f6754696d657374616d70_16(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42847).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_primary_task_id(Some(convert_resourceid_5265736f757263654964_10(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42867).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_priority(Some(convert_prioritylist_5072696f726974794c697374_12(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_status(Some(convert_taskstatuslist_5461736b5374617475734c697374_14(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47138).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_task_type(Some(convert_tasktypelist_5461736b547970654c697374_12(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("TaskFilter")) } }
fn convert_backlogtimestamp_4261636b4c6f6754696d657374616d70_16(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsagent::primitives::DateTime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Time(value) => Ok(aws_sdk_devopsagent::primitives::DateTime::from_secs_and_nanos(value.seconds(), value.nanoseconds())), _ => Err(input_value_error("BackLogTimestamp")) } }
fn convert_prioritylist_5072696f726974794c697374_12(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_devopsagent::types::Priority>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_priority_5072696f72697479_8).collect::<Result<Vec<aws_sdk_devopsagent::types::Priority>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("PriorityList")) } }
fn convert_priority_5072696f72697479_8(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsagent::types::Priority, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_devopsagent::types::Priority::from(value.as_str())), _ => Err(input_value_error("Priority")) } }
fn convert_resourceid_5265736f757263654964_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceId")) } }
fn convert_tasksortfield_5461736b536f72744669656c64_13(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsagent::types::TaskSortField, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_devopsagent::types::TaskSortField::from(value.as_str())), _ => Err(input_value_error("TaskSortField")) } }
fn convert_tasksortorder_5461736b536f72744f72646572_13(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsagent::types::TaskSortOrder, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_devopsagent::types::TaskSortOrder::from(value.as_str())), _ => Err(input_value_error("TaskSortOrder")) } }
fn convert_taskstatuslist_5461736b5374617475734c697374_14(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_devopsagent::types::TaskStatus>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_taskstatus_5461736b537461747573_10).collect::<Result<Vec<aws_sdk_devopsagent::types::TaskStatus>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TaskStatusList")) } }
fn convert_taskstatus_5461736b537461747573_10(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsagent::types::TaskStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_devopsagent::types::TaskStatus::from(value.as_str())), _ => Err(input_value_error("TaskStatus")) } }
fn convert_tasktypelist_5461736b547970654c697374_12(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_devopsagent::types::TaskType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_tasktype_5461736b54797065_8).collect::<Result<Vec<aws_sdk_devopsagent::types::TaskType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TaskTypeList")) } }
fn convert_tasktype_5461736b54797065_8(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsagent::types::TaskType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_devopsagent::types::TaskType::from(value.as_str())), _ => Err(input_value_error("TaskType")) } }
pub(super) fn convert_list_backlog_tasks(output: &aws_sdk_devopsagent::operation::list_backlog_tasks::ListBacklogTasksOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(47142).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.tasks;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_003::convert_shape_0115(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_backlog_tasks();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[31234, 37248, 39966, 41342, 41858, 45890];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(31234).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_agent_space_id(Some(convert_agentspaceidentifier_4167656e7453706163654964656e746966696572_20(field_value)?)), None => return Err(input_value_error("missing required field agentSpaceId")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37248).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter(Some(convert_taskfilter_5461736b46696c746572_10(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39966).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_limit(Some(convert_integer_496e7465676572_7(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41858).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_order(Some(convert_tasksortorder_5461736b536f72744f72646572_13(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(45890).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sort_field(Some(convert_tasksortfield_5461736b536f72744669656c64_13(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_backlog_tasks(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
