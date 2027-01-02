use super::{Authority, PermissionError, matches_reference, source_matches, stages, unreviewed};
use crate::inventory::{SchemaRegistry, WorkLease};
use inventory_core::{
    catalog::runtime::{
        ArnRegionRule, ReferenceOwnerRule, RelationScope, RelationSource, RelationshipPlan,
    },
    inventory::{Observation, UnresolvedReference},
    record::FieldId,
};
use sha2::{Digest, Sha256};

pub(in crate::inventory) struct PageAuthority<'a> {
    registry: &'a SchemaRegistry,
    lease: &'a WorkLease,
    rules: &'a Authority,
    base: [u8; 32],
}

pub(in crate::inventory) struct SourceAuthority<'source, 'lease> {
    page: &'source PageAuthority<'lease>,
    source: &'source Observation,
    authority: [u8; 32],
}

pub(in crate::inventory) fn page_authority<'a>(
    registry: &'a SchemaRegistry,
    lease: &'a WorkLease,
    source_facet: &[u8],
) -> Result<Option<PageAuthority<'a>>, PermissionError> {
    let (rules, output) = registry.permissions.checked_stage(lease)?;
    if output != stages::Output::Metadata {
        return Ok(None);
    }
    Ok(Some(PageAuthority {
        registry,
        lease,
        rules,
        base: page_authority_base(registry.digest(), source_facet, lease.bindings())?,
    }))
}

fn page_authority_base(
    registry_digest: &[u8; 32],
    source_facet: &[u8],
    bindings: &[u8],
) -> Result<[u8; 32], PermissionError> {
    let mut hash = Sha256::new();
    hash.update(b"aws-inventory/page-authority/v3\0");
    hash.update(registry_digest);
    bytes(&mut hash, source_facet)?;
    hash.update(Sha256::digest(bindings));
    Ok(hash.finalize().into())
}

impl<'lease> PageAuthority<'lease> {
    pub(in crate::inventory) fn source<'source>(
        &'source self,
        source: &'source Observation,
    ) -> Result<SourceAuthority<'source, 'lease>, PermissionError> {
        self.validate_source(source)?;
        let mut hash = Sha256::new();
        hash.update(b"aws-inventory/source-payload-authority/v3\0");
        hash.update(self.base);
        let key = source.key();
        for value in [
            key.account.as_str(),
            key.region.as_str(),
            key.kind.as_str(),
            key.id.as_str(),
        ] {
            bytes(&mut hash, value.as_bytes())?;
        }
        bytes(&mut hash, source.record().as_bytes())?;
        Ok(SourceAuthority {
            page: self,
            source,
            authority: hash.finalize().into(),
        })
    }

    pub(in crate::inventory) fn validate_source(
        &self,
        source: &Observation,
    ) -> Result<(), PermissionError> {
        let kind = &source.key().kind;
        let emitted = self.rules.emissions.iter().any(|emission| {
            emission
                .matches_observed_kind(kind, source.record())
                .unwrap_or(false)
        });
        if emitted { Ok(()) } else { Err(unreviewed()) }
    }
}

impl SourceAuthority<'_, '_> {
    pub(in crate::inventory) fn source_authority(&self) -> &[u8; 32] {
        &self.authority
    }

    pub(in crate::inventory) fn reference_authority(
        &self,
        reference: &UnresolvedReference,
    ) -> Result<[u8; 32], PermissionError> {
        if self.source.key() != &reference.from {
            return Err(unreviewed());
        }
        let source = self.source;
        let mut hash = Sha256::new();
        hash.update(b"aws-inventory/source-reference-authority/v3\0");
        hash.update(self.authority);
        hash.update(super::provenance::proof(self.page.registry, reference));
        let mut matched = false;
        for rule in &self.page.rules.relations {
            if matches_reference(rule, reference)
                && source_matches(rule, self.page.lease, source, reference)?
            {
                hash.update([1]);
                relation(&mut hash, rule)?;
                matched = true;
            }
        }
        for rule in &self.page.rules.trust {
            if rule.reference(reference)
                && rule.declares(source, reference.target.value().as_str())?
            {
                hash.update([2]);
                path(&mut hash, rule.dependency_path())?;
                matched = true;
            }
        }
        if !matched {
            return Err(unreviewed());
        }
        hash.update([0]);
        Ok(hash.finalize().into())
    }
}

fn relation(hash: &mut Sha256, rule: &RelationshipPlan) -> Result<(), PermissionError> {
    bytes(hash, rule.source_kind.as_str().as_bytes())?;
    if rule.edge_source == inventory_core::inventory::EdgeSource::Model {
        hash.update(b"model-declared-reference\0");
    }
    hash.update([source_code(rule.source)]);
    path(hash, &rule.source_path)?;
    bytes(hash, rule.target_kind.as_str().as_bytes())?;
    length(hash, rule.target_kinds.len())?;
    for kind in rule.target_kinds.iter() {
        bytes(hash, kind.as_str().as_bytes())?;
    }
    path(hash, &rule.target_path)?;
    bytes(hash, rule.relation.as_str().as_bytes())?;
    hash.update([match rule.scope {
        RelationScope::AccountRegion => 0,
        RelationScope::Account => 1,
        RelationScope::HomeRegion => 2,
        RelationScope::ArnRegion => 3,
        RelationScope::UrlRegion => 4,
    }]);
    match &rule.owner {
        ReferenceOwnerRule::ExecutionAccount => hash.update([0]),
        ReferenceOwnerRule::Arn(owner) => {
            hash.update([1]);
            bytes(hash, owner.partition.as_bytes())?;
            bytes(hash, owner.service.as_bytes())?;
            bytes(hash, owner.resource_prefix.as_bytes())?;
            hash.update([match owner.region {
                ArnRegionRule::Source => 0,
                ArnRegionRule::Global => 1,
            }]);
        }
    }
    if rule.source == RelationSource::Parent
        || rule.guard.is_some()
        || !rule.components.is_empty()
        || !matches!(
            rule.target_mode,
            inventory_core::catalog::runtime::RelationTargetMode::SelectedFields
                | inventory_core::catalog::runtime::RelationTargetMode::SelectedRootText
        )
    {
        hash.update(b"typed-relation-v4");
        hash.update([
            path_mode(rule.source_path_mode),
            target_mode(rule.target_mode),
        ]);
        length(hash, rule.components.len())?;
        for term in &rule.components {
            hash.update([
                source_code(term.source),
                path_mode(term.source_path_mode),
                target_mode(term.target_mode),
            ]);
            path(hash, &term.source_path)?;
            path(hash, &term.target_path)?;
        }
        if let Some(guard) = &rule.guard {
            hash.update([1, source_code(guard.source), path_mode(guard.path_mode)]);
            path(hash, &guard.path)?;
            bytes(hash, guard.equals.as_bytes())?;
        } else {
            hash.update([0]);
        }
    }
    Ok(())
}

fn source_code(source: RelationSource) -> u8 {
    match source {
        RelationSource::SelectedOutput => 0,
        RelationSource::Request => 1,
        RelationSource::Parent => 2,
    }
}
fn path_mode(mode: inventory_core::catalog::runtime::RelationPathMode) -> u8 {
    match mode {
        inventory_core::catalog::runtime::RelationPathMode::Fields => 0,
        inventory_core::catalog::runtime::RelationPathMode::RootText => 1,
        inventory_core::catalog::runtime::RelationPathMode::JsonDoc => 2,
    }
}
fn target_mode(mode: inventory_core::catalog::runtime::RelationTargetMode) -> u8 {
    match mode {
        inventory_core::catalog::runtime::RelationTargetMode::SelectedFields => 0,
        inventory_core::catalog::runtime::RelationTargetMode::SelectedRootText => 1,
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextFields => 2,
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextRootText => 3,
        inventory_core::catalog::runtime::RelationTargetMode::CanonicalId => 4,
    }
}

fn length(hash: &mut Sha256, value: usize) -> Result<(), PermissionError> {
    let converted_value = u32::try_from(value)
        .map_err(|_| PermissionError::Invalid("relationship authority exceeds encoding bounds"))?;
    hash.update(converted_value.to_le_bytes());
    Ok(())
}

fn bytes(hash: &mut Sha256, value: &[u8]) -> Result<(), PermissionError> {
    length(hash, value.len())?;
    hash.update(value);
    Ok(())
}

fn path(hash: &mut Sha256, value: &[FieldId]) -> Result<(), PermissionError> {
    length(hash, value.len())?;
    for field in value {
        hash.update(field.value().to_le_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
