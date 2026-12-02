use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_integer_496e7465676572_7(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("Integer")), _ => Err(input_value_error("Integer")) } }
fn convert_routernetworkinterfacefilterlist_526f757465724e6574776f726b496e7465726661636546696c7465724c697374_32(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_mediaconnect::types::RouterNetworkInterfaceFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_routernetworkinterfacefilter_526f757465724e6574776f726b496e7465726661636546696c746572_28).collect::<Result<Vec<aws_sdk_mediaconnect::types::RouterNetworkInterfaceFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("RouterNetworkInterfaceFilterList")) } }
fn convert_routernetworkinterfacefilter_526f757465724e6574776f726b496e7465726661636546696c746572_28(value: &inventory_core::record::Value) -> Result<aws_sdk_mediaconnect::types::RouterNetworkInterfaceFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("RouterNetworkInterfaceFilter"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 17138 => Ok(aws_sdk_mediaconnect::types::RouterNetworkInterfaceFilter::NameContains(convert_stringlist_537472696e674c697374_10(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 17318 => Ok(aws_sdk_mediaconnect::types::RouterNetworkInterfaceFilter::NetworkInterfaceTypes(convert_routernetworkinterfacetypelist_526f757465724e6574776f726b496e74657266616365547970654c697374_30(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 21416 => Ok(aws_sdk_mediaconnect::types::RouterNetworkInterfaceFilter::RegionNames(convert_stringlist_537472696e674c697374_10(value)?)), _ => Err(input_value_error("RouterNetworkInterfaceFilter")) } }, _ => Err(input_value_error("RouterNetworkInterfaceFilter")) } }
fn convert_routernetworkinterfacetypelist_526f757465724e6574776f726b496e74657266616365547970654c697374_30(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_mediaconnect::types::RouterNetworkInterfaceType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_routernetworkinterfacetype_526f757465724e6574776f726b496e7465726661636554797065_26).collect::<Result<Vec<aws_sdk_mediaconnect::types::RouterNetworkInterfaceType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("RouterNetworkInterfaceTypeList")) } }
fn convert_routernetworkinterfacetype_526f757465724e6574776f726b496e7465726661636554797065_26(value: &inventory_core::record::Value) -> Result<aws_sdk_mediaconnect::types::RouterNetworkInterfaceType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_mediaconnect::types::RouterNetworkInterfaceType::from(value.as_str())), _ => Err(input_value_error("RouterNetworkInterfaceType")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_stringlist_537472696e674c697374_10(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_string_737472696e67_6).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("StringList")) } }
fn convert_string_737472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("string")) } }
pub(super) fn convert_list_router_network_interfaces(output: &aws_sdk_mediaconnect::operation::list_router_network_interfaces::ListRouterNetworkInterfacesOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(23029).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.router_network_interfaces;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_002::convert_shape_0076(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_router_network_interfaces();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[10655, 16053, 17477];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_routernetworkinterfacefilterlist_526f757465724e6574776f726b496e7465726661636546696c7465724c697374_32(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_integer_496e7465676572_7(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_string_537472696e67_6(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_router_network_interfaces(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
