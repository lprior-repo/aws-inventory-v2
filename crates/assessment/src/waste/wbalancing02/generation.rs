use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, MAX_EVIDENCE_SOURCE_BYTES, ReasonCode,
};
use inventory_core::inventory::ResourceKey;

const GENERATION_DOMAIN: u8 = 0xB2;

pub(super) fn resource_bound_source(
    source: &[u8],
    resource: &ResourceKey,
) -> Result<([u8; MAX_EVIDENCE_SOURCE_BYTES], usize), FactError> {
    let digest = generation_digest(resource)?;
    let len = source
        .len()
        .checked_add(1)
        .and_then(|length| length.checked_add(digest.len()))
        .ok_or(FactError::OutputTooSmall {
            needed: usize::MAX,
            available: MAX_EVIDENCE_SOURCE_BYTES,
        })?;
    if len > MAX_EVIDENCE_SOURCE_BYTES {
        return Err(FactError::OutputTooSmall {
            needed: len,
            available: MAX_EVIDENCE_SOURCE_BYTES,
        });
    }
    let mut bound_source = [0u8; MAX_EVIDENCE_SOURCE_BYTES];
    bound_source[..source.len()].copy_from_slice(source);
    bound_source[source.len()] = 0;
    bound_source[source.len() + 1..len].copy_from_slice(&digest);
    Ok((bound_source, len))
}

fn generation_digest(resource: &ResourceKey) -> Result<[u8; 32], FactError> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&[GENERATION_DOMAIN]);
    for field in [
        resource.account.as_str().as_bytes(),
        resource.region.as_str().as_bytes(),
        resource.kind.as_str().as_bytes(),
        resource.id.as_str().as_bytes(),
    ] {
        let field_len = u64::try_from(field.len()).map_err(|_| FactError::FieldTooLong {
            field: crate::evidence::fact::Field::SubjectKey,
            len: field.len(),
            max: usize::MAX,
        })?;
        hasher.update(&field_len.to_be_bytes());
        hasher.update(field);
    }
    let mut digest = [0u8; 32];
    digest.copy_from_slice(hasher.finalize().as_bytes());
    Ok(digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
    const _: () = ();

    fn finding_for_kind(kind: &str) -> Result<Finding, Box<dyn std::error::Error>> {
        let resource = ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse(kind)?,
            id: ResourceId::parse("net-prod")?,
        };
        let (source, source_len) =
            resource_bound_source(b"aws.cloudwatch.count.verified.requests", &resource)?;
        let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
        let envelope = Envelope::new(
            context,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_000,
            1_000,
            AmountBasis::Gross {
                usd_micros: 4_200_000,
            },
        )?;
        Ok(Finding::new(
            b"aiwbalancing02.zero_requests_over_window",
            b"1",
            resource.id.as_str().as_bytes(),
            &source[..source_len],
            EvidenceReference::from_bytes([7; 32]),
            60,
            envelope,
        )?)
    }

    #[test]
    fn kind_changes_origin_identity_without_changing_subject_or_amount()
    -> Result<(), Box<dyn std::error::Error>> {
        let balancer = finding_for_kind("AWS::ElasticLoadBalancingV2::LoadBalancer")?;
        let other = finding_for_kind("AWS::ElasticLoadBalancing::LoadBalancer")?;
        assert_eq!(balancer.subject_key(), other.subject_key());
        assert_eq!(balancer.envelope(), other.envelope());
        assert_ne!(balancer, other);
        assert_ne!(balancer.observation_key(), other.observation_key());
        assert_ne!(balancer.stable_id(), other.stable_id());
        Ok(())
    }
}
