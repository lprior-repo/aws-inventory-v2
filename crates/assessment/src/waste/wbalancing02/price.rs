use super::public::BalanceError;
use crate::ops::networking_cost::{NetworkingEvidence, resolve_networking_price};
use crate::prices::p02::PriceIndex;
use crate::prices::p06::NetworkingFixedPrice;
use inventory_core::inventory::ResourceKey;

#[derive(Debug)]
pub struct BalancingPrice<'resource, 'index> {
    resource: &'resource ResourceKey,
    price: NetworkingFixedPrice<'index>,
}

impl<'resource, 'index> BalancingPrice<'resource, 'index> {
    pub fn resolve(
        index: &'index PriceIndex,
        resource: &'resource ResourceKey,
        evidence: NetworkingEvidence<'_>,
    ) -> Result<Self, BalanceError> {
        if evidence.resource != resource {
            return Err(BalanceError::ResourceMismatch);
        }
        let price = resolve_networking_price(index, evidence)?;
        Ok(Self { resource, price })
    }

    #[must_use]
    pub fn resource(&self) -> &ResourceKey {
        self.resource
    }

    pub(crate) fn fixed_price(&self) -> &NetworkingFixedPrice<'index> {
        &self.price
    }
}
