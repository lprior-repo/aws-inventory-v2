use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

use super::decision::regional_offer_matches;
use super::json::{Map, Value};
use super::{
    Attribute, IndexBudget, MAX_DIMENSIONS_PER_PRODUCT, MAX_INDEXED_DIMENSIONS,
    MAX_INDEXED_TEXT_BYTES, OfferListError, attribute, charge, checked_sum, copy_items, copy_text,
    string, validate_collection_size,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProductScope {
    Regional,
    TransferFrom,
    TransferTo,
    Shared,
}

pub(super) struct ScopedProduct {
    pub(super) scope: ProductScope,
    pub(super) dimensions: Vec<Attribute>,
}

#[derive(Default)]
struct ScopeFields<'a> {
    region: Option<&'a str>,
    location: Option<&'a str>,
    from: Option<&'a str>,
    to: Option<&'a str>,
    transfer_type: Option<&'a str>,
}

impl<'a> ScopeFields<'a> {
    fn record(&mut self, key: &str, value: &'a str) {
        match key {
            "regionCode" => self.region = Some(value),
            "location" => self.location = Some(value),
            "fromRegionCode" => self.from = Some(value),
            "toRegionCode" => self.to = Some(value),
            "transferType" => self.transfer_type = Some(value),
            _ => {}
        }
    }

    fn classify(
        self,
        partition: Partition,
        requested_region: &Region,
    ) -> Result<Option<ProductScope>, OfferListError> {
        let (owner, scope) = match (
            self.region,
            self.from,
            self.to,
            self.location,
            self.transfer_type,
        ) {
            (Some(""), None, None, Some("Any"), None) => return Ok(Some(ProductScope::Shared)),
            (_, _, _, Some("Any"), _)
            | (_, None, None, _, Some("InterRegion Outbound" | "InterRegion Inbound")) => {
                return Err(OfferListError::InvalidScope);
            }
            (Some("global"), None, None, _, _) => return Ok(None),
            (Some(region), None, None, _, _) => {
                validate_region(partition, region)?;
                (region, ProductScope::Regional)
            }
            (None, Some(from), Some(to), _, Some(direction)) => {
                transfer_owner(partition, from, to, direction)?
            }
            _ => return Err(OfferListError::InvalidScope),
        };
        Ok(regional_offer_matches(owner == requested_region.as_str()).then_some(scope))
    }
}

fn transfer_owner<'a>(
    partition: Partition,
    from: &'a str,
    to: &'a str,
    direction: &str,
) -> Result<(&'a str, ProductScope), OfferListError> {
    validate_region(partition, from)?;
    validate_region(partition, to)?;
    if from == to {
        return Err(OfferListError::InvalidScope);
    }
    match direction {
        "InterRegion Outbound" => Ok((from, ProductScope::TransferFrom)),
        "InterRegion Inbound" => Ok((to, ProductScope::TransferTo)),
        _ => Err(OfferListError::InvalidScope),
    }
}

fn validate_region(partition: Partition, region: &str) -> Result<(), OfferListError> {
    if Region::is_valid(region) && partition.accepts_region(region) {
        Ok(())
    } else {
        Err(OfferListError::InvalidScope)
    }
}

pub(super) fn product_attributes(
    values: &Map<String, Value>,
    partition: Partition,
    requested_region: &Region,
    budget: &mut IndexBudget,
) -> Result<Option<ScopedProduct>, OfferListError> {
    validate_collection_size(values.len(), MAX_DIMENSIONS_PER_PRODUCT)?;
    let mut fields = ScopeFields::default();
    let mut bytes = 0;
    for (key, value) in values {
        let inner_value = match key.as_str() {
            "regionCode" | "fromRegionCode" | "toRegionCode" if value.as_str() == Some("") => "",
            _ => attribute(key, value)?,
        };
        bytes = checked_sum([bytes, key.len(), inner_value.len()])?;
        fields.record(key, inner_value);
    }
    let regional = fields.from.is_some()
        || matches!(fields.region, Some(code) if !matches!(code, "" | "global"));
    let scope = fields.classify(partition, requested_region)?;
    budget.partition_bound |= regional;
    charge(&mut budget.dimensions, values.len(), MAX_INDEXED_DIMENSIONS)?;
    charge(&mut budget.text_bytes, bytes, MAX_INDEXED_TEXT_BYTES)?;
    let Some(present_scope) = scope else {
        return Ok(None);
    };
    let mut dimensions = copy_items(
        values
            .iter()
            .map(|(key, value)| Ok((copy_text(key)?, copy_text(string(value)?)?))),
    )?;
    dimensions.sort_unstable();
    Ok(Some(ScopedProduct {
        scope: present_scope,
        dimensions,
    }))
}
