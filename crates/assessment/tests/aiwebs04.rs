use inventory_assessment::waste::wbackup01::{EconomicEffect, NoEconomicClaimReason};
use inventory_assessment::waste::webs04::{
    CheckId, Disposition, EbsVolumeInput, Guidance, NoFindingReason, NotAssessedReason,
    ProtectionState, VolumeEvidence, VolumeState, VolumeType, evaluate_webs04,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

fn volume(
    id: &'static str,
    volume_type: VolumeType,
    provisioned_iops: Option<i128>,
    p95: Option<i128>,
    mounted: Option<bool>,
    unmounted_days: Option<i128>,
    protection: ProtectionState,
) -> Result<EbsVolumeInput, Box<dyn std::error::Error>> {
    Ok(EbsVolumeInput {
        partition: Partition::Aws,
        resource: ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::EC2::Volume")?,
            id: ResourceId::parse(id)?,
        },
        evidence: VolumeEvidence {
            volume_id: id,
            volume_type,
            state: VolumeState::InUse,
            provisioned_gib: Some(100),
            provisioned_iops,
            observed_iops_p95: p95.map(|p95| {
                inventory_assessment::waste::webs04::UtilizationObservation {
                    p95,
                    window_complete_30d: true,
                }
            }),
            guest_filesystem_mounted: mounted,
            guest_unmounted_days: unmounted_days,
            protection,
        },
    })
}

#[test]
fn public_findings_are_evidence_only_and_keep_their_stable_ids()
-> Result<(), Box<dyn std::error::Error>> {
    let io2 = volume(
        "vol-io2-public",
        VolumeType::Io2,
        Some(4_000),
        Some(1_000),
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let unmounted = volume(
        "vol-unmounted-public",
        VolumeType::Other,
        None,
        None,
        Some(false),
        Some(30),
        ProtectionState::Unprotected,
    )?;
    let findings = evaluate_webs04(&[io2.clone(), unmounted.clone()])?;
    assert_eq!(findings.len(), 3);
    assert_eq!(findings[0].check, CheckId::UnderusedIo2Iops);
    assert_eq!(findings[0].volume_id, io2.evidence.volume_id);
    assert_eq!(findings[0].check.as_str(), "ebs.underused_io2_iops");
    assert_eq!(
        findings[0].disposition,
        Disposition::Finding {
            removable_quantity: 3_000,
            guidance: Guidance::Available,
        }
    );
    assert_eq!(findings[1].check, CheckId::UnmountedProvisionedCapacity);
    assert_eq!(findings[1].volume_id, io2.evidence.volume_id);
    assert_eq!(
        findings[1].check.as_str(),
        "ebs.unmounted_provisioned_capacity"
    );
    assert_eq!(
        findings[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(findings[2].check, CheckId::UnmountedProvisionedCapacity);
    assert_eq!(findings[2].volume_id, unmounted.evidence.volume_id);
    assert_eq!(
        findings[2].check.as_str(),
        "ebs.unmounted_provisioned_capacity"
    );
    assert_eq!(
        findings[2].disposition,
        Disposition::Finding {
            removable_quantity: 100,
            guidance: Guidance::Available,
        }
    );
    for finding in &findings {
        assert_eq!(finding.resource.id.as_str(), finding.volume_id);
        assert_eq!(
            finding.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
        );
    }
    Ok(())
}

#[test]
fn adverse_evidence_after_a_finding_never_carries_stale_economic_claim()
-> Result<(), Box<dyn std::error::Error>> {
    let valid = volume(
        "vol-recovery",
        VolumeType::Io2,
        Some(4_000),
        Some(1_000),
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let accepted = evaluate_webs04(&[valid.clone()])?;
    assert_eq!(accepted.len(), 2);
    assert_eq!(accepted[0].check, CheckId::UnderusedIo2Iops);
    assert_eq!(
        accepted[0].disposition,
        Disposition::Finding {
            removable_quantity: 3_000,
            guidance: Guidance::Available,
        }
    );
    assert_eq!(accepted[1].check, CheckId::UnmountedProvisionedCapacity);
    assert_eq!(
        accepted[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        accepted[0].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );

    let incomplete = EbsVolumeInput {
        evidence: VolumeEvidence {
            observed_iops_p95: Some(
                inventory_assessment::waste::webs04::UtilizationObservation {
                    p95: 1_000,
                    window_complete_30d: false,
                },
            ),
            ..valid.evidence
        },
        ..valid.clone()
    };
    let rejected = evaluate_webs04(&[incomplete])?;
    assert_eq!(rejected.len(), 2);
    assert_eq!(
        rejected[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
    );
    assert_eq!(
        rejected[1].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        rejected[0].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    assert_eq!(
        rejected[1].economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    assert_eq!(rejected[0].resource.id.as_str(), "vol-recovery");
    Ok(())
}

#[test]
fn exact_negative_and_protection_controls_survive_public_boundary()
-> Result<(), Box<dyn std::error::Error>> {
    let mounted = volume(
        "vol-mounted-public",
        VolumeType::Other,
        None,
        None,
        Some(true),
        Some(30),
        ProtectionState::Unprotected,
    )?;
    let p95_near_miss = volume(
        "vol-p95-near-miss",
        VolumeType::Io2,
        Some(4_000),
        Some(1_001),
        None,
        None,
        ProtectionState::Unprotected,
    )?;
    let protected = volume(
        "vol-protected-public",
        VolumeType::Io2,
        Some(8_000),
        Some(800),
        None,
        None,
        ProtectionState::Protected,
    )?;
    let findings = evaluate_webs04(&[mounted, p95_near_miss, protected])?;
    assert_eq!(findings.len(), 5);
    assert_eq!(findings[0].volume_id, "vol-mounted-public");
    assert_eq!(findings[1].volume_id, "vol-p95-near-miss");
    assert_eq!(findings[2].volume_id, "vol-p95-near-miss");
    assert_eq!(findings[3].volume_id, "vol-protected-public");
    assert_eq!(findings[4].volume_id, "vol-protected-public");
    assert_eq!(
        findings[0].disposition,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    assert_eq!(
        findings[1].disposition,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    assert_eq!(
        findings[2].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        findings[3].disposition,
        Disposition::Finding {
            removable_quantity: 7_200,
            guidance: Guidance::BlockedBy(ProtectionState::Protected),
        }
    );
    assert_eq!(
        findings[4].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    Ok(())
}
