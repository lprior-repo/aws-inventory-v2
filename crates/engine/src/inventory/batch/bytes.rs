use super::add;
use crate::inventory::{PageCommit, ScopeFinish, StoreError, WorkLease};
use inventory_core::inventory::{Observation, ReferenceTarget, ResourceKey, ScopeKey};

#[derive(Default)]
struct Size(usize);

impl Size {
    fn add(&mut self, bytes: usize) -> Result<(), StoreError> {
        self.0 = add(self.0, bytes)?;
        Ok(())
    }

    fn text(&mut self, value: &str) -> Result<(), StoreError> {
        self.add(value.len())
    }

    fn path(&mut self, length: usize) -> Result<(), StoreError> {
        self.add(
            length
                .checked_mul(4)
                .ok_or(StoreError::Invalid("commit path size overflow"))?,
        )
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
            self.add(32)?;
        }
        Ok(())
    }

    fn lease(&mut self, lease: &WorkLease) -> Result<(), StoreError> {
        self.text(lease.sweep().as_str())?;
        self.scope(lease.scope())?;
        self.add(lease.bindings().len())?;
        self.add(lease.context().len())?;
        self.add(lease.token().map_or(0, <[u8]>::len))
    }

    fn observation(&mut self, observation: &Observation) -> Result<(), StoreError> {
        self.resource(observation.key())?;
        self.add(observation.record().as_bytes().len())?;
        if let Some(name) = observation.name() {
            self.text(name)?;
        }
        for path in observation.hash_exclusions().paths() {
            self.path(path.len())?;
        }
        for exclusion in observation.hash_exclusions().map_keys() {
            self.path(exclusion.path().len())?;
            self.text(exclusion.key())?;
        }
        Ok(())
    }

    fn target(&mut self, target: &ReferenceTarget) -> Result<(), StoreError> {
        for part in [
            target.account().as_str(),
            target.region().as_str(),
            target.kind().as_str(),
            target.value().as_str(),
        ] {
            self.text(part)?;
        }
        self.path(target.path().len())?;
        for kind in target.candidate_kinds() {
            self.text(kind.as_str())?;
        }
        for term in target.components() {
            self.path(term.path.len())?;
            self.text(term.value.as_str())?;
        }
        Ok(())
    }
}

pub(super) fn page(page: &PageCommit) -> Result<usize, StoreError> {
    let mut size = Size::default();
    size.lease(&page.lease)?;
    size.add(page.next_token.as_ref().map_or(0, Vec::len))?;
    for observation in &page.observations {
        size.observation(observation)?;
    }
    for edge in &page.edges {
        size.resource(&edge.from)?;
        size.resource(&edge.to)?;
        size.text(edge.relation.as_str())?;
    }
    for reference in &page.unresolved {
        size.resource(&reference.from)?;
        size.text(reference.relation.as_str())?;
        size.target(&reference.target)?;
    }
    for tags in &page.tags {
        size.resource(tags.resource())?;
        for tag in tags.tags() {
            size.text(tag.key())?;
            size.text(tag.value())?;
        }
    }
    for child in &page.children {
        size.text(child.sweep().as_str())?;
        size.scope(child.scope())?;
        size.add(child.bindings.len())?;
        size.add(child.context.len())?;
        size.add(child.token.as_ref().map_or(0, Vec::len))?;
        if let Some(member) = &child.scope_member {
            size.text(member.as_str())?;
        }
    }
    Ok(size.0)
}

pub(super) fn finish(finish: &ScopeFinish) -> Result<usize, StoreError> {
    let mut size = Size::default();
    size.lease(&finish.lease)?;
    size.add(finish.detail.as_ref().map_or(0, String::len))?;
    Ok(size.0)
}
