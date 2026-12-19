use super::{
    AppError, ApplicationGroupingOutcome, ApplicationMembershipInput, ApprovedMapping,
    ServiceCatalogRef, StackRelationship, group_applications,
};
use crate::snapshot::s18::{CompleteInventory, InventoryMembership};
use inventory_core::inventory::ResourceKey;
use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InventoryBoundApplicationGrouping {
    outcome: ApplicationGroupingOutcome,
    generation: [u8; 32],
}

impl InventoryBoundApplicationGrouping {
    pub fn generation(&self) -> [u8; 32] {
        self.generation
    }

    pub fn outcome(&self) -> &ApplicationGroupingOutcome {
        &self.outcome
    }

    pub fn evaluated_resources(&self) -> &[ResourceKey] {
        self.outcome.evaluated_resources()
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum InventoryBoundGroupingError {
    #[error(transparent)]
    Grouping(#[from] AppError),
    #[error("resource membership is {membership:?}, not present in the authenticated inventory")]
    ResourceMembership {
        resource: ResourceKey,
        membership: InventoryMembership,
    },
}

pub fn group_applications_with_inventory(
    inputs: &[ApplicationMembershipInput],
    catalog: &ServiceCatalogRef,
    mappings: &[ApprovedMapping],
    stacks: &[StackRelationship],
    policy: &crate::ownership::u01::OwnershipPolicy,
    inventory: &CompleteInventory<'_>,
) -> Result<InventoryBoundApplicationGrouping, InventoryBoundGroupingError> {
    let outcome = group_applications(inputs, catalog, mappings, stacks, policy)?;
    for resource in outcome.evaluated_resources() {
        let membership = inventory.membership(resource);
        if membership != InventoryMembership::Present {
            return Err(InventoryBoundGroupingError::ResourceMembership {
                resource: resource.clone(),
                membership,
            });
        }
    }
    Ok(InventoryBoundApplicationGrouping {
        outcome,
        generation: inventory.generation(),
    })
}
