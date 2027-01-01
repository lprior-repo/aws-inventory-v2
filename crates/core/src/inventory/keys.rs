use super::{AccountId, InventoryError, Kind, OperationId, Region, ResourceId, ServiceId};

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResourceKey {
    pub account: AccountId,
    pub region: Region,
    pub kind: Kind,
    pub id: ResourceId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ResourceKeyHash([u8; 32]);

impl ResourceKeyHash {
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl ResourceKey {
    #[must_use]
    pub fn digest(&self) -> ResourceKeyHash {
        let mut hash = blake3::Hasher::new();
        hash.update(b"aws-inventory/resource-key/v1\0");
        [
            self.account.as_str(),
            self.region.as_str(),
            self.kind.as_str(),
            self.id.as_str(),
        ]
        .into_iter()
        .for_each(|part| {
            hash.update(part.as_bytes());
            hash.update(b"\0");
        });
        ResourceKeyHash(*hash.finalize().as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeKey {
    account: AccountId,
    region: Region,
    service: ServiceId,
    operation: OperationId,
    parent: Option<ResourceKey>,
    branch: Option<String>,
    context: Option<[u8; 32]>,
}

impl ScopeKey {
    pub fn new(
        account: AccountId,
        region: Region,
        service: ServiceId,
        operation: OperationId,
        parent: Option<ResourceKey>,
    ) -> Result<Self, InventoryError> {
        check_parent(&account, parent.as_ref())?;
        Ok(Self {
            account,
            region,
            service,
            operation,
            parent,
            branch: None,
            context: None,
        })
    }

    #[must_use]
    pub const fn account(&self) -> &AccountId {
        &self.account
    }
    #[must_use]
    pub const fn region(&self) -> &Region {
        &self.region
    }
    #[must_use]
    pub const fn service(&self) -> &ServiceId {
        &self.service
    }
    #[must_use]
    pub const fn operation(&self) -> &OperationId {
        &self.operation
    }
    #[must_use]
    pub const fn parent(&self) -> Option<&ResourceKey> {
        self.parent.as_ref()
    }
    #[must_use]
    pub fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }
    pub fn with_branch(mut self, branch: String) -> Result<Self, InventoryError> {
        if branch.is_empty()
            || branch.len() > 64
            || !branch
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        {
            return Err(InventoryError::Branch);
        }
        self.branch = Some(branch);
        Ok(self)
    }
    pub fn context(&self) -> Option<crate::record::ContentHash> {
        self.context.map(crate::record::ContentHash::from_bytes)
    }
    #[must_use]
    pub const fn with_context(mut self, context: crate::record::ContentHash) -> Self {
        self.context = Some(*context.as_bytes());
        self
    }
}

fn check_parent(account: &AccountId, parent: Option<&ResourceKey>) -> Result<(), InventoryError> {
    if parent.is_some_and(|item_parent| &item_parent.account != account) {
        return Err(InventoryError::ParentAccount);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(millis: int))]
#[cfg_attr(flux, flux::invariant(0 <= millis))]
pub struct EpochMillis(#[cfg_attr(flux, flux::field(i64[millis]))] i64);

#[cfg(inventory_verus)]
verus! {
    impl View for EpochMillis {
        type V = int;

        closed spec fn view(&self) -> int {
            self.0 as int
        }
    }
}

impl EpochMillis {
    #[cfg_attr(flux, flux::sig(fn(value: i64) -> Result<EpochMillis[value], InventoryError>[0 <= value]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match result {
            Ok(instant) => 0 <= value && instant@ == value as int,
            Err(InventoryError::Time) => value < 0,
            Err(_) => false,
        },
    ))]
    pub const fn new(value: i64) -> Result<Self, InventoryError> {
        if value < 0 {
            return Err(InventoryError::Time);
        }
        Ok(Self(value))
    }

    #[cfg_attr(flux, flux::sig(fn(EpochMillis[@millis]) -> i64[millis]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(millis => ensures millis as int == self@,))]
    #[must_use]
    pub const fn value(self) -> i64 {
        self.0
    }
}
