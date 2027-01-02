use super::add;
use crate::inventory::{PageCommit, ScopeFinish, StoreError, WorkLease, WorkSpec};
use inventory_core::inventory::page_charge::{ChargeChild, ChildCharge};
use inventory_core::inventory::{ResourceKey, ScopeKey};

#[derive(Default)]
struct Size(usize);

impl Size {
    fn add_bytes(&mut self, bytes: usize) -> Result<(), StoreError> {
        self.0 = add(self.0, bytes)?;
        Ok(())
    }

    fn text(&mut self, value: &str) -> Result<(), StoreError> {
        self.add_bytes(value.len())
    }

    fn resource(&mut self, key: &ResourceKey) -> Result<(), StoreError> {
        for part in [
            key.account.as_str(),
            key.region.as_str(),
            key.kind.as_str(),
            key.id.as_str(),
        ] {
            self.text(part)?;
        }
        Ok(())
    }

    fn scope(&mut self, scope: &ScopeKey) -> Result<(), StoreError> {
        for part in [
            scope.account().as_str(),
            scope.region().as_str(),
            scope.service().as_str(),
            scope.operation().as_str(),
        ] {
            self.text(part)?;
        }
        if let Some(parent) = scope.parent() {
            self.resource(parent)?;
        }
        if let Some(branch) = scope.branch() {
            self.text(branch)?;
        }
        if scope.context().is_some() {
            self.add_bytes(32)?;
        }
        Ok(())
    }

    fn lease(&mut self, lease: &WorkLease) -> Result<(), StoreError> {
        self.text(lease.sweep().as_str())?;
        self.scope(lease.scope())?;
        self.add_bytes(lease.bindings().len())?;
        self.add_bytes(lease.context().len())?;
        self.add_bytes(lease.token().map_or(0, <[u8]>::len))
    }
}

impl ChargeChild for WorkSpec {
    fn work_charge(&self) -> ChildCharge<'_> {
        ChildCharge {
            sweep: self.sweep().as_str(),
            scope: self.scope(),
            bindings: self.bindings(),
            context: &self.context,
            token: self.token(),
            scope_member: self.scope_member.as_ref(),
            region_unavailable: self.is_region_unavailable(),
        }
    }
}

pub(super) fn page(page: &PageCommit, expected_children: &[ScopeKey]) -> Result<usize, StoreError> {
    let mut size = page
        .page_charge()
        .payload_bytes()
        .map_err(|_| StoreError::Invalid("commit batch size overflow"))?;
    for scope in expected_children {
        let mut child = Size::default();
        child.scope(scope)?;
        size = add(size, child.0)?;
    }
    Ok(size)
}

pub(super) fn finish(finish: &ScopeFinish) -> Result<usize, StoreError> {
    let mut size = Size::default();
    size.lease(&finish.lease)?;
    size.add_bytes(finish.detail.as_ref().map_or(0, String::len))?;
    size.add_bytes(
        finish
            .carry_forward
            .as_ref()
            .map_or(0, |sweep| sweep.as_str().len()),
    )?;
    Ok(size.0)
}
