use super::RenderError;
use super::labels::hex_digit;
use crate::evidence::fact::{EvidenceProvenance, Finding};
use crate::maps::scene::SceneRoute;
use crate::snapshot::s05::{Endpoint, Resolution};
use inventory_core::inventory::ResourceKey;
use sha2::{Digest, Sha256};

const NODE_ID_DOMAIN: &[u8] = b"inventory-assessment/svg-node/v1\0";
const EDGE_ID_DOMAIN: &[u8] = b"inventory-assessment/svg-edge/v1\0";
const FINDING_ID_DOMAIN: &[u8] = b"inventory-assessment/svg-finding/v1\0";

pub(crate) fn node_identity_id(key: &ResourceKey) -> Result<String, RenderError> {
    stable_digest_id(NODE_ID_DOMAIN, |hash| update_identity(hash, key))
}

pub(crate) fn finding_identity_id(finding: &Finding) -> Result<String, RenderError> {
    stable_digest_id(FINDING_ID_DOMAIN, |hash| {
        hash.update(finding.stable_id().as_bytes());
        hash.update(finding.period().to_be_bytes());
        Ok(())
    })
}

pub(crate) fn provenance_identity_id(
    finding: &Finding,
    source_index: usize,
    provenance: &EvidenceProvenance,
) -> Result<String, RenderError> {
    stable_digest_id(b"inventory-assessment/svg-provenance/v1\0", |hash| {
        let converted_source_index =
            u64::try_from(source_index).map_err(|_| RenderError::SizeOverflow)?;
        hash.update(finding.stable_id().as_bytes());
        hash.update(finding.period().to_be_bytes());
        hash.update(converted_source_index.to_be_bytes());
        update_bytes(hash, provenance.source())?;
        hash.update(provenance.evidence_reference().as_bytes());
        Ok(())
    })
}

pub(crate) fn edge_identity_id(route: &SceneRoute<'_, '_>) -> Result<String, RenderError> {
    let source = route.source().ok_or(RenderError::InvalidScene)?.node();
    stable_digest_id(EDGE_ID_DOMAIN, |hash| {
        update_identity(hash, source)?;
        let edge = route.edge();
        update_text(hash, edge.relation())?;
        update_text(hash, edge.provenance().as_str())?;
        update_text(hash, edge.target().account())?;
        update_text(hash, edge.target().region())?;
        update_text(hash, edge.target().kind())?;
        update_u8(hash, mode_code(edge.target().mode()));
        update_path(hash, edge.target().path())?;
        update_text(hash, edge.target().value())?;
        update_length(hash, edge.target().components().len())?;
        for component in edge.target().components() {
            update_u8(hash, mode_code(component.mode()));
            update_path(hash, component.path())?;
            update_text(hash, component.value())?;
        }
        update_length(hash, edge.target().candidate_kinds().len())?;
        for kind in edge.target().candidate_kinds() {
            update_text(hash, kind)?;
        }
        match edge.claimed_resolution() {
            Resolution::Resolved(endpoint) => {
                update_u8(hash, 1);
                update_endpoint(hash, *endpoint)?;
            }
            Resolution::Ambiguous(candidates) => {
                update_u8(hash, 2);
                update_length(hash, candidates.len())?;
                for endpoint in candidates.iter() {
                    update_endpoint(hash, *endpoint)?;
                }
            }
            Resolution::Unresolved => update_u8(hash, 3),
        }
        update_length(hash, edge.evidence_keys().len())?;
        for key in edge.evidence_keys() {
            update_text(hash, key)?;
        }
        Ok(())
    })
}

fn update_identity(hash: &mut Sha256, key: &ResourceKey) -> Result<(), RenderError> {
    for part in [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ] {
        update_bytes(hash, part.as_bytes())?;
    }
    Ok(())
}

fn update_text(hash: &mut Sha256, value: &str) -> Result<(), RenderError> {
    update_bytes(hash, value.as_bytes())
}

fn update_endpoint(hash: &mut Sha256, endpoint: Endpoint<'_>) -> Result<(), RenderError> {
    for part in [
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    ] {
        update_text(hash, part)?;
    }
    Ok(())
}

fn update_bytes(hash: &mut Sha256, value: &[u8]) -> Result<(), RenderError> {
    update_length(hash, value.len())?;
    hash.update(value);
    Ok(())
}

fn update_length(hash: &mut Sha256, length: usize) -> Result<(), RenderError> {
    let encoded = u64::try_from(length).map_err(|_| RenderError::SizeOverflow)?;
    hash.update(encoded.to_be_bytes());
    Ok(())
}

fn update_u8(hash: &mut Sha256, value: u8) {
    hash.update([value]);
}

fn update_path(hash: &mut Sha256, path: &[u32]) -> Result<(), RenderError> {
    update_length(hash, path.len())?;
    for field in path {
        hash.update(field.to_be_bytes());
    }
    Ok(())
}

fn stable_digest_id(
    domain: &[u8],
    update: impl FnOnce(&mut Sha256) -> Result<(), RenderError>,
) -> Result<String, RenderError> {
    let mut hash = Sha256::new();
    hash.update(domain);
    update(&mut hash)?;
    let digest = hash.finalize();
    let mut output = String::new();
    output
        .try_reserve_exact(64)
        .map_err(|_| RenderError::Allocation)?;
    for byte in digest {
        output.push(hex_digit(byte >> 4)?);
        output.push(hex_digit(byte & 0x0f)?);
    }
    Ok(output)
}

fn mode_code(mode: inventory_core::catalog::runtime::RelationTargetMode) -> u8 {
    use inventory_core::catalog::runtime::RelationTargetMode as Mode;
    match mode {
        Mode::SelectedFields => 0,
        Mode::SelectedRootText => 1,
        Mode::BoundContextFields => 2,
        Mode::BoundContextRootText => 3,
        Mode::CanonicalId => 4,
    }
}
