use crate::inventory::SchemaRegistry;
use inventory_core::inventory::UnresolvedReference;
use sha2::{Digest, Sha256};
use std::sync::Arc;

pub(in crate::inventory) struct ReferenceProvenance {
    pub(in crate::inventory) authority: [u8; 32],
    pub(in crate::inventory) source_facet: Arc<[u8]>,
    pub(in crate::inventory) source_authority: [u8; 32],
}

pub(in crate::inventory) fn proof(
    registry: &SchemaRegistry,
    reference: &UnresolvedReference,
) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"aws-inventory-reviewed-reference-v3");
    hash.update(registry.digest());
    for text in [
        reference.from.account.as_str(),
        reference.from.region.as_str(),
        reference.from.kind.as_str(),
        reference.from.id.as_str(),
        reference.target.account().as_str(),
        reference.target.region().as_str(),
        reference.target.kind().as_str(),
        reference.target.value().as_str(),
        reference.relation.as_str(),
        reference.source.as_str(),
    ] {
        hash.update(text.len().to_le_bytes());
        hash.update(text.as_bytes());
    }
    hash.update(reference.target.path().len().to_le_bytes());
    for field in reference.target.path() {
        hash.update(field.value().to_le_bytes());
    }
    hash.update(reference.target.candidate_kinds().len().to_le_bytes());
    for kind in reference.target.candidate_kinds() {
        hash.update(kind.as_str().len().to_le_bytes());
        hash.update(kind.as_str().as_bytes());
    }
    let typed = !reference.target.components().is_empty()
        || !matches!(
            reference.target.mode(),
            inventory_core::catalog::runtime::RelationTargetMode::SelectedFields
                | inventory_core::catalog::runtime::RelationTargetMode::SelectedRootText
        );
    if typed {
        hash.update(b"typed-reference-v4");
        hash_typed_terms(&mut hash, reference);
    }
    hash.finalize().into()
}

fn hash_typed_terms(hash: &mut Sha256, reference: &UnresolvedReference) {
    let target = &reference.target;
    for (mode, path, value) in std::iter::once((target.mode(), target.path(), target.value()))
        .chain(
            target
                .components()
                .iter()
                .map(|term| (term.mode, term.path.as_ref(), &term.value)),
        )
    {
        hash.update([crate::inventory::reference_candidates::mode_code(mode)]);
        hash.update(path.len().to_le_bytes());
        for field in path {
            hash.update(field.value().to_le_bytes());
        }
        hash.update(value.as_str().len().to_le_bytes());
        hash.update(value.as_str().as_bytes());
    }
}
