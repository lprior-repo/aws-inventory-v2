use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_catalogname_436174616c6f674e616d65_11(value: &inventory_core::record::Value) -> Result<aws_sdk_partnercentralrevenuemeasurement::types::CatalogName, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_partnercentralrevenuemeasurement::types::CatalogName::from(value.as_str())), _ => Err(input_value_error("CatalogName")) } }
fn convert_clienttoken_436c69656e74546f6b656e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ClientToken")) } }
fn convert_marketplacerevenueshareproductentrylist_4d61726b6574706c616365526576656e7565536861726550726f64756374456e7472794c697374_39(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_partnercentralrevenuemeasurement::types::MarketplaceRevenueShareProductEntry>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_marketplacerevenueshareproductentry_4d61726b6574706c616365526576656e7565536861726550726f64756374456e747279_35(value)).collect::<Result<Vec<aws_sdk_partnercentralrevenuemeasurement::types::MarketplaceRevenueShareProductEntry>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("MarketplaceRevenueShareProductEntryList")) } }
fn convert_marketplacerevenueshareproductentry_4d61726b6574706c616365526576656e7565536861726550726f64756374456e747279_35(value: &inventory_core::record::Value) -> Result<aws_sdk_partnercentralrevenuemeasurement::types::MarketplaceRevenueShareProductEntry, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[317, 20170]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_partnercentralrevenuemeasurement::types::MarketplaceRevenueShareProductEntry::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(317).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_accounts(Some(convert_revenueshareproductaccountentrylist_526576656e7565536861726550726f647563744163636f756e74456e7472794c697374_35(field_value)?)), None if false => return Err(input_value_error("missing required field Accounts")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20170).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_product_id(Some(convert_marketplaceproductidentifier_4d61726b6574706c61636550726f647563744964656e746966696572_28(field_value)?)), None if true => return Err(input_value_error("missing required field ProductId")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("MarketplaceRevenueShareProductEntry")) } }
fn convert_marketplaceproductidentifier_4d61726b6574706c61636550726f647563744964656e746966696572_28(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("MarketplaceProductIdentifier")) } }
fn convert_revenueshareproductaccountentrylist_526576656e7565536861726550726f647563744163636f756e74456e7472794c697374_35(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_partnercentralrevenuemeasurement::types::RevenueShareProductAccountEntry>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_revenueshareproductaccountentry_526576656e7565536861726550726f647563744163636f756e74456e747279_31(value)).collect::<Result<Vec<aws_sdk_partnercentralrevenuemeasurement::types::RevenueShareProductAccountEntry>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("RevenueShareProductAccountEntryList")) } }
fn convert_revenueshareproductaccountentry_526576656e7565536861726550726f647563744163636f756e74456e747279_31(value: &inventory_core::record::Value) -> Result<aws_sdk_partnercentralrevenuemeasurement::types::RevenueShareProductAccountEntry, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[276, 311]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_partnercentralrevenuemeasurement::types::RevenueShareProductAccountEntry::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(276).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_account_ids(Some(convert_revenueshareproductaccountidlist_526576656e7565536861726550726f647563744163636f756e7449644c697374_32(field_value)?)), None if true => return Err(input_value_error("missing required field AccountIds")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(311).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_account_type(Some(convert_revenueshareproductaccounttype_526576656e7565536861726550726f647563744163636f756e7454797065_30(field_value)?)), None if true => return Err(input_value_error("missing required field AccountType")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("RevenueShareProductAccountEntry")) } }
fn convert_revenueshareproductaccountidlist_526576656e7565536861726550726f647563744163636f756e7449644c697374_32(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_revenueshareproductaccountid_526576656e7565536861726550726f647563744163636f756e744964_28(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("RevenueShareProductAccountIdList")) } }
fn convert_revenueshareproductaccountid_526576656e7565536861726550726f647563744163636f756e744964_28(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("RevenueShareProductAccountId")) } }
fn convert_revenueshareproductaccounttype_526576656e7565536861726550726f647563744163636f756e7454797065_30(value: &inventory_core::record::Value) -> Result<aws_sdk_partnercentralrevenuemeasurement::types::RevenueShareProductAccountType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_partnercentralrevenuemeasurement::types::RevenueShareProductAccountType::from(value.as_str())), _ => Err(input_value_error("RevenueShareProductAccountType")) } }
fn convert_taglist_5461674c697374_7(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_partnercentralrevenuemeasurement::types::Tag>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_tag_546167_3(value)).collect::<Result<Vec<aws_sdk_partnercentralrevenuemeasurement::types::Tag>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagList")) } }
fn convert_tag_546167_3(value: &inventory_core::record::Value) -> Result<aws_sdk_partnercentralrevenuemeasurement::types::Tag, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[14138, 29631]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_partnercentralrevenuemeasurement::types::Tag::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14138).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_tagkey_5461674b6579_6(field_value)?)), None if true => return Err(input_value_error("missing required field Key")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29631).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_value(Some(convert_tagvalue_54616756616c7565_8(field_value)?)), None if true => return Err(input_value_error("missing required field Value")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("Tag")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
pub(super) fn convert_create_marketplace_revenue_share(output: &aws_sdk_partnercentralrevenuemeasurement::operation::create_marketplace_revenue_share::CreateMarketplaceRevenueShareOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1663).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(3763).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.catalog.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0000(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5977).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.created_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0013(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14596).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.last_modified_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0013(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(20205).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.products.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0005(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22782).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.revision.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_marketplace_revenue_share();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[3763, 4299, 20205, 27120];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3763).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_catalog(Some(convert_catalogname_436174616c6f674e616d65_11(field_value)?)), None if true => return Err(input_value_error("missing required field Catalog")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4299).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_clienttoken_436c69656e74546f6b656e_11(field_value)?)), None if false => return Err(input_value_error("missing required field ClientToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20205).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_products(Some(convert_marketplacerevenueshareproductentrylist_4d61726b6574706c616365526576656e7565536861726550726f64756374456e7472794c697374_39(field_value)?)), None if true => return Err(input_value_error("missing required field Products")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_taglist_5461674c697374_7(field_value)?)), None if false => return Err(input_value_error("missing required field Tags")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_marketplace_revenue_share(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
