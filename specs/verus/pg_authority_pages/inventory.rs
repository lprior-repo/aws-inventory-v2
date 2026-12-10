pub(crate) mod work;
pub(crate) mod postgres;
pub(crate) use work::SweepId;

#[derive(Debug,thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error(transparent)]
    Inventory(#[from] inventory_core::inventory::InventoryError),
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
}

pub(crate) fn scope_bytes(scope: &inventory_core::inventory::ScopeKey)->Result<Vec<u8>,StoreError>{
    work::transitions::encode_scope(scope)
}
pub(crate) fn owner_bytes(raw: &[u8], bindings: &[u8])->Result<Vec<u8>,StoreError>{
    work::ownership_scope_bytes(&work::persisted_scope(raw)?,bindings)
}
